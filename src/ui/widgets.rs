use std::hash::Hash;

use meridian_style::DIM;
use meridian_toolkit::{paint, prelude::*};

use crate::{
    app::Message,
    model::{
        ActiveJob, AppEntry, Category, FlatpakScope, IconSource, JobPhase, PermissionItem,
        PermissionLevel, SourceFilter, SourceKind,
    },
    tr,
};

const CARD_RADIUS: f32 = 14.0;

pub fn category_title(category: Category) -> String {
    match category {
        Category::AudioVideo => tr!("cat-audio-video"),
        Category::Create => tr!("cat-create"),
        Category::Develop => tr!("cat-develop"),
        Category::Games => tr!("cat-games"),
        Category::Graphics => tr!("cat-graphics"),
        Category::Network => tr!("cat-network"),
        Category::Office => tr!("cat-office"),
        Category::Science => tr!("cat-science"),
        Category::System => tr!("cat-system"),
        Category::Utilities => tr!("cat-utilities"),
    }
}

pub fn source_kind_label(kind: SourceKind) -> String {
    match kind {
        SourceKind::Flatpak => tr!("source-flatpak"),
        SourceKind::Native => tr!("source-native"),
    }
}

pub fn app_icon_view(source: &IconSource, size: f32) -> View<Message> {
    match source {
        IconSource::LocalFile(path) => {
            let picture = if size <= 48.0 {
                // Thumbnails use the bounded async LRU pool without registering per-file watches.
                thumbnail(path.clone(), (size * 2.0).round() as u32)
            } else {
                fitted_picture(path.clone())
            };
            picture
                .min_size(size, size)
                .max_width(size)
                .max_height(size)
                .radius(meridian_style::control_radius(size))
        }
        IconSource::Themed(name) => icon(name.clone(), size)
            .align(Align::Center, Align::Center)
            .into(),
        IconSource::RemoteUrl(_) | IconSource::Fallback => {
            icon("package-x-generic-symbolic", size * 0.7)
                .opacity(DIM)
                .align(Align::Center, Align::Center)
                .min_size(size, size)
                .into()
        }
    }
}

pub fn app_card(
    entry: &AppEntry,
    preferred: SourceKind,
    preferred_scope: FlatpakScope,
    show_source_badge: bool,
) -> View<Message> {
    let status_badge = if entry.is_installed() {
        Some(badge(tr!("badge-installed"), BadgeKind::Success))
    } else if show_source_badge {
        entry
            .default_origin(preferred, preferred_scope)
            .map(|origin| {
                badge(
                    source_kind_label(origin.key.source_kind()),
                    BadgeKind::Neutral,
                )
            })
    } else {
        None
    };

    let header = row![
        label(entry.name.clone())
            .font(Font::HEADING)
            .ellipsize()
            .align(Align::Start, Align::Center)
            .expand_width(),
        ..status_badge,
    ]
    .spacing(8.0)
    .align(Align::Fill, Align::Center);

    let text_col = col![
        header,
        label(entry.summary.clone())
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
            .wrap()
            .max_lines(2)
            .align(Align::Start, Align::Start),
    ]
    .spacing(4.0)
    .align(Align::Fill, Align::Center)
    .expand_width();

    let content = row![app_icon_view(&entry.icon, 48.0), text_col]
        .spacing(12.0)
        .align(Align::Fill, Align::Center)
        .margin(Insets::all(14.0));

    interactive_card(
        content.into(),
        90.0,
        entry.name.clone(),
        Some(entry.summary.clone()),
        Message::OpenApp(entry.id.clone()),
        ("card", entry.id.as_str().to_owned()),
    )
}

pub fn category_tile(category: Category, count: usize) -> View<Message> {
    let title = category_title(category);
    let content = row![
        icon(category.icon_name(), 20.0)
            .color(paint::ACCENT_TEXT)
            .align(Align::Center, Align::Center),
        col![
            label(title.clone())
                .font(Font::HEADING)
                .ellipsize()
                .align(Align::Start, Align::Center),
            label(tr!("category-app-count", count = count as u64))
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM))
                .align(Align::Start, Align::Center),
        ]
        .spacing(2.0)
        .expand_width(),
    ]
    .spacing(10.0)
    .align(Align::Fill, Align::Center)
    .margin(Insets::xy(12.0, 11.0));

    interactive_card(
        content.into(),
        56.0,
        title,
        None,
        Message::OpenCategory(category),
        ("category", category),
    )
}

fn interactive_card(
    content: View<Message>,
    min_height: f32,
    name: String,
    description: Option<String>,
    on_press: Message,
    key: impl Hash + 'static,
) -> View<Message> {
    let mut wash = overlay![content]
        .min_size(0.0, min_height)
        .expand()
        .radius(CARD_RADIUS)
        .hover_background(paint::ROW_HOVER)
        .pressed_background(paint::LIST_ROW_PRESSED)
        .color_transition(Spring::QUICK)
        .role(Role::Button)
        .accessible_name(name)
        .on_press(on_press);
    if let Some(desc) = description {
        wash = wash.accessible_description(desc);
    }

    // Keep the resting card surface separate from the translucent hover wash so
    // color_transition only fades the overlay alpha instead of cross-fading opaque RGBA.
    overlay![wash]
        .min_size(0.0, min_height)
        .radius(CARD_RADIUS)
        .background(paint::LIST)
        .border(1.0, paint::CARD_RIM)
        .key(key)
        .into()
}

pub fn permission_row(item: &PermissionItem) -> View<Message> {
    let tint = match item.level {
        PermissionLevel::Safe => paint::SUCCESS_TEXT,
        PermissionLevel::Moderate => paint::ACCENT_TEXT,
        PermissionLevel::Warning => paint::WARNING_TEXT,
    };
    list_row(item.title.clone())
        .subtitle(item.subtitle.clone())
        .prefix(icon(item.icon.clone(), 18.0).color(tint))
        .into()
}

pub fn job_progress_text(job: &ActiveJob) -> String {
    match (job.phase, job.progress) {
        (JobPhase::Queued, _) => tr!("job-queued"),
        (JobPhase::Authorizing, _) => tr!("job-authorizing"),
        (JobPhase::Canceling, _) => tr!("job-canceling"),
        (_, Some(pct)) => format!("{}%", (pct * 100.0).round() as u32),
        (_, None) => tr!("job-working"),
    }
}

pub fn job_progress_row(job: &ActiveJob) -> View<Message> {
    let fraction = job.progress.unwrap_or(0.0);
    let pct_text = job_progress_text(job);
    let cancel_widget = job_cancel_suffix(job);

    progress_row(job.title.clone(), fraction)
        .subtitle(job.status_text.clone())
        .value_text(pct_text)
        .suffix(cancel_widget)
        .key(("job", job.id))
        .into()
}

pub fn inline_job_bar(job: &ActiveJob) -> View<Message> {
    let fraction = job.progress.unwrap_or(0.0);
    let pct_label = (job.phase != JobPhase::Canceling).then(|| {
        label(job_progress_text(job))
            .font(Font::SMALL.tabular())
            .color(Paint::Foreground(DIM))
    });

    let status_line = row![
        label(job.status_text.clone())
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
            .ellipsize()
            .align(Align::Start, Align::Center)
            .expand_width(),
        ..pct_label,
    ]
    .spacing(8.0);

    let bar_and_cancel: View<Message> = if job.phase == JobPhase::Canceling {
        row![
            progress(paint::ACCENT, fraction)
                .align(Align::Fill, Align::Center)
                .expand_width(),
            spinner().min_size(14.0, 14.0),
            label(tr!("job-canceling"))
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM)),
        ]
        .spacing(8.0)
        .align(Align::Fill, Align::Center)
        .into()
    } else if job.allow_cancel {
        row![
            progress(paint::ACCENT, fraction)
                .align(Align::Fill, Align::Center)
                .expand_width(),
            button(tr!("action-cancel"))
                .small()
                .on_press(Message::CancelJob(job.id))
                .key(("cancel", job.id)),
        ]
        .spacing(12.0)
        .align(Align::Fill, Align::Center)
        .into()
    } else {
        col![
            progress(paint::ACCENT, fraction).expand_width(),
            label(tr!("job-cannot-cancel"))
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM)),
        ]
        .spacing(6.0)
        .into()
    };

    col![status_line, bar_and_cancel].spacing(6.0).into()
}

fn job_cancel_suffix(job: &ActiveJob) -> View<Message> {
    if job.phase == JobPhase::Canceling {
        row![
            spinner().min_size(14.0, 14.0),
            label(tr!("job-canceling"))
                .font(Font::SMALL)
                .color(Paint::Foreground(DIM)),
        ]
        .spacing(6.0)
        .align(Align::End, Align::Center)
        .into()
    } else if job.allow_cancel {
        button(tr!("action-cancel"))
            .small()
            .on_press(Message::CancelJob(job.id))
            .key(("cancel", job.id))
            .into()
    } else {
        label(tr!("job-cannot-cancel"))
            .font(Font::SMALL)
            .color(Paint::Foreground(DIM))
            .align(Align::End, Align::Center)
            .into()
    }
}

pub fn boxed_lazy_list(
    count: usize,
    estimated_height: f32,
    build: impl Fn(usize) -> View<Message> + 'static,
) -> View<Message> {
    let list = lazy_list(count, estimated_height, move |index| {
        let row_view = build(index);
        if index + 1 < count {
            col![
                row_view,
                empty().min_size(0.0, 1.0).background(paint::LIST_SEPARATOR),
            ]
            .into()
        } else {
            row_view
        }
    });
    overlay![list]
        .radius(CARD_RADIUS)
        .background(paint::LIST)
        .border(1.0, paint::CARD_RIM)
        .clip()
        .into()
}

pub fn source_filter_bar(
    active: SourceFilter,
    flatpak_available: bool,
    native_available: bool,
    include_installed: bool,
    on_pick: impl Fn(SourceFilter) -> Message + 'static,
) -> View<Message> {
    let mut filters = vec![(SourceFilter::All, tr!("filter-all"))];
    if flatpak_available && native_available {
        filters.push((SourceFilter::Flatpak, tr!("source-flatpak")));
        filters.push((SourceFilter::Native, tr!("source-native")));
    }
    if include_installed {
        filters.push((SourceFilter::Installed, tr!("filter-installed")));
    }
    let chosen = filters
        .iter()
        .position(|(filter, _)| *filter == active)
        .unwrap_or(0);
    let toggles: Vec<Toggle<Message>> = filters
        .into_iter()
        .map(|(filter, title)| Toggle::text(title, on_pick(filter)))
        .collect();
    toggle_group(toggles, Some(chosen)).align(Align::Start, Align::Center)
}

pub fn loading_view(message: String) -> View<Message> {
    col![
        spinner().min_size(32.0, 32.0),
        label(message)
            .color(Paint::Foreground(DIM))
            .align(Align::Center, Align::Start),
    ]
    .spacing(12.0)
    .align(Align::Center, Align::Center)
    .expand()
    .into()
}
