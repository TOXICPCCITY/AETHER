//! Floating bottom player bar: cover art, transport controls, interactive
//! FFT seekbar, volume, EQ shortcut, panel toggles and mini-player switch.

use crate::app::{Aether, Message, PanelKind, RepeatMode};
use crate::library::model::format_time;
use crate::ui::theme::*;
use crate::ui::visualizer::{seekbar_view, spectrum_view};
use crate::ui::views::track_list::initials;
use iced::widget::{button, column, container, row, slider, text, Image};
use iced::{Alignment, Element, Fill, Length};

pub fn view<'a>(app: &Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let current = app.current_track();

    // -- Left: cover + meta + like -------------------------------------------
    let cover: Element<Message> = match current.and_then(|t| app.cover_handle_for(t)) {
        Some(h) => Image::new(h).width(56).height(56).into(),
        None => container(
            text(initials(current.map(|t| t.title.as_str()).unwrap_or("AETHER")))
                .size(15)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        )
        .width(Length::Fixed(56.0))
        .height(Length::Fixed(56.0))
        .center_x(Length::Fixed(56.0))
        .center_y(Length::Fixed(56.0))
        .style(|_t: &iced::Theme| alt_container(8.0))
        .into(),
    };

    let (title, artist, liked) = match current {
        Some(t) => (t.title.clone(), t.display_artist().to_string(), t.favorite),
        None => ("Nothing playing".to_string(), "Pick a track to get started".to_string(), false),
    };
    let like_color = if liked { palette.accent } else { TEXT_DIM };

    let left = row![
        cover,
        column![
            text(title).size(14).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
            text(artist).size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        ]
        .spacing(2)
        .width(Length::Fixed(180.0)),
        button(text(if liked { "♥" } else { "♡" }).size(17).style(move |_t: &iced::Theme| crate::ui::theme::txt(like_color)))
            .padding([6, 8])
            .style(button_style(palette, BtnVariant::Icon))
            .on_press(Message::LikeCurrentToggle),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    // -- Center: transport + seekbar ------------------------------------------
    let shuffle_variant = if app.shuffle { BtnVariant::IconActive } else { BtnVariant::Icon };
    let repeat_label = match app.repeat {
        RepeatMode::Off => "↻",
        RepeatMode::All => "↻",
        RepeatMode::One => "↻¹",
    };
    let repeat_variant = if app.repeat == RepeatMode::Off {
        BtnVariant::Icon
    } else {
        BtnVariant::IconActive
    };
    let play_glyph = if app.is_playing { "❚❚" } else { "▶" };

    let transport = row![
        button(text("⇄").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([7, 10])
            .style(button_style(palette, shuffle_variant))
            .on_press(Message::ShuffleToggle),
        button(text("⏮").size(17).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
            .padding([7, 10])
            .style(button_style(palette, BtnVariant::Icon))
            .on_press(Message::PrevTrack),
        button(text(play_glyph).size(19).style(|_t: &iced::Theme| crate::ui::theme::txt(Color::BLACK)))
            .padding([9, 15])
            .style(button_style(palette, BtnVariant::Primary))
            .on_press(Message::TogglePlay),
        button(text("⏭").size(17).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
            .padding([7, 10])
            .style(button_style(palette, BtnVariant::Icon))
            .on_press(Message::NextTrack),
        button(text(repeat_label).size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([7, 10])
            .style(button_style(palette, repeat_variant))
            .on_press(Message::RepeatCycle),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let duration = if app.duration_secs > 0.0 {
        app.duration_secs
    } else {
        current.map(|t| t.duration_secs).unwrap_or(0.0)
    };
    let progress = if let Some(frac) = app.seek_preview {
        frac
    } else if duration > 0.0 {
        (app.position_secs / duration).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let shown_pos = if let Some(frac) = app.seek_preview {
        frac as f64 * duration
    } else {
        app.position_secs
    };

    let center = column![
        transport,
        row![
            text(format_time(shown_pos)).size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)).width(44),
            seekbar_view(progress, app.spectrum.clone(), palette.accent, SURFACE_ALT, TEXT),
            text(format_time(duration)).size(11).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)).width(44),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(2)
    .align_x(Alignment::Center)
    .width(Fill);

    // -- Right: mini visualizer, volume, shortcuts -----------------------------
    let volume_icon = if app.muted || app.volume <= 0.0 {
        "✕"
    } else if app.volume < 0.5 {
        "♪·"
    } else {
        "♪"
    };
    let queue_active = app.right_panel == PanelKind::Queue;
    let lyrics_active = app.right_panel == PanelKind::Lyrics;

    let right = row![
        spectrum_view(app.spectrum.clone(), palette.accent, palette.accent_dim, Length::Fixed(96.0), Length::Fixed(34.0)),
        button(text(volume_icon).size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([6, 8])
            .style(button_style(palette, BtnVariant::Icon))
            .on_press(Message::VolumeMuteToggle),
        slider(0.0..=1.0, app.volume, Message::VolumeChanged)
            .width(Length::Fixed(110.0))
            .style(crate::ui::theme::slider_style(palette)),
        button(text("☰").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([6, 9])
            .style(button_style(palette, BtnVariant::Icon))
            .on_press(Message::Navigate(crate::app::ViewKind::Equalizer)),
        button(text("≡").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([6, 9])
            .style(button_style(palette, if queue_active { BtnVariant::IconActive } else { BtnVariant::Icon }))
            .on_press(Message::ToggleRightPanel(PanelKind::Queue)),
        button(text("♪").size(16).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([6, 9])
            .style(button_style(palette, if lyrics_active { BtnVariant::IconActive } else { BtnVariant::Icon }))
            .on_press(Message::ToggleRightPanel(PanelKind::Lyrics)),
        button(text("⛶").size(15).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([6, 9])
            .style(button_style(palette, BtnVariant::Icon))
            .on_press(Message::MiniToggle),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(
        row![left, center, right]
            .spacing(16)
            .align_y(Alignment::Center)
            .padding([10, 16]),
    )
    .style(|_t: &iced::Theme| container::Style {
        background: Some(Color::from_rgba8(10, 10, 10, 0.92).into()),
        border: iced::Border {
            color: BORDER,
            width: 1.0,
            radius: iced::border::Radius::new(0.0),
        },
        text_color: Some(TEXT),
        ..Default::default()
    })
    .width(Fill)
    .into()
}
