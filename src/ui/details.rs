use std::sync::Arc;

use meridian_style::DIM;
use meridian_toolkit::{paint, prelude::*};

use crate::{
    app::{Agora, Message},
    format::format_bytes,
    markup::{parse_appstream_markup, render_rich_text},
    model::{AppEntry, AppId, FlatpakScope, OriginInfo, OriginKey, SourceKind},
    tr,
    ui::widgets::{app_icon_view, inline_job_bar, permission_row},
};

struct DescriptionMemoKey {
    catalog_rev: u64,
    app_id: AppId,
    entry: Arc<AppEntry>,
}

impl PartialEq for DescriptionMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.catalog_rev == other.catalog_rev && self.app_id == other.app_id
    }
}

struct PermissionsMemoKey {
    app_id: AppId,
    origin_key: OriginKey,
    permissions_rev: u64,
    origin: OriginInfo,
}

impl PartialEq for PermissionsMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.app_id == other.app_id
            && self.origin_key == other.origin_key
            && self.permissions_rev == other.permissions_rev
    }
}

struct MetadataMemoKey {
    catalog_rev: u64,
    app_id: AppId,
    origin_key: Option<OriginKey>,
    entry: Arc<AppEntry>,
}

impl PartialEq for MetadataMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.catalog_rev == other.catalog_rev
            && self.app_id == other.app_id
            && self.origin_key == other.origin_key
    }
}

struct ReleasesMemoKey {
    catalog_rev: u64,
    app_id: AppId,
    entry: Arc<AppEntry>,
}

impl PartialEq for ReleasesMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.catalog_rev == other.catalog_rev && self.app_id == other.app_id
    }
}

pub fn page(
    app: &Agora,
    app_id: &AppId,
    selected_origin: Option<&OriginKey>,
    screenshot_index: usize,
    _cx: &Context,
) -> Page<Message> {
    let Some(entry_arc) = app.app_arc_by_id(app_id) else {
        return Page::new(
            empty_state("dialog-error-symbolic", tr!("details-missing-title"))
                .description(tr!("details-missing-body")),
        )
        .key(("details-missing", app_id.as_str().to_owned()))
        .title(tr!("details-title-fallback"));
    };
    let entry = entry_arc.as_ref();

    let preferred = SourceKind::from(app.prefs.preferred_source);
    let preferred_scope = FlatpakScope::from(app.prefs.flatpak_scope);
    let active_origin = selected_origin
        .and_then(|key| entry.origin(key))
        .or_else(|| entry.default_origin(preferred, preferred_scope));

    let mut page_sections: Vec<View<Message>> = vec![header_block(app, entry, active_origin)];

    if !entry.screenshots.is_empty() {
        page_sections.push(screenshots_block(entry, screenshot_index));
    }

    if !entry.description_markup.trim().is_empty() {
        let rich = memo(
            DescriptionMemoKey {
                catalog_rev: app.catalog_rev(),
                app_id: entry.id.clone(),
                entry: Arc::clone(&entry_arc),
            },
            build_description_rich_text,
        );
        let desc_section = section(tr!("details-description")).content(
            overlay![
                rich.align(Align::Fill, Align::Start)
                    .margin(Insets::all(14.0))
            ]
            .radius(14.0)
            .background(paint::LIST)
            .border(1.0, paint::CARD_RIM),
        );
        page_sections.push(desc_section.into());
    }

    if let Some(origin) = active_origin {
        page_sections.push(memo(
            PermissionsMemoKey {
                app_id: entry.id.clone(),
                origin_key: origin.key.clone(),
                permissions_rev: app.permissions_rev(),
                origin: origin.clone(),
            },
            build_permissions_section,
        ));
    }

    page_sections.push(memo(
        MetadataMemoKey {
            catalog_rev: app.catalog_rev(),
            app_id: entry.id.clone(),
            origin_key: active_origin.map(|origin| origin.key.clone()),
            entry: Arc::clone(&entry_arc),
        },
        build_metadata_section,
    ));

    if !entry.releases.is_empty() {
        page_sections.push(memo(
            ReleasesMemoKey {
                catalog_rev: app.catalog_rev(),
                app_id: entry.id.clone(),
                entry: Arc::clone(&entry_arc),
            },
            build_releases_section,
        ));
    }

    Page::scrolled(sections(page_sections).margin(Insets {
        top: 12.0,
        ..Insets::default()
    }))
    .key(("details", entry.id.as_str().to_owned()))
    .title(entry.name.clone())
}

fn header_block(
    app: &Agora,
    entry: &AppEntry,
    active_origin: Option<&OriginInfo>,
) -> View<Message> {
    let dev_row = entry.developer.as_ref().map(|dev| {
        let verified_badge = active_origin
            .filter(|origin| origin.verified)
            .map(|_| badge(tr!("badge-verified"), BadgeKind::Accent));
        row![
            label(dev.clone())
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM))
                .align(Align::Start, Align::Center),
            ..verified_badge,
        ]
        .spacing(8.0)
        .align(Align::Start, Align::Center)
    });

    let heading_col = col![
        label(entry.name.clone())
            .font(Font::TITLE)
            .wrap_words()
            .align(Align::Start, Align::Start),
        ..dev_row,
        label(entry.summary.clone())
            .color(Paint::Foreground(DIM))
            .wrap()
            .align(Align::Start, Align::Start),
    ]
    .spacing(4.0)
    .align(Align::Fill, Align::Center)
    .expand_width();

    let top = row![app_icon_view(&entry.icon, 64.0), heading_col]
        .spacing(16.0)
        .align(Align::Fill, Align::Center);

    let eol_notice = active_origin.and_then(|origin| {
        origin.eol_message.as_ref().map(|reason| {
            callout_box(
                Some(paint::WARNING),
                label(tr!("details-eol-notice", reason = reason.as_str())).wrap(),
            )
        })
    });

    let actions = action_bar(app, entry, active_origin);

    col![top, ..eol_notice, actions].spacing(14.0).into()
}

fn action_bar(app: &Agora, entry: &AppEntry, active_origin: Option<&OriginInfo>) -> View<Message> {
    let Some(origin) = active_origin else {
        return label(tr!("details-no-source"))
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
            .into();
    };

    if let Some(job) = app.job_for_origin(&origin.key) {
        return inline_job_bar(job);
    }

    let source_picker = (entry.origins.len() > 1).then(|| {
        let labels: Vec<String> = entry
            .origins
            .iter()
            .map(|item| item.display_label.clone())
            .collect();
        let chosen = entry
            .origins
            .iter()
            .position(|item| item.key == origin.key)
            .unwrap_or(0);
        let keys: Vec<OriginKey> = entry.origins.iter().map(|item| item.key.clone()).collect();
        dropdown(labels, chosen, move |index| {
            Message::SelectOrigin(keys[index].clone())
        })
    });

    let pending_update = app.update_for_origin(&origin.key);
    let mut buttons: Vec<View<Message>> = Vec::new();
    let mut disabled_reason: Option<String> = None;

    if origin.installed {
        let can_launch = entry.launchable_desktop_id.is_some();
        if let Some(update) = pending_update {
            let can_run = app.network_online;
            if !can_run {
                disabled_reason = Some(tr!("updates-disabled-offline"));
            }
            buttons.push(
                button(tr!("action-update"))
                    .suggested()
                    .enabled(can_run)
                    .on_press(Message::UpdateItem(update.id.clone()))
                    .into(),
            );
            if can_launch {
                buttons.push(
                    button(tr!("action-open"))
                        .on_press(Message::LaunchApp(entry.id.clone()))
                        .into(),
                );
            }
        } else if can_launch {
            buttons.push(
                button(tr!("action-open"))
                    .suggested()
                    .on_press(Message::LaunchApp(entry.id.clone()))
                    .into(),
            );
        }
        buttons.push(
            button(tr!("action-uninstall"))
                .on_press(Message::RequestRemove {
                    app_id: Some(entry.id.clone()),
                    app_name: entry.name.clone(),
                    origin: origin.key.clone(),
                })
                .into(),
        );
    } else {
        let can_install = app.network_online;
        if !can_install {
            disabled_reason = Some(tr!("install-disabled-offline"));
        }
        buttons.push(
            button(tr!("action-install"))
                .suggested()
                .enabled(can_install)
                .on_press(Message::InstallOrigin {
                    app_id: Some(entry.id.clone()),
                    app_name: entry.name.clone(),
                    origin: origin.key.clone(),
                })
                .into(),
        );
    }

    let controls_row = wrap_box![..buttons, ..source_picker].spacing(8.0);
    let reason_label = disabled_reason.map(|reason| {
        label(reason)
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
    });
    col![controls_row, ..reason_label].spacing(6.0).into()
}

fn screenshots_block(entry: &AppEntry, active_index: usize) -> View<Message> {
    let count = entry.screenshots.len();
    let clamped = active_index.min(count.saturating_sub(1));
    let slides: Vec<View<Message>> = entry
        .screenshots
        .iter()
        .enumerate()
        .map(|(index, shot)| screenshot_slide(entry, shot, index))
        .collect();

    let stage: View<Message> = if slides.len() == 1 {
        slides.into_iter().next().unwrap_or_else(empty)
    } else {
        carousel(Axis::Across, slides)
            .page(clamped)
            .on_page_changed(Message::SelectScreenshot)
            .min_size(0.0, 320.0)
            .max_height(340.0)
            .expand_width()
            .into()
    };

    let active_caption = entry
        .screenshots
        .get(clamped)
        .and_then(|shot| shot.caption.as_ref())
        .map(|cap| {
            label(cap.clone())
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM))
                .wrap()
                .align(Align::Center, Align::Start)
        });

    if count <= 1 {
        return col![stage, ..active_caption]
            .spacing(8.0)
            .align(Align::Fill, Align::Start)
            .into();
    }

    let prev = icon_button("go-previous-symbolic", tr!("action-previous-screenshot"))
        .small()
        .flat()
        .enabled(clamped > 0)
        .on_press(Message::SelectScreenshot(clamped.saturating_sub(1)));
    let next = icon_button("go-next-symbolic", tr!("action-next-screenshot"))
        .small()
        .flat()
        .enabled(clamped + 1 < count)
        .on_press(Message::SelectScreenshot((clamped + 1).min(count - 1)));
    let counter = label(format!("{} / {count}", clamped + 1))
        .font(Font::SMALL.tabular())
        .color(Paint::Foreground(DIM));

    col![
        stage,
        ..active_caption,
        row![prev, counter, next]
            .spacing(12.0)
            .align(Align::Center, Align::Center),
    ]
    .spacing(8.0)
    .align(Align::Fill, Align::Start)
    .into()
}

fn screenshot_slide(
    entry: &AppEntry,
    shot: &crate::model::Screenshot,
    index: usize,
) -> View<Message> {
    let loaded = shot.display_path().is_some();
    let visual: View<Message> = if let Some(path) = shot.display_path() {
        fitted_picture(path.clone())
            .aspect_fit(700.0, 340.0)
            .radius(12.0)
            .align(Align::Center, Align::Center)
    } else if shot.load_failed {
        col![
            icon("image-missing-symbolic", 32.0).opacity(DIM),
            label(tr!("details-screenshot-unavailable"))
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM)),
        ]
        .spacing(8.0)
        .align(Align::Center, Align::Center)
        .into()
    } else {
        spinner()
            .min_size(24.0, 24.0)
            .align(Align::Center, Align::Center)
    };

    let mut frame = overlay![visual]
        .min_size(0.0, 320.0)
        .max_height(340.0)
        .expand_width()
        .radius(12.0);
    if !loaded {
        frame = frame.background(paint::LIST).border(1.0, paint::CARD_RIM);
    }
    if loaded {
        frame = frame
            .role(Role::Button)
            .accessible_name(
                shot.caption
                    .clone()
                    .unwrap_or_else(|| tr!("details-open-screenshot")),
            )
            .on_press(Message::OpenLightbox(entry.id.clone(), index));
    }
    frame.key(("shot", index)).into()
}

fn build_permissions_section(data: &PermissionsMemoKey) -> View<Message> {
    permissions_section(&data.origin)
}

fn build_metadata_section(data: &MetadataMemoKey) -> View<Message> {
    let active_origin = data
        .origin_key
        .as_ref()
        .and_then(|key| data.entry.origin(key));
    metadata_section(&data.entry, active_origin)
}

fn build_releases_section(data: &ReleasesMemoKey) -> View<Message> {
    releases_section(&data.entry)
}

fn permissions_section(origin: &OriginInfo) -> View<Message> {
    let rows: Vec<View<Message>> = match (origin.key.source_kind(), origin.permissions.as_deref()) {
        (SourceKind::Native, _) => vec![
            list_row(tr!("permissions-unsandboxed-title"))
                .subtitle(tr!("permissions-unsandboxed-body"))
                .prefix(icon("dialog-warning-symbolic", 18.0).color(paint::WARNING_TEXT))
                .into(),
        ],
        (SourceKind::Flatpak, None) => vec![
            list_row(tr!("permissions-unknown-title"))
                .subtitle(tr!("permissions-unknown-body"))
                .prefix(icon("dialog-information-symbolic", 18.0).color(Paint::Foreground(DIM)))
                .into(),
        ],
        (SourceKind::Flatpak, Some([])) => vec![
            list_row(tr!("permissions-sandboxed-title"))
                .subtitle(tr!("permissions-sandboxed-body"))
                .prefix(icon("security-high-symbolic", 18.0).color(paint::SUCCESS_TEXT))
                .into(),
        ],
        (SourceKind::Flatpak, Some(items)) => items.iter().map(permission_row).collect(),
    };
    section(tr!("details-permissions")).rows(rows).into()
}

fn metadata_section(entry: &AppEntry, active_origin: Option<&OriginInfo>) -> View<Message> {
    let mut rows: Vec<View<Message>> = Vec::new();
    if let Some(origin) = active_origin {
        if let Some(version) = origin.display_version() {
            rows.push(detail_value_row(tr!("detail-version"), version.to_owned()));
        }
        if let Some(size) = origin.download_size {
            rows.push(detail_value_row(
                tr!("detail-download-size"),
                format_bytes(size),
            ));
        }
        if let Some(size) = origin.installed_size {
            rows.push(detail_value_row(
                tr!("detail-installed-size"),
                format_bytes(size),
            ));
        }
        rows.push(detail_value_row(
            tr!("detail-source"),
            origin.display_label.clone(),
        ));
    }
    if let Some(license) = &entry.license {
        rows.push(detail_value_row(tr!("detail-license"), license.clone()));
    }
    if let Some(rating) = &entry.age_rating {
        rows.push(detail_value_row(tr!("detail-age-rating"), rating.clone()));
    }
    append_link_rows(&entry.links, &mut rows);
    section(tr!("details-information")).rows(rows).into()
}

fn detail_value_row(title: String, value: String) -> View<Message> {
    if value.chars().count() > 36 {
        return list_row(title).subtitle(value).into();
    }
    list_row(title)
        .suffix(
            label(value)
                .color(Paint::Foreground(DIM))
                .selectable()
                .ellipsize()
                .max_width(300.0)
                .align(Align::End, Align::Center),
        )
        .into()
}

fn append_link_rows(links: &crate::model::AppLinks, rows: &mut Vec<View<Message>>) {
    let candidates = [
        (&links.homepage, tr!("link-website")),
        (&links.bugtracker, tr!("link-bugtracker")),
        (&links.donation, tr!("link-donate")),
        (&links.vcs_browser, tr!("link-source-code")),
    ];
    for (url, title) in candidates {
        if let Some(url) = url {
            rows.push(
                list_row(title)
                    .subtitle(url.clone())
                    .suffix(icon("external-link-symbolic", 16.0).opacity(DIM))
                    .on_press(Message::OpenExternalUrl(url.clone()))
                    .into(),
            );
        }
    }
}

fn releases_section(entry: &AppEntry) -> View<Message> {
    let rows: Vec<View<Message>> = entry
        .releases
        .iter()
        .take(5)
        .map(|release| {
            let title = match &release.date {
                Some(date) => format!("{} · {date}", release.version),
                None => release.version.clone(),
            };
            let note = release.description_markup.as_deref().map(render_markup);
            let content = col![label(title).font(Font::HEADING), ..note,]
                .spacing(4.0)
                .margin(Insets::xy(14.0, 10.0));
            content.into()
        })
        .collect();
    let latest = entry
        .releases
        .first()
        .map(|rel| rel.version.clone())
        .unwrap_or_default();
    let expander = expander_row(tr!("details-whats-new"), rows).subtitle(latest);
    card_list([expander]).into()
}

pub fn lightbox_view(app: &Agora, app_id: &AppId, index: usize) -> Option<View<Message>> {
    let entry = app.app_by_id(app_id)?;
    let shot = entry.screenshots.get(index)?;
    let count = entry.screenshots.len();

    let stage: View<Message> = match shot.full_path() {
        Some(path) => fitted_picture(path.clone())
            .expand()
            .radius(10.0)
            .margin(Insets::all(24.0)),
        None if shot.load_failed => col![
            icon("image-missing-symbolic", 36.0).opacity(DIM),
            label(tr!("details-screenshot-unavailable")).color(Paint::Foreground(DIM)),
        ]
        .spacing(10.0)
        .align(Align::Center, Align::Center)
        .into(),
        None => loading_placeholder(shot.caption.clone()),
    };

    let close_btn = icon_button("window-close-symbolic", tr!("action-close"))
        .on_toolbar()
        .on_press(Message::CloseModal);
    let top_bar = row![empty().expand_width(), capsule([close_btn]),].margin(Insets::all(12.0));

    let mut box_view = lightbox(stage, Message::CloseModal).top(top_bar);
    if count > 1 || shot.caption.is_some() {
        let caption_text = shot
            .caption
            .clone()
            .unwrap_or_else(|| format!("{} / {count}", index + 1));
        let pill_items: Vec<View<Message>> = if count > 1 {
            let prev = icon_button("go-previous-symbolic", tr!("action-previous-screenshot"))
                .on_toolbar()
                .enabled(index > 0)
                .on_press(Message::StepLightbox(-1));
            let next = icon_button("go-next-symbolic", tr!("action-next-screenshot"))
                .on_toolbar()
                .enabled(index + 1 < count)
                .on_press(Message::StepLightbox(1));
            views![prev, label(caption_text).margin(Insets::x(8.0)), next]
        } else {
            views![label(caption_text).margin(Insets::xy(10.0, 4.0))]
        };
        let bottom_bar = row![
            empty().expand_width(),
            capsule(pill_items),
            empty().expand_width(),
        ]
        .margin(Insets::all(16.0));
        box_view = box_view.bottom(bottom_bar);
    }

    Some(box_view.into())
}

fn render_markup(markup: &str) -> View<Message> {
    let blocks = parse_appstream_markup(markup);
    render_rich_text(&blocks, Message::OpenExternalUrl)
}

fn build_description_rich_text(data: &DescriptionMemoKey) -> View<Message> {
    render_markup(&data.entry.description_markup)
}

fn loading_placeholder(caption: Option<String>) -> View<Message> {
    col![
        spinner().min_size(32.0, 32.0),
        ..caption.map(|text| label(text).color(Paint::Foreground(DIM))),
    ]
    .spacing(10.0)
    .align(Align::Center, Align::Center)
    .into()
}
