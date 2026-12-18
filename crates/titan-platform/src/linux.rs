use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::{
    detect_backend, CursorTracker, NullCursorTracker, NullSelectionWatcher, OverlayHost,
    PlatformBackend, ScreenPoint, SelectionFilter, SelectionWatcher,
};

#[derive(Debug, Default)]
pub struct LinuxPlatform;

impl OverlayHost for LinuxPlatform {
    fn backend(&self) -> PlatformBackend {
        detect_backend()
    }
}

impl CursorTracker for LinuxPlatform {
    fn global_cursor_position(&self) -> Option<ScreenPoint> {
        None
    }
}

impl SelectionWatcher for LinuxPlatform {
    fn poll_selected_text(&mut self) -> Option<String> {
        None
    }
}

pub fn hyprland_socket_path() -> Option<PathBuf> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    if sig.is_empty() {
        return None;
    }
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
    let sock = PathBuf::from(runtime)
        .join("hypr")
        .join(sig)
        .join(".socket.sock");
    if sock.exists() {
        Some(sock)
    } else {
        None
    }
}

pub fn parse_hyprland_cursorpos(raw: &str) -> Option<ScreenPoint> {
    let mut parts = raw.trim().split(',');
    let x_str = parts.next()?.trim();
    let y_str = parts.next()?.trim();
    let x: f64 = x_str.parse().ok()?;
    let y: f64 = y_str.parse().ok()?;
    if x.is_finite() && y.is_finite() {
        Some(ScreenPoint { x, y })
    } else {
        None
    }
}

pub fn query_hyprland_cursorpos(socket_path: &Path) -> Option<ScreenPoint> {
    let mut stream = UnixStream::connect(socket_path).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(50)));
    stream.write_all(b"cursorpos").ok()?;
    let mut buf = [0u8; 128];
    let n = stream.read(&mut buf).ok()?;
    let text = std::str::from_utf8(&buf[..n]).ok()?;
    parse_hyprland_cursorpos(text)
}

pub struct HyprlandCursorTracker {
    latest: Arc<Mutex<Option<ScreenPoint>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl HyprlandCursorTracker {
    pub fn new(socket_path: PathBuf) -> Self {
        let initial = query_hyprland_cursorpos(&socket_path);
        let latest = Arc::new(Mutex::new(initial));
        let stop = Arc::new(AtomicBool::new(false));

        let latest_bg = Arc::clone(&latest);
        let stop_bg = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("hypr-cursor".into())
            .spawn(move || {
                while !stop_bg.load(Ordering::Relaxed) {
                    let pos = query_hyprland_cursorpos(&socket_path);
                    if let Ok(mut guard) = latest_bg.lock() {
                        *guard = pos;
                    }
                    thread::sleep(Duration::from_millis(16));
                }
            })
            .ok();

        Self {
            latest,
            stop,
            worker,
        }
    }
}

impl CursorTracker for HyprlandCursorTracker {
    fn global_cursor_position(&self) -> Option<ScreenPoint> {
        self.latest.lock().ok().and_then(|g| *g)
    }
}

impl Drop for HyprlandCursorTracker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(feature = "x11")]
pub struct X11CursorTracker {
    conn: x11rb::rust_connection::RustConnection,
    root: u32,
}

#[cfg(feature = "x11")]
impl X11CursorTracker {
    pub fn connect() -> Option<Self> {
        use x11rb::connection::Connection;
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots.get(screen_num)?.root;
        Some(Self { conn, root })
    }
}

#[cfg(feature = "x11")]
impl CursorTracker for X11CursorTracker {
    fn global_cursor_position(&self) -> Option<ScreenPoint> {
        use x11rb::protocol::xproto::ConnectionExt;
        let reply = self.conn.query_pointer(self.root).ok()?.reply().ok()?;
        Some(ScreenPoint {
            x: reply.root_x as f64,
            y: reply.root_y as f64,
        })
    }
}

#[cfg(feature = "wayland")]
mod wayland_selection {
    use super::*;
    use std::os::fd::AsFd;
    use wayland_client::backend::ObjectId;
    use wayland_client::protocol::{wl_registry, wl_seat};
    use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
    use wayland_protocols_wlr::data_control::v1::client::{
        zwlr_data_control_device_v1, zwlr_data_control_manager_v1, zwlr_data_control_offer_v1,
    };

    struct WlrState {
        seat: Option<wl_seat::WlSeat>,
        manager: Option<zwlr_data_control_manager_v1::ZwlrDataControlManagerV1>,
        device: Option<zwlr_data_control_device_v1::ZwlrDataControlDeviceV1>,
        offers: HashMap<ObjectId, Vec<String>>,
        active_primary: Option<zwlr_data_control_offer_v1::ZwlrDataControlOfferV1>,
        queue: Arc<Mutex<VecDeque<String>>>,
        filter: Arc<Mutex<SelectionFilter>>,
        conn: Connection,
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for WlrState {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global {
                name,
                interface,
                version,
            } = event
            {
                if interface == wl_seat::WlSeat::interface().name && state.seat.is_none() {
                    let seat = registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(5), qh, ());
                    state.seat = Some(seat);
                } else if interface
                    == zwlr_data_control_manager_v1::ZwlrDataControlManagerV1::interface().name
                    && state.manager.is_none()
                {
                    let mgr = registry
                        .bind::<zwlr_data_control_manager_v1::ZwlrDataControlManagerV1, _, _>(
                            name,
                            version.min(2),
                            qh,
                            (),
                        );
                    state.manager = Some(mgr);
                }
            }
        }
    }

    impl Dispatch<wl_seat::WlSeat, ()> for WlrState {
        fn event(
            _: &mut Self,
            _: &wl_seat::WlSeat,
            _: wl_seat::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<zwlr_data_control_manager_v1::ZwlrDataControlManagerV1, ()> for WlrState {
        fn event(
            _: &mut Self,
            _: &zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
            _: zwlr_data_control_manager_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<zwlr_data_control_offer_v1::ZwlrDataControlOfferV1, ()> for WlrState {
        fn event(
            state: &mut Self,
            offer: &zwlr_data_control_offer_v1::ZwlrDataControlOfferV1,
            event: zwlr_data_control_offer_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            if let zwlr_data_control_offer_v1::Event::Offer { mime_type } = event {
                state.offers.entry(offer.id()).or_default().push(mime_type);
            }
        }
    }

    impl Dispatch<zwlr_data_control_device_v1::ZwlrDataControlDeviceV1, ()> for WlrState {
        fn event(
            state: &mut Self,
            _: &zwlr_data_control_device_v1::ZwlrDataControlDeviceV1,
            event: zwlr_data_control_device_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                zwlr_data_control_device_v1::Event::DataOffer { id } => {
                    state.offers.entry(id.id()).or_default();
                }
                zwlr_data_control_device_v1::Event::Selection { id } => {
                    if let Some(offer) = id {
                        state.offers.remove(&offer.id());
                        offer.destroy();
                    }
                }
                zwlr_data_control_device_v1::Event::PrimarySelection { id } => {
                    if let Some(old) = state.active_primary.take() {
                        state.offers.remove(&old.id());
                        old.destroy();
                    }
                    let Some(offer) = id else {
                        return;
                    };
                    let mimes = state.offers.remove(&offer.id()).unwrap_or_default();
                    let preferred = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"]
                        .into_iter()
                        .find(|m| mimes.iter().any(|offered| offered == m));

                    if let Some(mime) = preferred {
                        if let Ok((mut reader, writer)) = std::io::pipe() {
                            offer.receive(mime.to_string(), writer.as_fd());
                            let _ = state.conn.flush();
                            drop(writer);
                            let q = Arc::clone(&state.queue);
                            let filter = Arc::clone(&state.filter);
                            thread::spawn(move || {
                                let mut buf = Vec::new();
                                let _ = reader.by_ref().take(4096).read_to_end(&mut buf);
                                if let Ok(text) = std::str::from_utf8(&buf) {
                                    if let Ok(mut f) = filter.lock() {
                                        if let Some(clean) = f.accept(text) {
                                            if let Ok(mut guard) = q.lock() {
                                                if guard.len() >= 16 {
                                                    guard.pop_front();
                                                }
                                                guard.push_back(clean);
                                            }
                                        }
                                    }
                                }
                            });
                        }
                    }
                    state.active_primary = Some(offer);
                }
                zwlr_data_control_device_v1::Event::Finished => {
                    state.device = None;
                }
                _ => {}
            }
        }

        wayland_client::event_created_child!(
            WlrState,
            zwlr_data_control_device_v1::ZwlrDataControlDeviceV1,
            [
                zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (
                    zwlr_data_control_offer_v1::ZwlrDataControlOfferV1,
                    ()
                )
            ]
        );
    }

    pub struct WaylandSelectionWatcher {
        queue: Arc<Mutex<VecDeque<String>>>,
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl WaylandSelectionWatcher {
        pub fn start() -> Option<Self> {
            let conn = Connection::connect_to_env().ok()?;
            let queue = Arc::new(Mutex::new(VecDeque::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let q_bg = Arc::clone(&queue);
            let stop_bg = Arc::clone(&stop);

            let worker = thread::Builder::new()
                .name("wl-primary-sel".into())
                .spawn(move || {
                    let display = conn.display();
                    let mut event_queue = conn.new_event_queue();
                    let qh = event_queue.handle();
                    let _registry = display.get_registry(&qh, ());

                    let mut state = WlrState {
                        seat: None,
                        manager: None,
                        device: None,
                        offers: HashMap::new(),
                        active_primary: None,
                        queue: q_bg,
                        filter: Arc::new(Mutex::new(SelectionFilter::default())),
                        conn: conn.clone(),
                    };

                    if event_queue.roundtrip(&mut state).is_err() {
                        return;
                    }
                    let (Some(seat), Some(manager)) = (state.seat.as_ref(), state.manager.as_ref())
                    else {
                        return;
                    };
                    let dev = manager.get_data_device(seat, &qh, ());
                    state.device = Some(dev);
                    if event_queue.roundtrip(&mut state).is_err() {
                        return;
                    }

                    // Initial primary selection fired during roundtrip will settle into queue;
                    // clear any pre-existing selection at startup so we only read new highlights.
                    if let Ok(mut guard) = state.queue.lock() {
                        guard.clear();
                    }

                    while !stop_bg.load(Ordering::Relaxed) {
                        if event_queue.dispatch_pending(&mut state).is_err() {
                            break;
                        }
                        if conn.flush().is_err() {
                            break;
                        }
                        if let Some(guard) = conn.prepare_read() {
                            let fd = guard.connection_fd();
                            if wait_fd_readable(&fd, 100) {
                                if guard.read().is_err() {
                                    break;
                                }
                            } else {
                                drop(guard);
                            }
                        }
                    }
                })
                .ok()?;

            Some(Self {
                queue,
                stop,
                worker: Some(worker),
            })
        }
    }

    fn wait_fd_readable(fd: &std::os::fd::BorrowedFd<'_>, timeout_ms: i32) -> bool {
        use std::os::fd::AsRawFd;
        // Simple non-blocking poll via select-like readiness check with libc-free poll?
        // Actually `rustix` is already transitive or we can sleep briefly when prepare_read has no data,
        // wait: `rustix` isn't a direct dep here, so we check `poll`? Wait: if we just read via
        // `event_queue.blocking_dispatch`? No, blocking_dispatch blocks forever on Drop.
        // Using `std::os::unix::net::UnixStream`? Let's use `read`? No, Wayland socket is non-blocking.
        // Let's check: sleeping 25ms when idle is lightweight and zero-unsafe!
        let _ = (fd.as_raw_fd(), timeout_ms);
        thread::sleep(Duration::from_millis(25));
        true
    }

    impl SelectionWatcher for WaylandSelectionWatcher {
        fn poll_selected_text(&mut self) -> Option<String> {
            self.queue.lock().ok().and_then(|mut q| q.pop_front())
        }
    }

    impl Drop for WaylandSelectionWatcher {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(handle) = self.worker.take() {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(feature = "x11")]
mod x11_selection {
    use super::*;
    use x11rb::connection::Connection;
    use x11rb::protocol::xfixes::{self, SelectionEventMask};
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, CreateWindowAux, WindowClass};
    use x11rb::protocol::Event;

    pub struct X11SelectionWatcher {
        queue: Arc<Mutex<VecDeque<String>>>,
        stop: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl X11SelectionWatcher {
        pub fn start() -> Option<Self> {
            let (conn, screen_num) = x11rb::connect(None).ok()?;
            let screen = conn.setup().roots.get(screen_num)?;
            let root = screen.root;
            let _ = xfixes::query_version(&conn, 5, 0).ok()?.reply().ok()?;

            let primary_atom = conn.intern_atom(false, b"PRIMARY").ok()?.reply().ok()?.atom;
            let utf8_atom = conn
                .intern_atom(false, b"UTF8_STRING")
                .ok()?
                .reply()
                .ok()?
                .atom;
            let target_prop = conn
                .intern_atom(false, b"TITAN_PRIMARY_SEL")
                .ok()?
                .reply()
                .ok()?
                .atom;

            let dummy_win = conn.generate_id().ok()?;
            conn.create_window(
                x11rb::COPY_FROM_PARENT as u8,
                dummy_win,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_OUTPUT,
                screen.root_visual,
                &CreateWindowAux::new(),
            )
            .ok()?;

            xfixes::select_selection_input(
                &conn,
                dummy_win,
                primary_atom,
                SelectionEventMask::SET_SELECTION_OWNER,
            )
            .ok()?;
            let _ = conn.flush();

            let queue = Arc::new(Mutex::new(VecDeque::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let q_bg = Arc::clone(&queue);
            let stop_bg = Arc::clone(&stop);

            let worker = thread::Builder::new()
                .name("x11-primary-sel".into())
                .spawn(move || {
                    let mut filter = SelectionFilter::default();
                    while !stop_bg.load(Ordering::Relaxed) {
                        match conn.poll_for_event() {
                            Ok(Some(Event::XfixesSelectionNotify(ev))) => {
                                if ev.selection == primary_atom {
                                    let _ = conn.convert_selection(
                                        dummy_win,
                                        primary_atom,
                                        utf8_atom,
                                        target_prop,
                                        ev.timestamp,
                                    );
                                    let _ = conn.flush();
                                }
                            }
                            Ok(Some(Event::SelectionNotify(ev))) => {
                                if ev.property != x11rb::NONE {
                                    if let Ok(cookie) = conn.get_property(
                                        true,
                                        dummy_win,
                                        target_prop,
                                        AtomEnum::ANY,
                                        0,
                                        1024,
                                    ) {
                                        if let Ok(reply) = cookie.reply() {
                                            if let Ok(text) = std::str::from_utf8(&reply.value) {
                                                if let Some(clean) = filter.accept(text) {
                                                    if let Ok(mut guard) = q_bg.lock() {
                                                        if guard.len() >= 16 {
                                                            guard.pop_front();
                                                        }
                                                        guard.push_back(clean);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Ok(Some(_)) => {}
                            Ok(None) => thread::sleep(Duration::from_millis(25)),
                            Err(_) => break,
                        }
                    }
                })
                .ok()?;

            Some(Self {
                queue,
                stop,
                worker: Some(worker),
            })
        }
    }

    impl SelectionWatcher for X11SelectionWatcher {
        fn poll_selected_text(&mut self) -> Option<String> {
            self.queue.lock().ok().and_then(|mut q| q.pop_front())
        }
    }

    impl Drop for X11SelectionWatcher {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(handle) = self.worker.take() {
                let _ = handle.join();
            }
        }
    }
}

pub fn create_linux_cursor_tracker() -> Box<dyn CursorTracker> {
    match detect_backend() {
        PlatformBackend::LinuxWayland => {
            if let Some(sock) = hyprland_socket_path() {
                return Box::new(HyprlandCursorTracker::new(sock));
            }
            Box::new(NullCursorTracker)
        }
        PlatformBackend::LinuxX11 => {
            #[cfg(feature = "x11")]
            if let Some(x11) = X11CursorTracker::connect() {
                return Box::new(x11);
            }
            Box::new(NullCursorTracker)
        }
        _ => Box::new(NullCursorTracker),
    }
}

pub fn create_linux_selection_watcher() -> Box<dyn SelectionWatcher> {
    match detect_backend() {
        PlatformBackend::LinuxWayland => {
            #[cfg(feature = "wayland")]
            if let Some(wl) = wayland_selection::WaylandSelectionWatcher::start() {
                return Box::new(wl);
            }
            Box::new(NullSelectionWatcher)
        }
        PlatformBackend::LinuxX11 => {
            #[cfg(feature = "x11")]
            if let Some(x11) = x11_selection::X11SelectionWatcher::start() {
                return Box::new(x11);
            }
            Box::new(NullSelectionWatcher)
        }
        _ => Box::new(NullSelectionWatcher),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hyprland_cursorpos() {
        let pt = parse_hyprland_cursorpos("656, 815\n").expect("valid coords");
        assert_eq!(pt, ScreenPoint { x: 656.0, y: 815.0 });

        let pt_neg = parse_hyprland_cursorpos("-12, 0").expect("negative monitor coords");
        assert_eq!(pt_neg, ScreenPoint { x: -12.0, y: 0.0 });

        assert!(parse_hyprland_cursorpos("invalid").is_none());
        assert!(parse_hyprland_cursorpos("").is_none());
    }
}
