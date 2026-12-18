use std::cell::Cell;
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Arc;
use std::time::Instant;

use chrono::Local;
use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Image as CanvasImage};
use iced::widget::image::{FilterMethod, Handle};
use iced::widget::{container, stack, text, Space};
use iced::{alignment, Border, Color, Element, Length, Padding, Point, Rectangle, Size, Task};

use titan_assets::{AssetStore, SpriteProcessing, DEFAULT_BUDGET_BYTES};
use titan_audio::mixer::AudioMixer;
use titan_audio::synth::{SoundBank, SoundId};
use titan_audio::tts::{FallbackTts, TtsAudio, TtsProvider};
use titan_core::commands::{parse_command, CommandAction};
use titan_core::net::{fetch_weather, fetch_wikipedia};
use titan_core::state::{
    ActionState, MoodKind, RobotState, SideEffect, ToyKind, DROWSY_TIME, LIE_TIME, POWER_TIME,
    RISE_TIME, WAVE_TIME,
};
use titan_core::storage::{AccentTheme, Storage};
use titan_core::tasks::TaskList;
use titan_platform::{
    create_cursor_tracker, create_selection_watcher, CursorTracker, ScreenPoint, SelectionWatcher,
};

use crate::fx::{self, H, W};
use crate::menu::MenuAction;
use crate::ui::{self, ActiveOverlay};

const JUMP_AIR_START: f64 = 0.3;
const JUMP_AIR_END: f64 = 1.1;
const JUMP_HEIGHT: f64 = 80.0;
/// Assets are packed at 2x AI-upscaled resolution and rendered at 1x logical size for crispness.
const SPRITE_SCALE: f32 = 2.0;
const INPUT_PAD_X: i32 = 40;
const INPUT_PAD_TOP: i32 = 48;
const INPUT_PAD_BOTTOM: i32 = 24;

pub fn input_regions_changed_significantly(
    prev: &[(i32, i32, i32, i32)],
    next: &[(i32, i32, i32, i32)],
    threshold: i32,
) -> bool {
    if prev.len() != next.len() {
        return true;
    }
    prev.iter().zip(next.iter()).any(|(a, b)| {
        (a.0 - b.0).abs() >= threshold
            || (a.1 - b.1).abs() >= threshold
            || (a.2 - b.2).abs() >= threshold
            || (a.3 - b.3).abs() >= threshold
    })
}

fn processing_for_theme(theme: AccentTheme) -> SpriteProcessing {
    match theme {
        AccentTheme::Cyan => SpriteProcessing::cyan(),
        AccentTheme::Purple => SpriteProcessing::purple(),
        AccentTheme::Red => SpriteProcessing::red(),
        AccentTheme::Green => SpriteProcessing::green(),
        AccentTheme::Gold => SpriteProcessing::gold(),
    }
}

#[derive(Debug, Clone)]
pub enum AppEvent {
    Tick,
    LeftClick,
    DoubleClick,
    RightClick,
    Pet(f32, f32),
    DragStart(f32, f32),
    DragMove(f32, f32),
    DragEnd,
    Menu(MenuAction),
    CloseOverlay,
    AssistantInput(String),
    AssistantSubmit,
    AssistantHelp,
    TaskTitleInput(String),
    TaskWhenInput(String),
    TaskAdd,
    TaskDelete(usize),
    AskNameInput(String),
    AskNameSubmit,
    ReadCard,
    NetworkResult {
        title: String,
        body: String,
        speak_text: Option<String>,
    },
    TtsReady {
        ticket: u64,
        result: Result<TtsAudio, String>,
    },
}

#[derive(Debug, Default)]
pub struct CanvasInteraction {
    left_down: bool,
    press_pos: Point,
    dragging: bool,
    last_click_at: Option<Instant>,
}

#[derive(Clone)]
pub struct SpriteDraw {
    pub handle: Handle,
    pub width: u32,
    pub height: u32,
    pub offx: f32,
    pub offy: f32,
    pub hover: f32,
    pub jump: f32,
    pub hoop_frame_count: usize,
}

enum SpriteResolution {
    Frame(SpriteDraw),
    Hidden,
    KeepPrevious,
}

pub struct RobotApp {
    pub bot: RobotState,
    pub assets: AssetStore,
    pub sound_bank: SoundBank,
    pub mixer: Option<AudioMixer>,
    pub tts: Arc<FallbackTts>,
    pub cursor_tracker: Box<dyn CursorTracker>,
    pub selection_watcher: Option<Box<dyn SelectionWatcher>>,
    pub storage: Storage,
    pub tasks: TaskList,
    pub overlay: ActiveOverlay,

    handle_cache: HashMap<(String, usize), Handle>,
    current_sprite: Option<SpriteDraw>,
    start_instant: Instant,
    last_tick: Instant,
    last_task_check: Instant,
    last_roam_pick: f64,
    roam_target: (f64, f64),
    pending_ask_name: bool,

    speech_ticket: u64,
    dragging: bool,
    drag_offset: (f64, f64),
    pub fullscreen_overlay: bool,
    viewport: Cell<Size>,
    pub last_input_regions: Vec<(i32, i32, i32, i32)>,
    pub last_keyboard_on: bool,
    pub last_window_pos: Option<(i32, i32)>,
    pub should_quit: bool,
}

impl RobotApp {
    pub fn new(fullscreen_overlay: bool) -> Self {
        let storage = Storage::resolve_default().expect("resolve storage");
        let settings = storage.load_settings();
        let user_name = storage.load_user_name();
        let tasks = TaskList {
            items: storage.load_tasks(),
        };
        let pending_ask_name = user_name.is_empty();

        let mut assets =
            AssetStore::from_embedded(DEFAULT_BUDGET_BYTES).expect("load embedded sprites.pak");
        assets.set_processing(processing_for_theme(settings.accent_theme));
        let mut sound_bank = SoundBank::default();
        sound_bank.synthesize_all();

        let mixer = match AudioMixer::new() {
            Ok(m) => Some(m),
            Err(err) => {
                eprintln!("Audio output disabled: {err}");
                None
            }
        };

        let cursor_tracker = create_cursor_tracker();
        let selection_watcher = if settings.read_select {
            Some(create_selection_watcher())
        } else {
            None
        };
        let start_instant = Instant::now();
        let mut bot = RobotState::new(0.0, user_name, settings);
        let init_fx = bot.wave(0.0);

        let mut app = Self {
            bot,
            assets,
            sound_bank,
            mixer,
            tts: Arc::new(FallbackTts::default()),
            cursor_tracker,
            selection_watcher,
            storage,
            tasks,
            overlay: ActiveOverlay::None,
            handle_cache: HashMap::new(),
            current_sprite: None,
            start_instant,
            last_tick: start_instant,
            last_task_check: start_instant,
            last_roam_pick: 0.0,
            roam_target: (600.0, 420.0),
            pending_ask_name,
            speech_ticket: 0,
            dragging: false,
            drag_offset: (0.0, 0.0),
            fullscreen_overlay,
            viewport: Cell::new(Size::new(1920.0, 1080.0)),
            last_input_regions: Vec::new(),
            last_keyboard_on: false,
            last_window_pos: None,
            should_quit: false,
        };
        let _ = app.process_effects(init_fx);
        let _ = app.assets.get_animation("idle");
        let _ = app.assets.get_animation("face_blink");
        let now = app.now_secs();
        app.refresh_sprite(now);
        app
    }

    pub fn now_secs(&self) -> f64 {
        self.start_instant.elapsed().as_secs_f64()
    }

    pub fn robot_origin(&self) -> Point {
        if self.fullscreen_overlay {
            Point::new(
                (self.bot.physics.x - (W as f64) * 0.5).max(0.0) as f32,
                (self.bot.physics.y - (H as f64)).max(0.0) as f32,
            )
        } else {
            Point::ORIGIN
        }
    }

    pub fn window_top_left(&self) -> (i32, i32) {
        (
            (self.bot.physics.x - (W as f64) * 0.5).round() as i32,
            (self.bot.physics.y - (H as f64)).round() as i32,
        )
    }

    pub fn sprite_bounds(&self) -> Rectangle {
        let origin = self.robot_origin();
        let (sw, sh, offx, offy, hover, jump) = if let Some(sp) = &self.current_sprite {
            (
                sp.width as f32 / SPRITE_SCALE,
                sp.height as f32 / SPRITE_SCALE,
                sp.offx,
                sp.offy,
                sp.hover,
                sp.jump,
            )
        } else {
            (150.0, 207.0, 0.0, 0.0, 0.0, 0.0)
        };
        let anchor_x = origin.x + W * 0.5 + offx;
        let anchor_y = origin.y + H - hover - jump + offy;
        Rectangle::new(
            Point::new((anchor_x - sw * 0.5).round(), (anchor_y - sh).round()),
            Size::new(sw, sh),
        )
    }

    pub fn input_regions(&self) -> Vec<(i32, i32, i32, i32)> {
        let origin = self.robot_origin();
        let sprite_rect = self.sprite_bounds();
        let viewport = self.viewport.get();
        let x = (origin.x.round() as i32 - INPUT_PAD_X).max(0);
        let y = (origin.y.round() as i32 - INPUT_PAD_TOP).max(0);
        let w = W as i32 + INPUT_PAD_X * 2;
        let h = H as i32 + INPUT_PAD_TOP + INPUT_PAD_BOTTOM;
        let mut rects = vec![(x, y, w, h)];
        if let Some(ov_rect) = self
            .overlay
            .rect(sprite_rect, viewport, self.fullscreen_overlay)
        {
            rects.push(ov_rect);
        }
        rects
    }

    pub fn update(&mut self, event: AppEvent) -> Task<AppEvent> {
        let now = self.now_secs();
        let mut async_tasks: Vec<Task<AppEvent>> = Vec::new();

        match event {
            AppEvent::Tick => {
                let tick_now = Instant::now();
                let dt = (tick_now - self.last_tick).as_secs_f64();
                self.last_tick = tick_now;

                if self.pending_ask_name && now > 0.6 && !self.overlay.is_open() {
                    self.pending_ask_name = false;
                    self.overlay = ActiveOverlay::AskName {
                        input: self.bot.user_name.clone(),
                    };
                }

                if tick_now.duration_since(self.last_task_check).as_secs_f64() >= 1.0 {
                    self.last_task_check = tick_now;
                    let due = self.tasks.pop_due(Local::now().naive_local());
                    if !due.is_empty() {
                        let _ = self.storage.save_tasks(&self.tasks.items);
                        let summary = due
                            .iter()
                            .map(|t| t.title.as_str())
                            .collect::<Vec<_>>()
                            .join(" | ");
                        let wake_fx = self.bot.wake(now, true, None);
                        async_tasks.extend(self.process_effects(wake_fx));
                        let dance_fx = self.bot.dance(now, 6.0, false);
                        async_tasks.extend(self.process_effects(dance_fx));
                        let mut remind_fx = Vec::new();
                        remind_fx.push(SideEffect::PlaySfx("remind"));
                        self.bot
                            .set_bubble(now, format!("⏰ {summary}"), 12.0, &mut remind_fx);
                        async_tasks.extend(self.process_effects(remind_fx));
                        self.overlay = ActiveOverlay::SpeechCard {
                            title: "⏰ Reminder".to_string(),
                            body: summary.clone(),
                        };
                        if let Some(t) = self.spawn_tts_task(format!("Reminder. {summary}"), false) {
                            async_tasks.push(t);
                        }
                    }
                }

                if self.bot.settings.read_select {
                    if let Some(watcher) = self.selection_watcher.as_mut() {
                        if let Some(selected) = watcher.poll_selected_text() {
                            let chars: Vec<char> = selected.chars().collect();
                            let preview = if chars.len() <= 36 {
                                selected.clone()
                            } else {
                                let head: String = chars[..35].iter().collect();
                                format!("{head}…")
                            };
                            let mut sel_fx = Vec::new();
                            self.bot
                                .set_bubble(now, format!("🔊 {preview}"), 3.5, &mut sel_fx);
                            async_tasks.extend(self.process_effects(sel_fx));
                            if chars.len() > 80 {
                                self.overlay = ActiveOverlay::SpeechCard {
                                    title: "🔊 Selected Text".to_string(),
                                    body: selected.clone(),
                                };
                            }
                            if let Some(t) = self.spawn_tts_task(selected, true) {
                                async_tasks.push(t);
                            }
                        }
                    }
                }

                if self.dragging {
                    if let Some(ScreenPoint { x, y }) = self.cursor_tracker.global_cursor_position()
                    {
                        self.bot.physics.x = x + self.drag_offset.0;
                        self.bot.physics.y = y + self.drag_offset.1;
                        self.bot.physics.vx = 0.0;
                        self.bot.physics.vy = 0.0;
                    }
                    self.refresh_sprite(now);
                    return Task::batch(async_tasks);
                }

                let (px, py) = match self.cursor_tracker.global_cursor_position() {
                    Some(pt) => (pt.x, pt.y),
                    None => self.autonomous_roam_target(now),
                };

                let card_open = self.overlay.is_open();
                let fx = self.bot.tick(now, dt, px, py, card_open);
                async_tasks.extend(self.process_effects(fx));
            }
            AppEvent::LeftClick => {
                if matches!(self.overlay, ActiveOverlay::ContextMenu) {
                    self.overlay = ActiveOverlay::None;
                } else {
                    let fx = self.bot.on_click(now);
                    async_tasks.extend(self.process_effects(fx));
                }
            }
            AppEvent::DoubleClick => {
                let fx = self.bot.wake(now, true, None);
                async_tasks.extend(self.process_effects(fx));
                self.overlay = ActiveOverlay::Assistant {
                    input: String::new(),
                };
            }
            AppEvent::RightClick => {
                self.overlay = if matches!(self.overlay, ActiveOverlay::ContextMenu) {
                    ActiveOverlay::None
                } else {
                    ActiveOverlay::ContextMenu
                };
            }
            AppEvent::Pet(local_x, local_y) => {
                let fx = self.bot.pet(now, local_x as f64, local_y as f64, H as f64);
                async_tasks.extend(self.process_effects(fx));
            }
            AppEvent::DragStart(wx, wy) => {
                self.dragging = true;
                self.bot.physics.stop_immediately();
                if let Some(ScreenPoint { x, y }) = self.cursor_tracker.global_cursor_position() {
                    self.drag_offset = (self.bot.physics.x - x, self.bot.physics.y - y);
                } else {
                    self.drag_offset =
                        (self.bot.physics.x - wx as f64, self.bot.physics.y - wy as f64);
                }
            }
            AppEvent::DragMove(wx, wy) => {
                if !self.dragging {
                    return Task::none();
                }
                if let Some(ScreenPoint { x, y }) = self.cursor_tracker.global_cursor_position() {
                    self.bot.physics.x = x + self.drag_offset.0;
                    self.bot.physics.y = y + self.drag_offset.1;
                } else if self.fullscreen_overlay {
                    self.bot.physics.x = wx as f64 + self.drag_offset.0;
                    self.bot.physics.y = wy as f64 + self.drag_offset.1;
                }
            }
            AppEvent::DragEnd => {
                self.dragging = false;
                self.bot.last_active = now;
            }
            AppEvent::Menu(action) => {
                async_tasks.extend(self.handle_menu_action(action, now));
            }
            AppEvent::CloseOverlay => {
                self.stop_speech();
                self.overlay = ActiveOverlay::None;
            }
            AppEvent::AssistantInput(val) => {
                if let ActiveOverlay::Assistant { input } = &mut self.overlay {
                    *input = val;
                }
            }
            AppEvent::AssistantSubmit => {
                if let ActiveOverlay::Assistant { input } = &self.overlay {
                    let cmd = input.clone();
                    self.overlay = ActiveOverlay::None;
                    async_tasks.extend(self.run_assistant_command(&cmd, now));
                }
            }
            AppEvent::AssistantHelp => {
                self.overlay = ActiveOverlay::SpeechCard {
                    title: "Commands".to_string(),
                    body: "remind 10 task | tasks | time\nask topic | weather Cairo | search topic\ncalc 2^10 | teleport | fly | power | dance | gun\nplay | football | basket | juggle | hoop | focus".to_string(),
                };
            }
            AppEvent::TaskTitleInput(val) => {
                if let ActiveOverlay::Tasks { title_input, .. } = &mut self.overlay {
                    *title_input = val;
                }
            }
            AppEvent::TaskWhenInput(val) => {
                if let ActiveOverlay::Tasks { when_input, .. } = &mut self.overlay {
                    *when_input = val;
                }
            }
            AppEvent::TaskAdd => {
                if let ActiveOverlay::Tasks {
                    title_input,
                    when_input,
                    error,
                } = &mut self.overlay
                {
                    let local_now = Local::now().naive_local();
                    match self.tasks.add(title_input, when_input, local_now) {
                        Ok(item) => {
                            let _ = self.storage.save_tasks(&self.tasks.items);
                            let msg = format!(
                                "تمام، هفكرك {} : {}",
                                item.due.format("%H:%M"),
                                item.title
                            );
                            *title_input = String::new();
                            *error = String::new();
                            let mut fx = Vec::new();
                            self.bot.set_bubble(now, msg, 5.0, &mut fx);
                            fx.push(SideEffect::PlaySfx("hello"));
                            async_tasks.extend(self.process_effects(fx));
                        }
                        Err(e) => {
                            *error = e.to_string();
                        }
                    }
                }
            }
            AppEvent::TaskDelete(idx) => {
                if self.tasks.remove(idx).is_some() {
                    let _ = self.storage.save_tasks(&self.tasks.items);
                }
            }
            AppEvent::AskNameInput(val) => {
                if let ActiveOverlay::AskName { input } = &mut self.overlay {
                    *input = val;
                }
            }
            AppEvent::AskNameSubmit => {
                if let ActiveOverlay::AskName { input } = &self.overlay {
                    let clean: String = input.trim().chars().take(20).collect();
                    if !clean.is_empty() {
                        self.bot.user_name = clean.clone();
                        let _ = self.storage.save_user_name(&clean);
                        self.overlay = ActiveOverlay::None;
                        let fx = self.bot.wave(now);
                        async_tasks.extend(self.process_effects(fx));
                        let mut greet_fx = Vec::new();
                        self.bot
                            .set_bubble(now, format!("أهلًا يا {clean}! 🤖"), 5.0, &mut greet_fx);
                        async_tasks.extend(self.process_effects(greet_fx));
                    }
                }
            }
            AppEvent::ReadCard => {
                if let ActiveOverlay::SpeechCard { body, .. } = &self.overlay {
                    let excerpt: String = body.chars().take(600).collect();
                    if let Some(t) = self.spawn_tts_task(excerpt, true) {
                        async_tasks.push(t);
                    }
                }
            }
            AppEvent::NetworkResult {
                title,
                body,
                speak_text,
            } => {
                let fx = self.bot.wake(now, true, None);
                async_tasks.extend(self.process_effects(fx));
                self.overlay = ActiveOverlay::SpeechCard {
                    title,
                    body: body.clone(),
                };
                if let Some(st) = speak_text {
                    if let Some(t) = self.spawn_tts_task(st, false) {
                        async_tasks.push(t);
                    }
                }
            }
            AppEvent::TtsReady { ticket, result } => {
                if ticket == self.speech_ticket {
                    match result {
                        Ok(TtsAudio::Mp3Bytes(bytes)) => {
                            if let Some(mixer) = self.mixer.as_mut() {
                                let _ = mixer.play_mp3_bytes(Arc::new(bytes));
                            }
                        }
                        Ok(TtsAudio::NativeHandled) => {}
                        Err(err) => {
                            eprintln!("TTS playback skipped: {err}");
                        }
                    }
                }
            }
        }

        self.refresh_sprite(now);
        Task::batch(async_tasks)
    }

    fn handle_menu_action(&mut self, action: MenuAction, now: f64) -> Vec<Task<AppEvent>> {
        let mut tasks_out = Vec::new();
        match action {
            MenuAction::OpenAssistant => {
                let fx = self.bot.wake(now, true, None);
                tasks_out.extend(self.process_effects(fx));
                self.overlay = ActiveOverlay::Assistant {
                    input: String::new(),
                };
            }
            MenuAction::OpenTasks => {
                self.overlay = ActiveOverlay::Tasks {
                    title_input: String::new(),
                    when_input: "+10".to_string(),
                    error: String::new(),
                };
            }
            MenuAction::OpenAskName => {
                self.overlay = ActiveOverlay::AskName {
                    input: self.bot.user_name.clone(),
                };
            }
            MenuAction::PlayToy(toy) => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.start_toy(now, toy);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::Prank => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.start_prank(now);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::Fly => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.fly(now);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::Power => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.power(now);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::Teleport => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.teleport(now);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::Dance => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.dance(now, 5.0, true);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::Jump => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.jump(now);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::SleepOrWake => {
                self.overlay = ActiveOverlay::None;
                let fx = if self.bot.action.is_asleep() || matches!(self.bot.action, ActionState::Drowsy) {
                    self.bot.wake(now, false, None)
                } else {
                    self.bot.sleep(now)
                };
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::Focus => {
                self.overlay = ActiveOverlay::None;
                let fx = self.bot.start_focus(now);
                tasks_out.extend(self.process_effects(fx));
            }
            MenuAction::ToggleFollowMouse => {
                self.bot.settings.follow_mouse = !self.bot.settings.follow_mouse;
                let _ = self.storage.save_settings(&self.bot.settings);
            }
            MenuAction::TogglePranks => {
                self.bot.settings.pranks_on = !self.bot.settings.pranks_on;
                let _ = self.storage.save_settings(&self.bot.settings);
            }
            MenuAction::ToggleSound => {
                self.bot.settings.sound_on = !self.bot.settings.sound_on;
                let _ = self.storage.save_settings(&self.bot.settings);
            }
            MenuAction::ToggleSteps => {
                self.bot.settings.steps_on = !self.bot.settings.steps_on;
                let _ = self.storage.save_settings(&self.bot.settings);
            }
            MenuAction::ToggleVoice => {
                self.bot.settings.voice_on = !self.bot.settings.voice_on;
                let _ = self.storage.save_settings(&self.bot.settings);
            }
            MenuAction::ToggleReadSelect => {
                self.bot.settings.read_select = !self.bot.settings.read_select;
                let _ = self.storage.save_settings(&self.bot.settings);
                if self.bot.settings.read_select {
                    if self.selection_watcher.is_none() {
                        self.selection_watcher = Some(create_selection_watcher());
                    }
                } else {
                    self.selection_watcher = None;
                }
            }
            MenuAction::SetTheme(theme) => {
                self.bot.settings.accent_theme = theme;
                let _ = self.storage.save_settings(&self.bot.settings);
                self.assets.set_processing(processing_for_theme(theme));
                self.handle_cache.clear();
            }
            MenuAction::CloseMenu => {
                self.overlay = ActiveOverlay::None;
            }
            MenuAction::Quit => {
                self.should_quit = true;
            }
        }
        tasks_out
    }

    fn run_assistant_command(&mut self, raw: &str, now: f64) -> Vec<Task<AppEvent>> {
        let mut out = Vec::new();
        match parse_command(raw) {
            Ok(CommandAction::Empty) => {}
            Ok(CommandAction::Remind { when, title }) => {
                let local_now = Local::now().naive_local();
                match self.tasks.add(&title, &when, local_now) {
                    Ok(item) => {
                        let _ = self.storage.save_tasks(&self.tasks.items);
                        let mut fx = Vec::new();
                        self.bot.set_bubble(
                            now,
                            format!("تمام، هفكرك {} : {}", item.due.format("%H:%M"), item.title),
                            5.0,
                            &mut fx,
                        );
                        fx.push(SideEffect::PlaySfx("hello"));
                        out.extend(self.process_effects(fx));
                    }
                    Err(_) => {
                        let mut fx = Vec::new();
                        self.bot.set_mood(now, MoodKind::Sad, 2.5, true, &mut fx);
                        self.bot.set_bubble(now, "Check the time format", 6.0, &mut fx);
                        out.extend(self.process_effects(fx));
                    }
                }
            }
            Ok(CommandAction::OpenTasks) => {
                self.overlay = ActiveOverlay::Tasks {
                    title_input: String::new(),
                    when_input: "+10".to_string(),
                    error: String::new(),
                };
            }
            Ok(CommandAction::ShowTime) => {
                let body = Local::now().format("%H:%M  -  %A %d/%m").to_string();
                self.overlay = ActiveOverlay::SpeechCard {
                    title: "Time".to_string(),
                    body,
                };
            }
            Ok(CommandAction::Weather(city)) => {
                let mut fx = Vec::new();
                self.bot.set_bubble(now, "Searching weather...", 10.0, &mut fx);
                out.extend(self.process_effects(fx));
                out.push(Task::perform(
                    async move {
                        let body = match fetch_weather(&city).await {
                            Ok(res) => res,
                            Err(e) => format!("Could not get weather: {e}"),
                        };
                        let speak_text = body.split("Source:").next().map(|s| s.trim().to_string());
                        AppEvent::NetworkResult {
                            title: "Weather".to_string(),
                            body,
                            speak_text,
                        }
                    },
                    |ev| ev,
                ));
            }
            Ok(CommandAction::Wiki(topic)) => {
                let mut fx = Vec::new();
                self.bot.set_bubble(now, "Searching Wikipedia...", 10.0, &mut fx);
                out.extend(self.process_effects(fx));
                out.push(Task::perform(
                    async move {
                        let body = match fetch_wikipedia(&topic).await {
                            Ok(res) => res,
                            Err(e) => format!("Could not get Wikipedia summary: {e}"),
                        };
                        let speak_text = body
                            .split("Source:")
                            .next()
                            .map(|s| s.chars().take(600).collect());
                        AppEvent::NetworkResult {
                            title: "Wikipedia".to_string(),
                            body,
                            speak_text,
                        }
                    },
                    |ev| ev,
                ));
            }
            Ok(CommandAction::WebSearch(query)) => {
                let mut fx = Vec::new();
                self.bot.set_bubble(now, "بدورلك على Google...", 4.0, &mut fx);
                out.extend(self.process_effects(fx));
                let encoded: String = query
                    .bytes()
                    .flat_map(|b| match b {
                        b' ' => vec![b'+'],
                        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => vec![b],
                        _ => format!("%{:02X}", b).into_bytes(),
                    })
                    .map(|b| b as char)
                    .collect();
                let _ = open::that(format!("https://www.google.com/search?q={encoded}"));
            }
            Ok(CommandAction::Calc { expr, result }) => {
                self.overlay = ActiveOverlay::SpeechCard {
                    title: "Calculator".to_string(),
                    body: format!("{expr} = {result}"),
                };
            }
            Ok(CommandAction::PlayToy(toy)) => {
                let fx = self.bot.start_toy(now, toy);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::PlayRandomToy) => {
                let idx = ((now * 100.0) as usize) % ToyKind::ALL.len();
                let fx = self.bot.start_toy(now, ToyKind::ALL[idx]);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Prank) => {
                let fx = self.bot.start_prank(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Teleport) => {
                let fx = self.bot.teleport(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Fly) => {
                let fx = self.bot.fly(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::OpenUrl(url)) => {
                let _ = open::that(url);
            }
            Ok(CommandAction::Dance) => {
                let fx = self.bot.dance(now, 5.0, true);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Jump) => {
                let fx = self.bot.jump(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Sleep) => {
                let fx = self.bot.sleep(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Power) => {
                let fx = self.bot.power(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Focus) => {
                let fx = self.bot.start_focus(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::Wave) => {
                let fx = self.bot.wave(now);
                out.extend(self.process_effects(fx));
            }
            Ok(CommandAction::ShowHelp) => {
                self.overlay = ActiveOverlay::SpeechCard {
                    title: "Commands".to_string(),
                    body: "remind 10 task | tasks | time\nask topic | weather Cairo | search topic\ncalc 2^10 | teleport | fly | power | dance | gun\nplay | football | basket | juggle | balloon | bubbles\nhoop | rope | fireworks | flip | moonwalk | snack | gift".to_string(),
                };
            }
            Err(_) => {
                let mut fx = Vec::new();
                self.bot.set_mood(now, MoodKind::Sad, 2.5, true, &mut fx);
                self.bot
                    .set_bubble(now, "Check the command. e.g. calc 2*(3+4)", 8.0, &mut fx);
                out.extend(self.process_effects(fx));
            }
        }
        out
    }

    fn stop_speech(&mut self) {
        self.speech_ticket += 1;
        if let Some(mixer) = self.mixer.as_mut() {
            mixer.stop_speech();
        }
    }

    fn spawn_tts_task(&mut self, text: String, force: bool) -> Option<Task<AppEvent>> {
        if !(self.bot.settings.sound_on && (force || self.bot.settings.voice_on)) {
            return None;
        }
        if text.trim().is_empty() {
            return None;
        }
        self.stop_speech();
        let ticket = self.speech_ticket;
        let tts = Arc::clone(&self.tts);
        Some(Task::perform(
            async move {
                let res = tokio::task::spawn_blocking(move || tts.synthesize(&text))
                    .await
                    .map_err(|e| format!("TTS worker panic: {e}"))
                    .and_then(|r| r.map_err(|e| e.to_string()));
                AppEvent::TtsReady {
                    ticket,
                    result: res,
                }
            },
            |ev| ev,
        ))
    }

    fn autonomous_roam_target(&mut self, now: f64) -> (f64, f64) {
        if now - self.last_roam_pick > 4.5 {
            self.last_roam_pick = now;
            let phase = (now * 0.7).sin();
            let phase2 = (now * 0.43).cos();
            self.roam_target = (520.0 + phase * 280.0, 420.0 + phase2 * 180.0);
        }
        self.roam_target
    }

    fn process_effects(&mut self, effects: Vec<SideEffect>) -> Vec<Task<AppEvent>> {
        let mut tasks_out = Vec::new();
        for fx in effects {
            match fx {
                SideEffect::PlaySfx(name) => {
                    if self.bot.settings.sound_on {
                        if let (Some(mixer), Some(id)) =
                            (self.mixer.as_mut(), SoundId::from_name(name))
                        {
                            let _ = mixer.play_sfx(&mut self.sound_bank, id);
                        }
                    }
                }
                SideEffect::PlayLoop(name) => {
                    if self.bot.settings.sound_on {
                        if let (Some(mixer), Some(id)) =
                            (self.mixer.as_mut(), SoundId::from_name(name))
                        {
                            let _ = mixer.play_loop(&mut self.sound_bank, id);
                        }
                    }
                }
                SideEffect::StopLoop => {
                    if let Some(mixer) = self.mixer.as_mut() {
                        mixer.stop_loop();
                    }
                }
                SideEffect::Talk(text) => {
                    if self.bot.settings.voice_on {
                        let filtered: String = text
                            .chars()
                            .filter(|c| c.is_alphanumeric() || c.is_whitespace() || ".,!؟?،".contains(*c))
                            .collect();
                        if let Some(t) = self.spawn_tts_task(filtered, false) {
                            tasks_out.push(t);
                        }
                    } else if self.bot.settings.sound_on {
                        let len = text.chars().count();
                        let babble = if len < 28 {
                            SoundId::BabbleS
                        } else if len < 50 {
                            SoundId::BabbleM
                        } else {
                            SoundId::BabbleL
                        };
                        if let Some(mixer) = self.mixer.as_mut() {
                            let _ = mixer.play_sfx(&mut self.sound_bank, babble);
                        }
                    }
                }
                SideEffect::Speak(text) => {
                    if let Some(t) = self.spawn_tts_task(text, false) {
                        tasks_out.push(t);
                    }
                }
                SideEffect::ShowBubble { .. } => {}
            }
        }
        tasks_out
    }

    fn get_frame_handle(
        &mut self,
        anim_name: &str,
        idx: usize,
        flip_h: bool,
    ) -> Option<(Handle, u32, u32)> {
        let frames = self.assets.get_animation(anim_name).ok()?;
        let count = frames.len();
        if count == 0 {
            return None;
        }
        let clamped_idx = idx % count;
        let frame = &frames[clamped_idx];
        let (w, h) = (frame.width, frame.height);

        if self.handle_cache.len() > 1024 {
            let assets = &self.assets;
            self.handle_cache.retain(|(name, _), _| assets.is_cached(name));
        }

        let cache_key = if flip_h {
            (format!("{anim_name}#flip"), clamped_idx)
        } else {
            (anim_name.to_string(), clamped_idx)
        };

        if let Some(handle) = self.handle_cache.get(&cache_key) {
            return Some((handle.clone(), w, h));
        }

        let rgba = if flip_h {
            flip_rgba_horizontal(w, h, &frame.rgba)
        } else {
            frame.rgba.clone()
        };
        let handle = Handle::from_rgba(w, h, rgba);
        self.handle_cache.insert(cache_key, handle.clone());
        Some((handle, w, h))
    }

    fn pick_index(&self, anim_name: &str, position: f64) -> usize {
        let len = self
            .assets
            .animation_meta(anim_name)
            .map(|m| m.frames.len())
            .unwrap_or(1)
            .max(1);
        ((position * len as f64).floor() as isize).rem_euclid(len as isize) as usize
    }

    fn once_index(&self, anim_name: &str, progress: f64) -> usize {
        let len = self
            .assets
            .animation_meta(anim_name)
            .map(|m| m.frames.len())
            .unwrap_or(1)
            .max(1);
        let p = progress.clamp(0.0, 1.0);
        (p * (len - 1) as f64).floor() as usize
    }

    fn refresh_sprite(&mut self, now: f64) {
        match self.resolve_sprite(now) {
            SpriteResolution::Frame(draw) => self.current_sprite = Some(draw),
            SpriteResolution::Hidden => self.current_sprite = None,
            SpriteResolution::KeepPrevious => {}
        }
    }

    fn resolve_sprite(&mut self, now: f64) -> SpriteResolution {
        let t = (now - self.bot.action_start).max(0.0);
        let mut offx = 0.0_f32;
        let mut offy = 0.0_f32;
        let mut jump = 0.0_f32;
        let mut hover = 0.0_f32;
        let flip_h = false;

        if matches!(self.bot.action, ActionState::Teleport { .. }) && t > 0.4 && t < 0.8 {
            return SpriteResolution::Hidden;
        }

        let (anim_name, idx): (String, usize) = match &self.bot.action {
            ActionState::Walking(dir) => (
                dir.anim_name().to_string(),
                self.pick_index(dir.anim_name(), self.bot.physics.phase),
            ),
            ActionState::Drowsy => {
                let nod = 0.5 - 0.5 * ((t / DROWSY_TIME).min(1.0) * 2.0 * PI * 1.5).cos();
                offx = (1.5 * (t * 2.0).sin()) as f32;
                offy = (3.0 * nod) as f32;
                ("face_sleepy".into(), self.pick_index("face_sleepy", t * 0.5))
            }
            ActionState::LieDown => (
                "lie_sl".into(),
                self.once_index("lie_sl", (t / LIE_TIME).min(1.0).powf(1.7)),
            ),
            ActionState::Sleep { .. } => {
                if t < 0.8 {
                    offy = (-((t * 13.0).sin().abs()) * 7.0 * (-t * 7.0).exp()) as f32;
                }
                ("sleep_breath".into(), self.pick_index("sleep_breath", t / 3.4))
            }
            ActionState::Startle => {
                offx = ((t * 70.0).sin() * 3.0 * (-t * 5.0).exp()) as f32;
                offy = (-18.0 * (-t * 9.0).exp() * (t * 10.0).cos().abs()) as f32;
                ("lie_open".into(), 0)
            }
            ActionState::Rise => (
                "lie_up".into(),
                self.once_index("lie_up", 1.0 - fx::smooth(t / RISE_TIME)),
            ),
            ActionState::Grumpy { lines, ends, .. } => {
                let i = ends
                    .iter()
                    .position(|&e| t < e)
                    .unwrap_or_else(|| ends.len().saturating_sub(1));
                let start = if i > 0 { ends[i - 1] } else { 0.0 };
                let lt = t - start;
                let (_, face) = &lines[i];
                if *face == MoodKind::Angry {
                    let hop = if lt < 0.92 {
                        -((PI * lt * 2.2).sin().abs()) * 7.0
                    } else {
                        0.0
                    };
                    let annoy_boost = if now < self.bot.annoy_until { 3.0 } else { 0.0 };
                    let mad = 1.0 + 3.0 * (1.0 - lt).max(0.0) + annoy_boost;
                    offx = (mad * (now * 52.0).sin()) as f32;
                    offy = hop as f32;
                    ("face_angry".into(), 0)
                } else {
                    offx = (2.0 * (now * 2.2).sin()) as f32;
                    offy = 2.5;
                    ("face_sleepy".into(), self.pick_index("face_sleepy", now * 0.5))
                }
            }
            ActionState::Stretch { .. } => {
                ("stretch".into(), self.once_index("stretch", t / 1.8))
            }
            ActionState::Wave => {
                let u = (t / WAVE_TIME).clamp(0.0, 1.0);
                let progress = 0.75 * u + 0.25 * fx::smooth(u);
                ("wave".into(), self.once_index("wave", progress))
            }
            ActionState::Jump => {
                let u = (t - JUMP_AIR_START) / (JUMP_AIR_END - JUMP_AIR_START);
                if u > 0.0 && u < 1.0 {
                    jump = (JUMP_HEIGHT * 4.0 * u * (1.0 - u)) as f32;
                }
                ("jump".into(), self.once_index("jump", t / 1.4))
            }
            ActionState::Gun { .. } => ("aim".into(), self.once_index("aim", t / 0.5)),
            ActionState::Dance => ("dance".into(), self.pick_index("dance", t * 0.9)),
            ActionState::Power => {
                let len = self
                    .assets
                    .animation_meta("power")
                    .map(|m| m.frames.len())
                    .unwrap_or(24)
                    .max(1);
                let release = POWER_TIME - 0.9;
                let k = if t < 1.0 {
                    12.0 * fx::smooth(t)
                } else if t < release {
                    12.0 - 4.0 * (0.5 - 0.5 * ((t - 1.0) * 2.0 * PI * 3.0 / (release - 1.0)).cos())
                } else {
                    12.0 + 12.0 * fx::smooth((t - release) / 0.9)
                };
                let frame_idx = ((k * len as f64 / 24.0).round() as usize) % len;
                ("power".into(), frame_idx)
            }
            ActionState::Fly { .. } => {
                let lift_raw = (t / 0.8)
                    .min((self.bot.action_end - now).max(0.0) / 1.0)
                    .min(1.0)
                    .max(0.0);
                let lift = lift_raw * lift_raw * (3.0 - 2.0 * lift_raw);
                hover = (lift * (32.0 + 6.0 * (now * 4.0).sin())) as f32;
                let name = if self.bot.physics.vx.abs() > 1.2 {
                    if self.bot.physics.vx > 0.0 {
                        "fly_right"
                    } else {
                        "fly_left"
                    }
                } else {
                    "fly_hover"
                };
                (name.into(), self.pick_index(name, now * 2.0))
            }
            ActionState::Toy(toy) => {
                if let Some(period) = toy.loop_period() {
                    let anim = match toy {
                        ToyKind::Football => "g_football",
                        ToyKind::Basket => "g_basket",
                        ToyKind::Juggle => "g_juggle",
                        ToyKind::Balloon => "g_balloon",
                        ToyKind::Bubbles => "g_bubbles",
                        ToyKind::Hoop => "g_hoop",
                        ToyKind::Rope => "g_rope",
                        ToyKind::Fireworks => "g_fireworks",
                        ToyKind::Snack => "g_snack",
                        ToyKind::Gift => "g_gift",
                        ToyKind::Flip | ToyKind::Moonwalk => unreachable!(),
                    };
                    (anim.into(), self.pick_index(anim, t / period))
                } else if *toy == ToyKind::Flip {
                    ("flip".into(), self.once_index("flip", t / 2.0))
                } else {
                    let anim = if t % 6.0 < 3.0 { "right" } else { "left" };
                    (anim.into(), self.pick_index(anim, t))
                }
            }
            ActionState::Teleport { .. } => {
                ("teleport".into(), self.pick_index("teleport", t * 1.5))
            }
            ActionState::Idle => {
                if let Some((face, until)) = self.bot.mood {
                    if now < until {
                        let anim = face.anim_name();
                        (anim.into(), self.pick_index(anim, now * 0.5))
                    } else if now % 4.0 < 0.13 {
                        ("face_blink".into(), 0)
                    } else {
                        ("idle".into(), self.pick_index("idle", now * 0.45))
                    }
                } else if now % 4.0 < 0.13 {
                    ("face_blink".into(), 0)
                } else {
                    ("idle".into(), self.pick_index("idle", now * 0.45))
                }
            }
        };

        let anim_key = if self.assets.animation_meta(&anim_name).is_some() {
            anim_name
        } else {
            "idle".to_string()
        };
        let (handle, width, height) = match self.get_frame_handle(&anim_key, idx, flip_h) {
            Some(frame) => frame,
            None => return SpriteResolution::KeepPrevious,
        };
        let hoop_frame_count = self
            .assets
            .animation_meta("g_hoop")
            .map(|m| m.frames.len())
            .unwrap_or(48);

        SpriteResolution::Frame(SpriteDraw {
            handle,
            width,
            height,
            offx,
            offy,
            hover,
            jump,
            hoop_frame_count,
        })
    }

    pub fn active_bubble_text(&self, now: f64) -> Option<String> {
        if let ActionState::Gun { joke } = &self.bot.action {
            if now - self.bot.action_start > 1.5 {
                return Some(joke.clone());
            }
        }
        if let Some((txt, until)) = &self.bot.bubble {
            if now < *until && !txt.is_empty() {
                return Some(txt.clone());
            }
        }
        if let Some(fe) = self.bot.focus_end {
            let left = (fe - now).max(0.0) as u64;
            return Some(format!("{:02}:{:02}", left / 60, left % 60));
        }
        None
    }

    pub fn view(&self) -> Element<'_, AppEvent> {
        let now = self.now_secs();
        let origin = self.robot_origin();
        let sprite_rect = self.sprite_bounds();
        let viewport = self.viewport.get();
        let sprite = self.current_sprite.clone();
        let bubble = self.active_bubble_text(now);

        let canvas_view: Element<'_, AppEvent> = Canvas::new(RobotCanvas {
            app: self,
            now,
            origin,
            sprite,
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        let (ar, ag, ab) = self.bot.settings.accent_theme.accent_rgb8();
        let accent_color = Color::from_rgb8(ar, ag, ab);

        let bubble_layer: Element<'_, AppEvent> = if let Some(bubble_text) = bubble {
            let bubble_box = container(
                text(bubble_text)
                    .size(14)
                    .color(Color::from_rgb8(0xE8, 0xFB, 0xFF))
                    .shaping(text::Shaping::Advanced),
            )
            .padding([6, 12])
            .max_width(240)
            .style(move |_| container::Style {
                background: Some(Color::from_rgba8(0x0D, 0x1B, 0x2A, 0.94).into()),
                border: Border {
                    color: accent_color,
                    width: 2.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            });

            let centered_above_robot = container(bubble_box)
                .width(Length::Fixed(W))
                .align_x(alignment::Horizontal::Center);

            let bubble_top = (sprite_rect.y - 44.0).max(4.0);
            let bubble_left = (sprite_rect.x + sprite_rect.width * 0.5 - W * 0.5)
                .clamp(0.0, (viewport.width - W).max(0.0));

            container(centered_above_robot)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: bubble_top,
                    left: bubble_left,
                    right: 0.0,
                    bottom: 0.0,
                })
                .into()
        } else {
            Space::new().width(0).height(0).into()
        };

        if let Some(overlay_elem) = ui::view_overlay(
            &self.overlay,
            &self.tasks.items,
            &self.bot,
            sprite_rect,
            viewport,
            self.fullscreen_overlay,
        ) {
            stack![canvas_view, bubble_layer, overlay_elem].into()
        } else {
            stack![canvas_view, bubble_layer].into()
        }
    }
}

struct RobotCanvas<'a> {
    app: &'a RobotApp,
    now: f64,
    origin: Point,
    sprite: Option<SpriteDraw>,
}

impl<'a> canvas::Program<AppEvent> for RobotCanvas<'a> {
    type State = CanvasInteraction;

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        _bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<AppEvent>> {
        let robot_rect = Rectangle::new(self.origin, Size::new(W, H));
        let pos = cursor.position()?;
        let inside_robot = robot_rect.contains(pos);

        match event {
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.left_down {
                    if !state.dragging && state.press_pos.distance(pos) > 6.0 {
                        state.dragging = true;
                        return Some(canvas::Action::publish(AppEvent::DragStart(
                            state.press_pos.x,
                            state.press_pos.y,
                        )));
                    }
                    if state.dragging {
                        return Some(canvas::Action::publish(AppEvent::DragMove(pos.x, pos.y)));
                    }
                } else if inside_robot {
                    return Some(canvas::Action::publish(AppEvent::Pet(
                        pos.x - self.origin.x,
                        pos.y - self.origin.y,
                    )));
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if inside_robot =>
            {
                state.left_down = true;
                state.dragging = false;
                state.press_pos = pos;
                return Some(canvas::Action::capture());
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.left_down =>
            {
                state.left_down = false;
                if state.dragging {
                    state.dragging = false;
                    return Some(canvas::Action::publish(AppEvent::DragEnd));
                } else if inside_robot {
                    let now_inst = Instant::now();
                    let is_double = state
                        .last_click_at
                        .is_some_and(|prev| now_inst.duration_since(prev).as_millis() < 350);
                    if is_double {
                        state.last_click_at = None;
                        return Some(canvas::Action::publish(AppEvent::DoubleClick));
                    } else {
                        state.last_click_at = Some(now_inst);
                        return Some(canvas::Action::publish(AppEvent::LeftClick));
                    }
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
                if inside_robot =>
            {
                return Some(canvas::Action::publish(AppEvent::RightClick).and_capture());
            }
            _ => {}
        }

        None
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<iced::Renderer>> {
        if self.app.fullscreen_overlay && bounds.width > 100.0 && bounds.height > 100.0 {
            self.app.viewport.set(bounds.size());
        }
        let mut frame = Frame::new(renderer, bounds.size());
        let t = (self.now - self.app.bot.action_start).max(0.0);
        let accent = self.app.bot.settings.accent_theme.accent_rgb8();

        match &self.app.bot.action {
            ActionState::Power => fx::draw_power_back(&mut frame, self.origin, self.now, t, accent),
            ActionState::Toy(ToyKind::Hoop) => {
                if let Some(sp) = &self.sprite {
                    fx::draw_hoop(
                        &mut frame,
                        self.origin,
                        (sp.width as f32 / SPRITE_SCALE).round() as u32,
                        (sp.height as f32 / SPRITE_SCALE).round() as u32,
                        sp.hoop_frame_count,
                        t,
                        false,
                    );
                }
            }
            ActionState::Teleport { .. } => {
                fx::draw_teleport_glow(&mut frame, self.origin, self.now, accent);
            }
            ActionState::Fly { .. } => {
                let hover = self.sprite.as_ref().map(|s| s.hover).unwrap_or(0.0);
                fx::draw_fly_smoke(
                    &mut frame,
                    self.origin,
                    self.now,
                    self.app.bot.physics.vx,
                    self.app.bot.physics.vy,
                    hover,
                );
            }
            _ => {}
        }

        if let Some(sp) = &self.sprite {
            let dest = self.app.sprite_bounds();
            frame.draw_image(
                dest,
                CanvasImage::new(sp.handle.clone())
                    .filter_method(FilterMethod::Linear)
                    .snap(false),
            );
        }

        match &self.app.bot.action {
            ActionState::Toy(ToyKind::Hoop) => {
                if let Some(sp) = &self.sprite {
                    fx::draw_hoop(
                        &mut frame,
                        self.origin,
                        (sp.width as f32 / SPRITE_SCALE).round() as u32,
                        (sp.height as f32 / SPRITE_SCALE).round() as u32,
                        sp.hoop_frame_count,
                        t,
                        true,
                    );
                }
            }
            ActionState::Toy(ToyKind::Moonwalk) => {
                fx::draw_moonwalk_notes(&mut frame, self.origin, t);
            }
            ActionState::Power => fx::draw_power_front(&mut frame, self.origin, self.now, t, accent),
            ActionState::Gun { .. } => fx::draw_gun(&mut frame, self.origin, t, accent),
            _ => {}
        }

        fx::draw_hearts(&mut frame, self.origin, self.now, self.app.bot.hearts_until);

        let is_sleep = matches!(self.app.bot.action, ActionState::Sleep { .. });
        let is_grumpy_angry = match &self.app.bot.action {
            ActionState::Grumpy { lines, ends, .. } => {
                let idx = ends
                    .iter()
                    .position(|&e| t < e)
                    .unwrap_or_else(|| ends.len().saturating_sub(1));
                lines.get(idx).map(|(_, m)| *m == MoodKind::Angry).unwrap_or(false)
            }
            _ => false,
        };
        if is_sleep || is_grumpy_angry {
            fx::draw_sleep_fx(
                &mut frame,
                self.origin,
                self.now,
                self.app.bot.action_start,
                is_sleep,
                is_grumpy_angry,
            );
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        _bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor
            .position()
            .is_some_and(|p| Rectangle::new(self.origin, Size::new(W, H)).contains(p))
        {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

pub fn flip_rgba_horizontal(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let mut out = vec![0u8; rgba.len()];
    for y in 0..h {
        let row_start = y * w * 4;
        for x in 0..w {
            let src = row_start + x * 4;
            let dst = row_start + (w - 1 - x) * 4;
            out[dst..dst + 4].copy_from_slice(&rgba[src..src + 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flip_rgba_horizontal() {
        let src = vec![255, 0, 0, 255, 0, 0, 255, 128];
        let flipped = flip_rgba_horizontal(2, 1, &src);
        assert_eq!(flipped, vec![0, 0, 255, 128, 255, 0, 0, 255]);
    }

    #[test]
    fn test_input_region_throttling_threshold() {
        let base = vec![(100, 200, 400, 442)];
        // 1..5px movement must be ignored to avoid per-tick wl_surface.commit spam
        assert!(!input_regions_changed_significantly(
            &base,
            &[(105, 204, 400, 442)],
            6,
        ));
        // >= 6px movement must update input region
        assert!(input_regions_changed_significantly(
            &base,
            &[(106, 200, 400, 442)],
            6,
        ));
        assert!(input_regions_changed_significantly(
            &base,
            &[(100, 206, 400, 442)],
            6,
        ));
        // Opening or closing a menu/dialog must always update immediately
        let with_menu = vec![(100, 200, 400, 442), (510, 200, 250, 356)];
        assert!(input_regions_changed_significantly(&base, &with_menu, 6));
        assert!(input_regions_changed_significantly(&with_menu, &base, 6));
    }
}
