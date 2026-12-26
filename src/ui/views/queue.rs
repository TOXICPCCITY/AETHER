//! Right-panel queue: live play queue with drag-to-reorder (plus explicit
//! up/down buttons for keyboard users). Drag state lives in the app and is
//! driven by global pointer events.

use crate::app::{Aether, Message};
use crate::ui::theme::*;
use iced::widget::{button, column, container, mouse_area, row, scrollable, text};
use iced::{Element, Fill, Length};

pub fn view<'a>(app: &Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let mut col = column![
        row![
            text("Queue").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)).width(Fill),
            button(text("Clear").size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([5, 10])
                .style(button_style(palette, BtnVariant::Icon))
                .on_press(Message::QueueClear),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center),
    ]
    .spacing(10);

    if app.queue.is_empty() {
        col = col.push(
            text("Nothing queued. Play any track and it will appear here.")
                .size(13)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        );
        return container(col.padding(14)).width(Length::Fixed(300.0)).into();
    }

    let mut list = column![].spacing(2);
    for (i, track) in app.queue.iter().enumerate() {
        let is_current = app.current_idx == Some(i);
        let is_dragging = app.queue_drag.as_ref().map(|d| d.index) == Some(i);
        let title_color = if is_current { palette.accent } else { TEXT };
        let row_el = container(
            row![
                text(if is_current { "▶" } else { "≡" })
                    .size(12)
                    .style(move |_t: &iced::Theme| crate::ui::theme::txt(if is_current { title_color } else { TEXT_DIM }))
                    .width(18),
                column![
                    text(track.title.clone()).size(13).style(move |_t: &iced::Theme| crate::ui::theme::txt(title_color)),
                    text(track.display_artist().to_string())
                        .size(11)
                        .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
                ]
                .spacing(1)
                .width(Fill),
                button(text("↑").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                    .padding([3, 6])
                    .style(button_style(palette, BtnVariant::Icon))
                    .on_press(Message::QueueMoveUp(i)),
                button(text("↓").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                    .padding([3, 6])
                    .style(button_style(palette, BtnVariant::Icon))
                    .on_press(Message::QueueMoveDown(i)),
                button(text("×").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                    .padding([3, 7])
                    .style(button_style(palette, BtnVariant::Danger))
                    .on_press(Message::QueueRemoveAt(i)),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center)
            .padding([8, 8]),
        )
        .style(move |_t: &iced::Theme| container::Style {
            background: Some(if is_current {
                SURFACE_ALT.into()
            } else if is_dragging {
                SURFACE_HOVER.into()
            } else {
                Color::TRANSPARENT.into()
            }),
            border: iced::Border {
                color: if is_dragging { palette.accent_dim } else { BORDER },
                width: if is_dragging { 1.0 } else { 0.0 },
                radius: iced::border::Radius::new(8.0),
            },
            ..Default::default()
        })
        .width(Fill);
        list = list.push(
            mouse_area(row_el)
                .on_press(Message::QueueDragStart(i)),
        );
    }
    col = col.push(scrollable(list).width(Fill).height(Fill).style(crate::ui::theme::scrollable_style(palette)));
    col = col.push(
        text("Drag rows to reorder · click a row to play it")
            .size(11)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
    );

    container(col.padding(14)).width(Length::Fixed(300.0)).height(Fill).into()
}
