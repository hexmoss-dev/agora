use meridian_style::DIM;
use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    backend::local::validate_remote_name,
    model::{BackendAvailability, FlatpakScope, RepoKind, RepoSource},
    tr,
};

pub fn dialog_view(app: &Agora) -> View<Message> {
    let flatpak_repos: Vec<&RepoSource> = app
        .repos
        .iter()
        .filter(|repo| matches!(repo.kind, RepoKind::Flatpak(_)))
        .collect();
    let native_repos: Vec<&RepoSource> = app
        .repos
        .iter()
        .filter(|repo| repo.kind == RepoKind::Native)
        .collect();

    let mut blocks: Vec<View<Message>> = Vec::new();

    let flatpak_rows: Vec<View<Message>> = match &app.flatpak_availability {
        BackendAvailability::Unavailable(reason) => vec![
            list_row(tr!("sources-flatpak-unavailable-title"))
                .subtitle(reason.clone())
                .into(),
        ],
        BackendAvailability::Available if flatpak_repos.is_empty() => vec![
            list_row(tr!("sources-no-flatpak-remotes"))
                .subtitle(tr!("sources-no-flatpak-remotes-body"))
                .into(),
        ],
        BackendAvailability::Available => flatpak_repos.into_iter().map(flatpak_repo_row).collect(),
    };
    let mut flatpak_section = section(tr!("sources-flatpak-section")).rows(flatpak_rows);
    if app.flatpak_availability.is_available() {
        flatpak_section = flatpak_section.suffix(
            button(tr!("action-add-remote"))
                .small()
                .on_press(Message::OpenAddRemote),
        );
    }
    blocks.push(flatpak_section.into());

    let native_rows: Vec<View<Message>> = match &app.native_availability {
        BackendAvailability::Unavailable(reason) => vec![
            list_row(tr!("sources-native-unavailable-title"))
                .subtitle(reason.clone())
                .into(),
        ],
        BackendAvailability::Available if native_repos.is_empty() => {
            vec![list_row(tr!("sources-no-native-repos")).into()]
        }
        BackendAvailability::Available => native_repos.into_iter().map(native_repo_row).collect(),
    };
    blocks.push(
        section(tr!("sources-native-section"))
            .rows(native_rows)
            .into(),
    );

    let content = column(blocks).spacing(20.0).margin(Insets {
        top: 6.0,
        right: 18.0,
        bottom: 18.0,
        left: 18.0,
    });

    dialog(tr!("dialog-software-sources"), Message::CloseModal, content)
        .width(540.0)
        .max_height(520.0)
        .dismiss_on_scrim()
        .into()
}

pub fn add_remote_dialog(
    name: &str,
    url: &str,
    scope: FlatpakScope,
    error: Option<&str>,
) -> View<Message> {
    let selected_scope = usize::from(scope == FlatpakScope::System);
    let name_trimmed = name.trim();
    let name_invalid_inline =
        !name_trimmed.is_empty() && validate_remote_name(name_trimmed).is_err();
    let name_valid = !name_trimmed.is_empty() && !name_invalid_inline;
    let can_submit = name_valid && url.trim().starts_with("https://");

    let mut name_row = entry_row(
        tr!("remote-name-label"),
        entry(name)
            .placeholder("flathub")
            .on_input(Message::AddRemoteName),
    );
    if name_invalid_inline {
        name_row = name_row.error(tr!("remote-name-invalid"));
    }

    let mut url_row = entry_row(
        tr!("remote-url-label"),
        entry(url)
            .placeholder("https://dl.flathub.org/repo/flathub.flatpakrepo")
            .on_input(Message::AddRemoteUrl),
    );
    if let Some(err) = error {
        if !name_invalid_inline && err.contains(&tr!("remote-name-invalid")) {
            name_row = name_row.error(err);
        } else {
            url_row = url_row.error(err);
        }
    }

    let form = card_list(views![
        name_row,
        url_row,
        combo_row(
            tr!("flatpak-install-scope"),
            [tr!("scope-user"), tr!("scope-system")],
            selected_scope,
            |idx| Message::AddRemoteScope(if idx == 1 {
                FlatpakScope::System
            } else {
                FlatpakScope::User
            }),
        ),
    ]);

    let hint = (!can_submit).then(|| {
        label(tr!("remote-url-hint"))
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
    });

    let content = col![form, ..hint].spacing(8.0).margin(Insets {
        top: 6.0,
        right: 20.0,
        bottom: 16.0,
        left: 20.0,
    });

    form_dialog(tr!("dialog-add-remote"), content)
        .width(520.0)
        .cancel(tr!("action-cancel"), Message::OpenSources)
        .confirm(
            tr!("action-add"),
            can_submit.then_some(Message::SubmitAddRemote),
        )
        .into()
}

fn flatpak_repo_row(repo: &RepoSource) -> View<Message> {
    let RepoKind::Flatpak(scope) = repo.kind else {
        return empty();
    };
    let scope_badge = match scope {
        FlatpakScope::User => tr!("scope-user"),
        FlatpakScope::System => tr!("scope-system"),
    };
    let subtitle = repo
        .url
        .as_deref()
        .or(repo.description.as_deref())
        .unwrap_or_default();

    let id_for_toggle = repo.id.clone();
    let remove_btn = icon_button("user-trash-symbolic", tr!("action-remove-remote"))
        .flat()
        .small()
        .on_press(Message::RequestRemoveRemote {
            name: repo.id.clone(),
            scope,
        });

    list_row(repo.title.clone())
        .subtitle(subtitle)
        .suffix(badge(scope_badge, BadgeKind::Neutral))
        .suffix(switch(repo.enabled).on_press(Message::ToggleRepo {
            id: id_for_toggle,
            kind: repo.kind,
            enabled: !repo.enabled,
        }))
        .suffix(remove_btn)
        .into()
}

fn native_repo_row(repo: &RepoSource) -> View<Message> {
    let subtitle = repo.description.as_deref().unwrap_or(repo.id.as_str());
    switch_row(
        repo.title.clone(),
        repo.enabled,
        Message::ToggleRepo {
            id: repo.id.clone(),
            kind: RepoKind::Native,
            enabled: !repo.enabled,
        },
    )
    .subtitle(subtitle)
    .into()
}
