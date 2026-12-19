use meridian_style::DIM;
use meridian_toolkit::{paint, prelude::*};

use crate::{
    app::{Agora, Message},
    format::format_bytes,
    model::{FlatpakScope, LocalFileKind, LocalPackageInfo},
    tr,
    ui::widgets::inline_job_bar,
};

pub fn page(app: &Agora, info: &LocalPackageInfo, flatpak_scope: FlatpakScope) -> Page<Message> {
    let is_flatpak = matches!(
        info.kind,
        LocalFileKind::FlatpakRef | LocalFileKind::FlatpakRepo | LocalFileKind::FlatpakBundle
    );
    let blocked_reason = if is_flatpak && !app.flatpak_availability.is_available() {
        Some(tr!("local-flatpak-unavailable"))
    } else if !is_flatpak && !app.native_availability.is_available() {
        Some(tr!("local-native-unavailable"))
    } else {
        None
    };

    let mut page_sections: Vec<View<Message>> = vec![header_view(info)];
    if !info.signed {
        page_sections.push(callout_box(
            Some(paint::WARNING),
            label(tr!("local-unsigned-warning")).wrap(),
        ));
    }
    page_sections.push(details_section(info, is_flatpak, flatpak_scope));
    page_sections.push(install_action_view(app, info, blocked_reason));

    Page::scrolled(sections(page_sections).margin(Insets {
        top: 12.0,
        ..Insets::default()
    }))
    .key(("local", info.path.display().to_string()))
    .title(info.name.clone())
}

fn header_view(info: &LocalPackageInfo) -> View<Message> {
    let kind_text = match info.kind {
        LocalFileKind::FlatpakRef => tr!("local-kind-flatpakref"),
        LocalFileKind::FlatpakRepo => tr!("local-kind-flatpakrepo"),
        LocalFileKind::FlatpakBundle => tr!("local-kind-flatpak-bundle"),
        LocalFileKind::Rpm => tr!("local-kind-rpm"),
        LocalFileKind::Deb => tr!("local-kind-deb"),
    };
    row![
        icon("package-x-generic-symbolic", 48.0).color(paint::ACCENT_TEXT),
        col![
            label(info.name.clone())
                .font(Font::TITLE)
                .wrap_words()
                .align(Align::Start, Align::Start),
            label(kind_text)
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM))
                .align(Align::Start, Align::Start),
            ..info.summary.as_ref().map(|summary| label(summary.clone())
                .wrap()
                .align(Align::Start, Align::Start)),
        ]
        .spacing(4.0)
        .align(Align::Fill, Align::Center)
        .expand_width(),
    ]
    .spacing(16.0)
    .align(Align::Fill, Align::Center)
    .into()
}

fn details_section(
    info: &LocalPackageInfo,
    is_flatpak: bool,
    flatpak_scope: FlatpakScope,
) -> View<Message> {
    let mut rows: Vec<View<Message>> = vec![
        list_row(tr!("local-file-path"))
            .subtitle(info.path.display().to_string())
            .into(),
        list_row(tr!("local-file-size"))
            .suffix(label(format_bytes(info.size_bytes)).color(Paint::Foreground(DIM)))
            .into(),
    ];
    if let Some(version) = &info.version {
        rows.push(
            list_row(tr!("detail-version"))
                .suffix(label(version.clone()).color(Paint::Foreground(DIM)))
                .into(),
        );
    }
    if let Some(remote_url) = &info.remote_url {
        rows.push(
            list_row(tr!("local-remote-url"))
                .subtitle(remote_url.clone())
                .into(),
        );
    }
    if is_flatpak {
        let selected = usize::from(flatpak_scope == FlatpakScope::System);
        rows.push(
            combo_row(
                tr!("flatpak-install-scope"),
                [tr!("scope-user"), tr!("scope-system")],
                selected,
                |idx| {
                    Message::SetLocalFileScope(if idx == 1 {
                        FlatpakScope::System
                    } else {
                        FlatpakScope::User
                    })
                },
            )
            .into(),
        );
    }
    section(tr!("details-information")).rows(rows).into()
}

fn install_action_view(
    app: &Agora,
    info: &LocalPackageInfo,
    blocked_reason: Option<String>,
) -> View<Message> {
    let target_key = format!("local:{}", info.path.display());
    if let Some(job) = app.job_for_target(&target_key) {
        return inline_job_bar(job);
    }
    let idle = app.jobs.is_empty();
    let primary_label = if info.kind == LocalFileKind::FlatpakRepo {
        tr!("action-add-source")
    } else {
        tr!("action-install")
    };
    let install_btn = button(primary_label)
        .large()
        .suggested()
        .enabled(blocked_reason.is_none() && idle)
        .on_press(Message::InstallLocalFile)
        .align(Align::Start, Align::Center);
    let reason = blocked_reason
        .or_else(|| (!idle).then(|| tr!("local-busy-wait")))
        .map(|text| {
            label(text)
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM))
                .align(Align::Start, Align::Start)
        });
    col![install_btn, ..reason].spacing(8.0).into()
}
