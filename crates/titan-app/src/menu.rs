use iced::widget::{button, column, container, row, rule, scrollable, text};
use iced::{Border, Color, Element, Length, Padding, Point, Rectangle, Size};

use titan_core::state::{ActionState, RobotState, ToyKind};
use titan_core::storage::AccentTheme;

use crate::renderer::AppEvent;

pub const MENU_W: f32 = 250.0;
pub const MENU_H: f32 = 356.0;

#[derive(Debug, Clone)]
pub enum MenuAction {
    OpenAssistant,
    OpenTasks,
    OpenAskName,
    PlayToy(ToyKind),
    Prank,
    Fly,
    Power,
    Teleport,
    Dance,
    Jump,
    SleepOrWake,
    Focus,
    ToggleFollowMouse,
    TogglePranks,
    ToggleSound,
    ToggleSteps,
    ToggleVoice,
    ToggleReadSelect,
    SetTheme(AccentTheme),
    CloseMenu,
    Quit,
}

pub fn menu_position(sprite_rect: Rectangle, viewport: Size, fullscreen_overlay: bool) -> Point {
    if fullscreen_overlay {
        let right_x = sprite_rect.x + sprite_rect.width + 14.0;
        let x = if right_x + MENU_W + 8.0 <= viewport.width {
            right_x
        } else {
            (sprite_rect.x - MENU_W - 14.0).clamp(8.0, (viewport.width - MENU_W - 8.0).max(8.0))
        };
        let y = (sprite_rect.y - 12.0).clamp(8.0, (viewport.height - MENU_H - 8.0).max(8.0));
        Point::new(x, y)
    } else {
        Point::new(35.0, 6.0)
    }
}

pub fn menu_rect(
    sprite_rect: Rectangle,
    viewport: Size,
    fullscreen_overlay: bool,
) -> (i32, i32, i32, i32) {
    let pos = menu_position(sprite_rect, viewport, fullscreen_overlay);
    (
        pos.x.round() as i32,
        pos.y.round() as i32,
        MENU_W as i32,
        MENU_H as i32,
    )
}

fn menu_btn<'a>(label: impl Into<String>, action: MenuAction, accent: Color) -> Element<'a, AppEvent> {
    button(
        text(label.into())
            .size(13)
            .color(Color::from_rgb8(0xE8, 0xFB, 0xFF))
            .shaping(text::Shaping::Advanced),
    )
    .width(Length::Fill)
    .padding([4, 8])
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if hovered {
                    accent
                } else {
                    Color::from_rgb8(0x0D, 0x1B, 0x2A)
                }
                .into(),
            ),
            text_color: if hovered {
                Color::from_rgb8(0x04, 0x10, 0x1C)
            } else {
                Color::from_rgb8(0xE8, 0xFB, 0xFF)
            },
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .on_press(AppEvent::Menu(action))
    .into()
}

fn check_label(checked: bool, label: &str) -> String {
    if checked {
        format!("[✓] {label}")
    } else {
        format!("[ ] {label}")
    }
}

pub fn view_context_menu<'a>(
    bot: &RobotState,
    sprite_rect: Rectangle,
    viewport: Size,
    fullscreen_overlay: bool,
) -> Element<'a, AppEvent> {
    let pos = menu_position(sprite_rect, viewport, fullscreen_overlay);
    let sleep_label = if bot.action.is_asleep() || matches!(bot.action, ActionState::Drowsy) {
        "☀ Wake up"
    } else {
        "😴 Sleep"
    };

    let (ar, ag, ab) = bot.settings.accent_theme.accent_rgb8();
    let accent = Color::from_rgb8(ar, ag, ab);

    let header = row![
        text("⚡ AI TITANS")
            .size(14)
            .color(accent)
            .shaping(text::Shaping::Advanced)
            .width(Length::Fill),
        button(text("✕").size(12).color(Color::from_rgb8(0xE8, 0xFB, 0xFF)))
            .padding([2, 6])
            .style(|_, _| button::Style {
                background: Some(Color::from_rgb8(0x16, 0x2A, 0x40).into()),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(AppEvent::Menu(MenuAction::CloseMenu))
    ]
    .align_y(iced::Alignment::Center);

    let theme_row = AccentTheme::ALL.into_iter().fold(
        row![].spacing(4),
        |r, theme_opt| {
            let active = bot.settings.accent_theme == theme_opt;
            let (tr, tg, tb) = theme_opt.accent_rgb8();
            let chip_color = Color::from_rgb8(tr, tg, tb);
            let btn = button(
                text(theme_opt.label())
                    .size(10)
                    .color(if active {
                        Color::from_rgb8(0x04, 0x10, 0x1C)
                    } else {
                        Color::from_rgb8(0xE8, 0xFB, 0xFF)
                    }),
            )
            .padding([3, 5])
            .style(move |_, _| button::Style {
                background: Some(
                    if active {
                        chip_color
                    } else {
                        Color::from_rgb8(0x16, 0x2A, 0x40)
                    }
                    .into(),
                ),
                border: Border {
                    color: chip_color,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..Default::default()
            })
            .on_press(AppEvent::Menu(MenuAction::SetTheme(theme_opt)));
            r.push(btn)
        },
    );

    let items = scrollable(
        column![
            menu_btn("💬 Assistant...", MenuAction::OpenAssistant, accent),
            menu_btn("📝 Tasks & reminders...", MenuAction::OpenTasks, accent),
            menu_btn("✏ Change my name...", MenuAction::OpenAskName, accent),
            rule::horizontal(1),
            text("🎨 Accent Theme")
                .size(11)
                .color(accent)
                .shaping(text::Shaping::Advanced),
            theme_row,
            rule::horizontal(1),
            menu_btn("⚽ Football", MenuAction::PlayToy(ToyKind::Football), accent),
            menu_btn("🏀 Basketball", MenuAction::PlayToy(ToyKind::Basket), accent),
            menu_btn("🤹 Juggling", MenuAction::PlayToy(ToyKind::Juggle), accent),
            menu_btn("⭕ Hula hoop", MenuAction::PlayToy(ToyKind::Hoop), accent),
            menu_btn("🎯 Toy gun prank", MenuAction::Prank, accent),
            rule::horizontal(1),
            menu_btn("🚀 Jet fly", MenuAction::Fly, accent),
            menu_btn("🔵 Blue power", MenuAction::Power, accent),
            menu_btn("✨ Teleport", MenuAction::Teleport, accent),
            menu_btn("💃 Dance", MenuAction::Dance, accent),
            menu_btn("⬆ Jump", MenuAction::Jump, accent),
            menu_btn(sleep_label, MenuAction::SleepOrWake, accent),
            menu_btn("⏱ Focus 25 min", MenuAction::Focus, accent),
            rule::horizontal(1),
            menu_btn(
                check_label(bot.settings.follow_mouse, "🖱 Follow mouse"),
                MenuAction::ToggleFollowMouse,
                accent,
            ),
            menu_btn(
                check_label(bot.settings.pranks_on, "🎭 Pranks"),
                MenuAction::TogglePranks,
                accent,
            ),
            menu_btn(
                check_label(bot.settings.sound_on, "🔊 Sounds"),
                MenuAction::ToggleSound,
                accent,
            ),
            menu_btn(
                check_label(bot.settings.steps_on, "👣 Footsteps"),
                MenuAction::ToggleSteps,
                accent,
            ),
            menu_btn(
                check_label(bot.settings.voice_on, "🗣 Voice reminders"),
                MenuAction::ToggleVoice,
                accent,
            ),
            menu_btn(
                check_label(bot.settings.read_select, "📖 Read selected words"),
                MenuAction::ToggleReadSelect,
                accent,
            ),
            rule::horizontal(1),
            menu_btn("⏻ Quit", MenuAction::Quit, accent),
        ]
        .spacing(2),
    )
    .height(Length::Fill);

    let card = container(column![header, rule::horizontal(1), items].spacing(4))
        .width(Length::Fixed(MENU_W))
        .height(Length::Fixed(MENU_H))
        .padding(8)
        .style(move |_| container::Style {
            background: Some(Color::from_rgba8(0x0D, 0x1B, 0x2A, 0.96).into()),
            border: Border {
                color: accent,
                width: 2.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        });

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding {
            top: pos.y,
            left: pos.x,
            right: 0.0,
            bottom: 0.0,
        })
        .into()
}
