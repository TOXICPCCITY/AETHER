//! Equalizer & DSP page: 10-band parametric EQ, preamp, bass boost,
//! ReplayGain, crossfade and gapless controls. Every control writes straight
//! into the audio engine and persists to settings.

use crate::app::{Aether, Message};
use crate::audio::dsp::{EqParams, EQ_BANDS_HZ};
use crate::ui::theme::*;
use iced::widget::{button, column, container, row, scrollable, slider, text, toggler};
use iced::{Element, Fill, Length};

pub fn view<'a>(app: &Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let eq = &app.eq;
    let mut col = column![
        text("Equalizer & DSP").size(26).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)),
        text("Real-time parametric EQ running in the audio pipeline.")
            .size(13)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
    ]
    .spacing(4);

    // Toggles row.
    col = col.push(
        row![
            toggler(eq.enabled).style(crate::ui::theme::toggler_style(palette))
                .label("EQ enabled")
                .on_toggle(Message::EqEnabledSet),
            toggler(eq.replay_gain).style(crate::ui::theme::toggler_style(palette))
                .label("ReplayGain normalization")
                .on_toggle(Message::ReplayGainSet),
            toggler(app.gapless).style(crate::ui::theme::toggler_style(palette))
                .label("Gapless playback")
                .on_toggle(Message::GaplessSet),
        ]
        .spacing(36),
    );

    // Presets.
    let mut preset_row = row![].spacing(8);
    for name in EqParams::PRESETS {
        preset_row = preset_row.push(
            button(text(name.to_string()).size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .padding([7, 12])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::EqPreset(name.to_string())),
        );
    }
    col = col.push(preset_row);
    col = col.push(
        button(text("Reset").size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
            .padding([7, 12])
            .style(button_style(palette, BtnVariant::Plain))
            .on_press(Message::EqReset),
    );

    // Preamp + bass + crossfade.
    col = col.push(slider_row(
        "Preamp".to_string(),
        format!("{:.1} dB", eq.preamp_db),
        slider(-12.0..=12.0, eq.preamp_db, Message::EqPreampSet).width(Fill).style(crate::ui::theme::slider_style(palette)).into(),
    ));
    col = col.push(slider_row(
        "Bass boost".to_string(),
        format!("{:.1} dB", eq.bass_boost_db),
        slider(0.0..=12.0, eq.bass_boost_db, Message::EqBassSet).width(Fill).style(crate::ui::theme::slider_style(palette)).into(),
    ));
    col = col.push(slider_row(
        "Crossfade".to_string(),
        format!("{:.0}s", app.crossfade_secs),
        slider(0.0..=12.0, app.crossfade_secs, Message::CrossfadeSet).width(Fill).style(crate::ui::theme::slider_style(palette)).into(),
    ));

    // Band sliders.
    let mut bands = column![].spacing(6);
    for (i, freq) in EQ_BANDS_HZ.iter().enumerate() {
        let gain = eq.gains_db.get(i).copied().unwrap_or(0.0);
        bands = bands.push(slider_row(
            band_label(*freq),
            format!("{gain:+.1} dB"),
            slider(-12.0..=12.0, gain, move |v| Message::EqGainSet(i, v)).width(Fill).style(crate::ui::theme::slider_style(palette)).into(),
        ));
    }
    col = col.push(container(bands).style(|_t: &iced::Theme| surface_container(12.0)).padding(16));

    scrollable(container(col.spacing(16).padding([20, 24])).width(Fill))
        .style(crate::ui::theme::scrollable_style(palette))
        .width(Fill)
        .height(Fill)
        .into()
}

fn band_label(freq: f32) -> String {
    if freq >= 1000.0 {
        format!("{} kHz", freq / 1000.0)
    } else {
        format!("{freq:.0} Hz")
    }
}

fn slider_row<'a>(label: String, value: String, slider_el: Element<'a, Message>) -> Element<'a, Message> {
    row![
        text(label).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)).width(Length::Fixed(90.0)),
        slider_el,
        text(value).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)).width(Length::Fixed(70.0)),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center)
    .into()
}
