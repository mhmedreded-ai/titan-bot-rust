use iced::widget::{button, column, container, row, rule, scrollable, text, text_input};
use iced::{Border, Color, Element, Length, Padding, Point};

use titan_core::tasks::TaskItem;

use crate::fx::W;
use crate::menu::{self, menu_rect};
use crate::renderer::AppEvent;

pub const CARD_W: f32 = 306.0;
pub const CARD_H: f32 = 280.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveOverlay {
    None,
    ContextMenu,
    Assistant {
        input: String,
    },
    Tasks {
        title_input: String,
        when_input: String,
        error: String,
    },
    AskName {
        input: String,
    },
    SpeechCard {
        title: String,
        body: String,
    },
}

impl ActiveOverlay {
    pub fn is_open(&self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn needs_keyboard(&self) -> bool {
        matches!(
            self,
            Self::Assistant { .. } | Self::Tasks { .. } | Self::AskName { .. }
        )
    }

    pub fn rect(&self, origin: Point, fullscreen_overlay: bool) -> Option<(i32, i32, i32, i32)> {
        match self {
            Self::None => None,
            Self::ContextMenu => Some(menu_rect(origin, fullscreen_overlay)),
            _ => {
                let pos = card_position(origin, fullscreen_overlay);
                Some((
                    pos.x.round() as i32,
                    pos.y.round() as i32,
                    CARD_W as i32,
                    CARD_H as i32,
                ))
            }
        }
    }
}

pub fn card_position(origin: Point, fullscreen_overlay: bool) -> Point {
    if fullscreen_overlay {
        let x = if origin.x + W + 12.0 + CARD_W < 1880.0 {
            origin.x + W + 12.0
        } else {
            (origin.x - CARD_W - 12.0).max(8.0)
        };
        let y = origin.y.max(8.0);
        Point::new(x, y)
    } else {
        Point::new(7.0, 8.0)
    }
}

fn header_bar<'a>(
    title: impl Into<String>,
    accent: Color,
    extra_btn: Option<Element<'a, AppEvent>>,
) -> Element<'a, AppEvent> {
    let mut r = row![
        text(title.into())
            .size(14)
            .color(accent)
            .shaping(text::Shaping::Advanced)
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);

    if let Some(btn) = extra_btn {
        r = r.push(btn);
    }

    r = r.push(
        button(text("X").size(12).color(Color::from_rgb8(0xE8, 0xFB, 0xFF)))
            .padding([3, 8])
            .style(|_, _| button::Style {
                background: Some(Color::from_rgb8(0x1B, 0x30, 0x48).into()),
                border: Border {
                    radius: 4.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .on_press(AppEvent::CloseOverlay),
    );
    r.into()
}

fn action_button<'a>(label: &'a str, msg: AppEvent, accent: Color) -> Element<'a, AppEvent> {
    button(
        text(label)
            .size(13)
            .color(Color::from_rgb8(0x04, 0x10, 0x1C))
            .shaping(text::Shaping::Advanced),
    )
    .padding([5, 10])
    .style(move |_, _| button::Style {
        background: Some(accent.into()),
        border: Border {
            radius: 5.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .on_press(msg)
    .into()
}

pub fn view_overlay<'a>(
    overlay: &'a ActiveOverlay,
    tasks: &'a [TaskItem],
    bot: &titan_core::state::RobotState,
    origin: Point,
    fullscreen_overlay: bool,
) -> Option<Element<'a, AppEvent>> {
    let (ar, ag, ab) = bot.settings.accent_theme.accent_rgb8();
    let accent = Color::from_rgb8(ar, ag, ab);

    match overlay {
        ActiveOverlay::None => None,
        ActiveOverlay::ContextMenu => Some(menu::view_context_menu(bot, origin, fullscreen_overlay)),
        ActiveOverlay::Assistant { input } => {
            let content = column![
                header_bar("💬 Titan Assistant", accent, None),
                rule::horizontal(1),
                text("Ask anything / اسأل أي سؤال (help = commands)")
                    .size(12)
                    .color(Color::from_rgb8(0xB8, 0xE2, 0xF2))
                    .shaping(text::Shaping::Advanced),
                text_input("weather Cairo | ask Rust | calc 2^10 | remind 10 water", input)
                    .on_input(AppEvent::AssistantInput)
                    .on_submit(AppEvent::AssistantSubmit)
                    .padding(7)
                    .size(13),
                row![
                    action_button("Run", AppEvent::AssistantSubmit, accent),
                    action_button("Help", AppEvent::AssistantHelp, accent),
                ]
                .spacing(8),
                text("Examples: weather Cairo · ask الذكاء الاصطناعي · calc 2*(3+4) · remind 10 water · play")
                    .size(11)
                    .color(Color::from_rgb8(0x8B, 0xB8, 0xCC))
                    .shaping(text::Shaping::Advanced),
            ]
            .spacing(8);

            Some(wrap_card(content.into(), origin, fullscreen_overlay, accent))
        }
        ActiveOverlay::Tasks {
            title_input,
            when_input,
            error,
        } => {
            let mut list_col = column![].spacing(4);
            if tasks.is_empty() {
                list_col = list_col.push(
                    text("No tasks scheduled.")
                        .size(12)
                        .color(Color::from_rgb8(0x8B, 0xB8, 0xCC)),
                );
            } else {
                for (idx, t) in tasks.iter().enumerate() {
                    let row_item = row![
                        text(format!("{}  {}", t.due.format("%Y-%m-%d %H:%M"), t.title))
                            .size(12)
                            .color(Color::from_rgb8(0xE8, 0xFB, 0xFF))
                            .shaping(text::Shaping::Advanced)
                            .width(Length::Fill),
                        button(text("Del").size(11).color(Color::from_rgb8(0xFF, 0x8A, 0x8A)))
                            .padding([2, 6])
                            .style(|_, _| button::Style {
                                background: Some(Color::from_rgb8(0x28, 0x18, 0x24).into()),
                                border: Border {
                                    radius: 4.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            })
                            .on_press(AppEvent::TaskDelete(idx))
                    ]
                    .spacing(6)
                    .align_y(iced::Alignment::Center);
                    list_col = list_col.push(row_item);
                }
            }

            let mut content = column![
                header_bar("📝 AI TITANS - Tasks", accent, None),
                rule::horizontal(1),
                text_input("Task title", title_input)
                    .on_input(AppEvent::TaskTitleInput)
                    .on_submit(AppEvent::TaskAdd)
                    .padding(5)
                    .size(12),
                row![
                    text_input("When: +10 | 18:30 | 2026-12-20 09:00", when_input)
                        .on_input(AppEvent::TaskWhenInput)
                        .on_submit(AppEvent::TaskAdd)
                        .padding(5)
                        .size(12)
                        .width(Length::Fill),
                    action_button("Add", AppEvent::TaskAdd, accent),
                ]
                .spacing(6),
            ]
            .spacing(5);

            if !error.is_empty() {
                content = content.push(
                    text(error.as_str())
                        .size(11)
                        .color(Color::from_rgb8(0xFF, 0x7B, 0x7B)),
                );
            }

            content = content.push(scrollable(list_col).height(Length::Fill));

            Some(wrap_card(content.into(), origin, fullscreen_overlay, accent))
        }
        ActiveOverlay::AskName { input } => {
            let content = column![
                header_bar("👋 AI TITANS", accent, None),
                rule::horizontal(1),
                text("أنا Titan 👋  اسمك إيه؟ / What's your name?")
                    .size(13)
                    .color(Color::from_rgb8(0xE8, 0xFB, 0xFF))
                    .shaping(text::Shaping::Advanced),
                text_input("Your name...", input)
                    .on_input(AppEvent::AskNameInput)
                    .on_submit(AppEvent::AskNameSubmit)
                    .padding(7)
                    .size(13),
                action_button("تمام / Save", AppEvent::AskNameSubmit, accent),
            ]
            .spacing(10);

            Some(wrap_card(content.into(), origin, fullscreen_overlay, accent))
        }
        ActiveOverlay::SpeechCard { title, body } => {
            let read_btn = button(text("Read").size(12).color(Color::from_rgb8(0x04, 0x10, 0x1C)))
                .padding([3, 8])
                .style(move |_, _| button::Style {
                    background: Some(accent.into()),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .on_press(AppEvent::ReadCard);

            let content = column![
                header_bar(title.as_str(), accent, Some(read_btn.into())),
                rule::horizontal(1),
                scrollable(
                    text(body.as_str())
                        .size(13)
                        .color(Color::from_rgb8(0xE8, 0xFB, 0xFF))
                        .shaping(text::Shaping::Advanced)
                )
                .height(Length::Fill),
            ]
            .spacing(6);

            Some(wrap_card(content.into(), origin, fullscreen_overlay, accent))
        }
    }
}

fn wrap_card<'a>(
    inner: Element<'a, AppEvent>,
    origin: Point,
    fullscreen_overlay: bool,
    accent: Color,
) -> Element<'a, AppEvent> {
    let pos = card_position(origin, fullscreen_overlay);
    let card = container(inner)
        .width(Length::Fixed(CARD_W))
        .height(Length::Fixed(CARD_H))
        .padding(10)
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
