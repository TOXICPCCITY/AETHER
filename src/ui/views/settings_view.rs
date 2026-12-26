//! Settings: library folders + rescan, appearance, integrations
//! (Discord RPC, OS media keys), streaming provider and cache management.

use crate::app::{Aether, Message};
use crate::ui::theme::*;
use iced::widget::{button, column, container, row, scrollable, text, text_input, toggler};
use iced::{Element, Fill, Length};

pub fn view<'a>(app: &Aether) -> Element<'a, Message> {
    let palette = app.palette();
    let mut col = column![text("Settings").size(26).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT))].spacing(14);

    // -- Library ------------------------------------------------------------
    col = col.push(section("Library", palette));
    col = col.push(text(format!("{} tracks · {} albums · {} artists", app.tracks.len(), app.albums.len(), app.artists.len()))
        .size(13)
        .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)));
    let mut folder_list = column![].spacing(4);
    for (i, folder) in app.folders.iter().enumerate() {
        folder_list = folder_list.push(
            row![
                text(folder.display().to_string())
                    .size(13)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT))
                    .width(Fill),
                button(text("Remove").size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                    .padding([5, 10])
                    .style(button_style(palette, BtnVariant::Danger))
                    .on_press(Message::FolderRemove(i)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
    }
    col = col.push(folder_list);
    col = col.push(
        row![
            text_input("Path to a music folder…", &app.folder_input)
                .id("folder-input")
                .on_input(Message::FolderInputChanged)
                .on_submit(Message::FolderAdd)
                .padding(10)
                .width(Fill)
                .style(text_input_style(palette)),
            button(text("Add folder").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .padding([9, 14])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::FolderAdd),
            button(
                text(if app.scanning { "Scanning…" } else { "Rescan library" })
                    .size(13)
                    .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT))
            )
            .padding([9, 14])
            .style(button_style(palette, BtnVariant::Plain))
            .on_press(Message::RescanLibrary),
        ]
        .spacing(8),
    );
    if !app.scan_message.is_empty() {
        col = col.push(text(app.scan_message.clone()).size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)));
    }

    // -- Appearance ----------------------------------------------------------
    col = col.push(section("Appearance", palette));
    col = col.push(
        toggler(app.monochrome).style(crate::ui::theme::toggler_style(palette))
            .label("Monochrome mode (ignore cover accent)")
            .on_toggle(Message::MonochromeSet),
    );

    // -- Streaming -----------------------------------------------------------
    col = col.push(section("Online streaming (ad-free)", palette));
    col = col.push(
        row![
            provider_chip(app, palette, "yt-dlp"),
            provider_chip(app, palette, "piped"),
            text("Playback downloads audio into the local cache — no ads, fully seekable.")
                .size(12)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    );
    col = col.push(
        row![
            text(format!("Stream cache: {} · {} MB", app.cache_dir.display(), app.cache_size_bytes as f64 / 1_048_576.0))
                .size(12)
                .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM))
                .width(Fill),
            button(text("Clear cache").size(12).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)))
                .padding([6, 12])
                .style(button_style(palette, BtnVariant::Danger))
                .on_press(Message::ClearStreamCache),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    );
    col = col.push(
        text(format!("yt-dlp: {}", if app.yt_dlp_available { "found" } else { "not found — install: winget install yt-dlp.yt-dlp, then restart AETHER" }))
            .size(12)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
    );

    // -- Integrations ---------------------------------------------------------
    col = col.push(section("Integrations", palette));
    col = col.push(
        toggler(app.media_keys_enabled).style(crate::ui::theme::toggler_style(palette))
            .label("OS media keys & taskbar controls (SMTC / MPRIS)")
            .on_toggle(Message::MediaKeysSet),
    );
    col = col.push(
        toggler(app.discord_enabled).style(crate::ui::theme::toggler_style(palette))
            .label("Discord Rich Presence")
            .on_toggle(Message::DiscordEnabledSet),
    );
    col = col.push(
        row![
            text_input("Discord application ID", &app.discord_id_input)
                .id("discord-id-input")
                .on_input(Message::DiscordIdInput)
                .on_submit(Message::DiscordIdApply)
                .padding(10)
                .width(Length::Fixed(320.0))
                .style(text_input_style(palette)),
            button(text("Apply").size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
                .padding([9, 14])
                .style(button_style(palette, BtnVariant::Plain))
                .on_press(Message::DiscordIdApply),
            text(
                if app.discord_connected {
                    "Connected to Discord"
                } else if app.discord_enabled {
                    "Discord RPC on (connects when Discord is running)"
                } else {
                    "Create an app at discord.com/developers, paste its ID, upload a \"cover\" asset"
                }
            )
            .size(12)
            .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_DIM)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    );

    // -- About ---------------------------------------------------------------
    col = col.push(section("About", palette));
    col = col.push(
        text(format!(
            "AETHER {} · native iced/wgpu UI · symphonia + cpal audio · output {} Hz",
            env!("CARGO_PKG_VERSION"),
            app.engine_sample_rate
        ))
        .size(12)
        .style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT_FAINT)),
    );

    scrollable(container(col.padding([20, 24])).width(Fill))
        .style(crate::ui::theme::scrollable_style(palette))
        .width(Fill)
        .height(Fill)
        .into()
}

fn section<'a>(name: &str, palette: Palette) -> Element<'a, Message> {
    let _ = palette;
    text(name.to_string()).size(17).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)).into()
}

fn provider_chip<'a>(app: &Aether, palette: Palette, provider: &str) -> Element<'a, Message> {
    let active = app.provider == provider;
    let variant = if active { BtnVariant::PlainActive } else { BtnVariant::Plain };
    button(text(provider.to_string()).size(13).style(|_t: &iced::Theme| crate::ui::theme::txt(TEXT)))
        .padding([8, 14])
        .style(button_style(palette, variant))
        .on_press(Message::ProviderSet(provider.to_string()))
        .into()
}
