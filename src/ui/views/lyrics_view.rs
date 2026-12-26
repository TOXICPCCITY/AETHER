//! Synced karaoke lyrics panel: local `.lrc` or LRCLIB, auto-scrolling to
//! the active line.

use crate::app::{Aether, Message};
use crate::integrations::lyrics::active_line;
use crate::ui::theme::*;
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Fill, Length};

pub const LYRIC_LINE_H: f32 = 34.0;

pub fn view<'a>(app: &Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let header = row![
        text("Lyrics").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)).width(Fill),
        button(text("Fetch").size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
            .padding([5, 10])
            .style(button_style(palette, BtnVariant::Plain))
            .on_press(Message::LyricsRefetch),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    if app.lyrics.is_empty() {
        let msg = if app.lyrics_loading {
            "Fetching lyrics…"
        } else if app.lyrics_source.is_empty() {
            "No lyrics for this track yet."
        } else {
            app.lyrics_source.as_str()
        };
        return container(
            column![
                header,
                text(msg.to_string()).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
                text("Synced lyrics come from a .lrc file next to the audio, or from LRCLIB.")
                    .size(11)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
            ]
            .spacing(8)
            .padding(14),
        )
        .width(Length::Fixed(300.0))
        .into();
    }

    let current = active_line(&app.lyrics, app.position_secs);
    let mut lines = column![].spacing(0);
    for (i, line) in app.lyrics.iter().enumerate() {
        let is_active = i == current;
        let color = if is_active {
            palette.accent
        } else if i < current {
            TEXT_FAINT
        } else {
            TEXT_DIM
        };
        lines = lines.push(
            container(
                text(line.text.clone())
                    .size(if is_active { 17 } else { 14 })
                    .style(move |_t: &iced::Theme| crate::ui::theme::txt(color)),
            )
            .height(Length::Fixed(LYRIC_LINE_H))
            .center_y(Length::Fixed(LYRIC_LINE_H))
            .width(Fill),
        );
    }

    let body = scrollable(lines.width(Fill))
        .id(scrollable::Id::new("lyrics-scroll"))
        .width(Fill)
        .height(Fill)
        .style(crate::ui::theme::scrollable_style(palette));

    container(
        column![
            header,
            text(format!("Source: {}", app.lyrics_source))
                .size(11)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
            body,
        ]
        .spacing(8)
        .padding(14),
    )
    .width(Length::Fixed(300.0))
    .height(Fill)
    .into()
}
