mod fx;
mod menu;
mod renderer;
mod ui;

use std::net::TcpListener;
use std::time::Duration;

use iced::{Color, Point, Size, Subscription, Task};
use titan_assets::{AssetStore, DEFAULT_BUDGET_BYTES};
use titan_audio::synth::SoundBank;
use titan_core::storage::Storage;
use titan_platform::{create_cursor_tracker, detect_backend, PlatformBackend};

use crate::renderer::{AppEvent, RobotApp};

fn run_headless_check() {
    let backend = detect_backend();
    let storage = Storage::resolve_default().expect("resolve storage");
    let assets = AssetStore::from_embedded(DEFAULT_BUDGET_BYTES).expect("load embedded sprites");
    let mut bank = SoundBank::default();
    bank.synthesize_all();
    let cursor = create_cursor_tracker().global_cursor_position();

    println!(
        "AI TITANS Robot (Phase 3 Check) | backend={:?} | storage={:?} | anims={} | frames={} | sfx={} | cursor={:?}",
        backend,
        storage.mode(),
        assets.animation_count(),
        assets.total_frame_count(),
        bank.len(),
        cursor
    );
}

#[cfg(all(target_os = "linux", feature = "wayland"))]
mod wayland_host {
    use super::*;
    use iced_exwlshell::actions::{InputRegion, RegionActionCB};
    use iced_exwlshell::build_pattern::layershell::application;
    use iced_exwlshell::reexport::{Anchor, KeyboardInteractivity, Layer};
    use iced_exwlshell::settings::{LayerShellSettings, StartMode};
    use iced_exwlshell::to_layer_message;

    #[to_layer_message]
    #[derive(Debug, Clone)]
    enum LayerMsg {
        App(AppEvent),
    }

    fn view_layer(app: &RobotApp) -> iced::Element<'_, LayerMsg> {
        app.view().map(LayerMsg::App)
    }

    pub fn run() -> iced_exwlshell::Result {
        if std::env::var_os("ICED_PRESENT_MODE").is_none() {
            std::env::set_var("ICED_PRESENT_MODE", "fifo");
        }

        application(
            || {
                let mut app = RobotApp::new(true);
                let rects = app.input_regions();
                app.last_input_regions = rects.clone();
                let task = set_regions_task(rects);
                (app, task)
            },
            "ai-titans-robot",
            |app: &mut RobotApp, msg: LayerMsg| match msg {
                LayerMsg::App(ev) => {
                    let inner_task = app.update(ev).map(LayerMsg::App);
                    if app.should_quit {
                        std::process::exit(0);
                    }
                    let mut tasks = vec![inner_task];

                    let rects = app.input_regions();
                    if crate::renderer::input_regions_changed_significantly(
                        &app.last_input_regions,
                        &rects,
                        6,
                    ) {
                        app.last_input_regions = rects.clone();
                        tasks.push(set_regions_task(rects));
                    }

                    let want_kb = app.overlay.needs_keyboard();
                    if app.last_keyboard_on != want_kb {
                        app.last_keyboard_on = want_kb;
                        let mode = if want_kb {
                            KeyboardInteractivity::OnDemand
                        } else {
                            KeyboardInteractivity::None
                        };
                        tasks.push(Task::done(LayerMsg::KeyboardInteractivityChange(mode)));
                    }

                    Task::batch(tasks)
                }
                _ => Task::none(),
            },
            view_layer,
        )
        .layer_settings(LayerShellSettings {
            anchor: Anchor::all(),
            layer: Layer::Top,
            exclusive_zone: -1,
            keyboard_interactivity: KeyboardInteractivity::None,
            start_mode: StartMode::Active,
            events_transparent: true,
            ..Default::default()
        })
        .style(|_app, _theme| iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: Color::from_rgb8(0xE8, 0xFB, 0xFF),
        })
        .subscription(|_app| {
            iced::time::every(Duration::from_millis(16)).map(|_| LayerMsg::App(AppEvent::Tick))
        })
        .run()
    }

    fn set_regions_task(rects: Vec<(i32, i32, i32, i32)>) -> Task<LayerMsg> {
        Task::done(LayerMsg::SetInputRegion(RegionActionCB::new(
            move |region: &mut InputRegion| {
                for &(x, y, w, h) in &rects {
                    let _ = region.add(x, y, w, h);
                }
            },
        )))
    }
}

fn run_windowed() -> iced::Result {
    iced::application(
        || (RobotApp::new(false), Task::none()),
        |app: &mut RobotApp, ev: AppEvent| {
            let inner = app.update(ev);
            if app.should_quit {
                return iced::exit();
            }
            let pos = app.window_top_left();
            if app.last_window_pos != Some(pos) {
                app.last_window_pos = Some(pos);
                let move_task = iced::window::oldest().and_then(move |id| {
                    iced::window::move_to(id, Point::new(pos.0 as f32, pos.1 as f32))
                });
                Task::batch([inner, move_task])
            } else {
                inner
            }
        },
        RobotApp::view,
    )
    .title("AI TITANS Robot")
    .window(iced::window::Settings {
        size: Size::new(fx::W, fx::H),
        decorations: false,
        transparent: true,
        level: iced::window::Level::AlwaysOnTop,
        resizable: false,
        ..Default::default()
    })
    .style(|_app, _theme| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: Color::from_rgb8(0xE8, 0xFB, 0xFF),
    })
    .subscription(|_app| -> Subscription<AppEvent> {
        iced::time::every(Duration::from_millis(16)).map(|_| AppEvent::Tick)
    })
    .run()
}

fn main() {
    if std::env::args().any(|a| a == "--check") {
        run_headless_check();
        return;
    }

    let _single_instance = match TcpListener::bind("127.0.0.1:47653") {
        Ok(listener) => listener,
        Err(_) => {
            eprintln!("AI TITANS Robot is already running.");
            return;
        }
    };

    #[cfg(all(target_os = "linux", feature = "wayland"))]
    if detect_backend() == PlatformBackend::LinuxWayland {
        if let Err(err) = wayland_host::run() {
            eprintln!("Wayland LayerShell error: {err}");
        }
        return;
    }

    if let Err(err) = run_windowed() {
        eprintln!("Windowed host error: {err}");
    }
}
