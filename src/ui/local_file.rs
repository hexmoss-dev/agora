use meridian_style::DIM;
use meridian_toolkit::{paint, prelude::*};

use crate::{
    app::{Agora, Message},
    format::format_bytes,
    model::{FlatpakScope, LocalFileKind, LocalPackageInfo},
    tr,
};

pub fn page(app: &Agora, info: &LocalPackageInfo, flatpak_scope: FlatpakScope) -> Page<Message> {
    let mut page_sections: Vec<View<Message>> = Vec::new();

    let kind_text = match info.kind {
        LocalFileKind::FlatpakRef => tr!("local-kind-flatpakref"),
        LocalFileKind::FlatpakRepo => tr!("local-kind-flatpakrepo"),
        LocalFileKind::FlatpakBundle => tr!("local-kind-flatpak-bundle"),
        LocalFileKind::Rpm => tr!("local-kind-rpm"),
        LocalFileKind::Deb => tr!("local-kind-deb"),
    };

    let header = row![
        icon("package-x-generic-symbolic", 48.0).color(paint::ACCENT_TEXT),
        col![
            label(info.name.clone()).font(Font::TITLE).wrap_words(),
            label(kind_text)
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM)),
            ..info
                .summary
                .as_ref()
                .map(|summary| label(summary.clone()).wrap()),
        ]
        .spacing(4.0)
        .expand_width(),
    ]
    .spacing(16.0)
    .align(Align::Fill, Align::Center);
    page_sections.push(header.into());

    if !info.signed {
        page_sections.push(callout_box(
            Some(paint::WARNING),
            label(tr!("local-unsigned-warning")).wrap(),
        ));
    }

    let is_flatpak = matches!(
        info.kind,
        LocalFileKind::FlatpakRef | LocalFileKind::FlatpakRepo | LocalFileKind::FlatpakBundle
    );
    let native_blocked = !is_flatpak && !app.native_availability.is_available();

    let mut detail_rows: Vec<View<Message>> = vec![
        list_row(tr!("local-file-path"))
            .subtitle(info.path.display().to_string())
            .into(),
        list_row(tr!("detail-download-size"))
            .suffix(label(format_bytes(info.size_bytes)).color(Paint::Foreground(DIM)))
            .into(),
    ];
    if let Some(version) = &info.version {
        detail_rows.push(
            list_row(tr!("detail-version"))
                .suffix(label(version.clone()).color(Paint::Foreground(DIM)))
                .into(),
        );
    }
    if let Some(remote_url) = &info.remote_url {
        detail_rows.push(
            list_row(tr!("local-remote-url"))
                .subtitle(remote_url.clone())
                .into(),
        );
    }
    if is_flatpak {
        let selected = usize::from(flatpak_scope == FlatpakScope::System);
        detail_rows.push(
            combo_row(
                tr!("pref-flatpak-scope"),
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
    page_sections.push(section(tr!("details-information")).rows(detail_rows).into());

    let primary_label = if info.kind == LocalFileKind::FlatpakRepo {
        tr!("action-add-source")
    } else {
        tr!("action-install")
    };
    let install_btn = button(primary_label)
        .large()
        .suggested()
        .enabled(!native_blocked && app.jobs.is_empty())
        .on_press(Message::InstallLocalFile);
    let reason = native_blocked.then(|| {
        label(tr!("local-native-unavailable"))
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
    });
    page_sections.push(col![install_btn, ..reason].spacing(8.0).into());

    Page::scrolled(sections(page_sections))
        .key(("local", info.path.display().to_string()))
        .title(info.name.clone())
}
