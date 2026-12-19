use std::sync::Arc;

use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    model::{AppEntry, Category, FlatpakScope, SourceFilter, SourceKind},
    tr,
    ui::widgets::{app_card, category_title},
};

const CATEGORY_MAX_WIDTH: f32 = 1040.0;

struct CategoryMemoKey {
    catalog_rev: u64,
    category: Category,
    filter: SourceFilter,
    preferred: SourceKind,
    preferred_scope: FlatpakScope,
    show_source_badge: bool,
    narrow: bool,
    entries: Arc<[Arc<AppEntry>]>,
}

impl PartialEq for CategoryMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.catalog_rev == other.catalog_rev
            && self.category == other.category
            && self.filter == other.filter
            && self.preferred == other.preferred
            && self.preferred_scope == other.preferred_scope
            && self.show_source_badge == other.show_source_badge
            && self.narrow == other.narrow
    }
}

pub fn page(app: &Agora, category: Category, filter: SourceFilter, cx: &Context) -> Page<Message> {
    let key = CategoryMemoKey {
        catalog_rev: app.catalog_rev(),
        category,
        filter,
        preferred: SourceKind::from(app.prefs.preferred_source),
        preferred_scope: FlatpakScope::from(app.prefs.flatpak_scope),
        show_source_badge: app.has_multiple_sources(),
        narrow: cx.narrow(),
        entries: app.apps_in_category(category, filter),
    };
    let content = memo(key, build_category_content);

    let mut page = Page::scrolled(content)
        .key(("category", category))
        .title(category_title(category));

    if app.has_multiple_sources() {
        let choices = [
            tr!("filter-all-sources"),
            tr!("source-flatpak"),
            tr!("source-native"),
        ];
        let selected = match filter {
            SourceFilter::Flatpak => 1,
            SourceFilter::Native => 2,
            _ => 0,
        };
        let filter_dropdown = dropdown(choices, selected, |idx| match idx {
            1 => Message::SetCategoryFilter(SourceFilter::Flatpak),
            2 => Message::SetCategoryFilter(SourceFilter::Native),
            _ => Message::SetCategoryFilter(SourceFilter::All),
        });
        page = page.action(filter_dropdown);
    }

    page
}

fn build_category_content(data: &CategoryMemoKey) -> View<Message> {
    let side_margin = if data.narrow { 16.0 } else { 24.0 };
    if data.entries.is_empty() {
        return empty_state(data.category.icon_name(), tr!("empty-category-title"))
            .description(tr!("empty-category-body"))
            .into();
    }
    let entries = Arc::clone(&data.entries);
    let count = entries.len();
    let preferred = data.preferred;
    let preferred_scope = data.preferred_scope;
    let show_source_badge = data.show_source_badge;
    let grid_view = lazy_grid(3, count, (280.0, 96.0), move |index| {
        app_card(
            &entries[index],
            preferred,
            preferred_scope,
            show_source_badge,
        )
    })
    .fit_columns(1, 3)
    .spacing(12.0)
    .expand_width();
    grid_view
        .align(Align::Fill, Align::Start)
        .clamp(CATEGORY_MAX_WIDTH, CATEGORY_MAX_WIDTH)
        .margin(Insets::xy(side_margin, 16.0))
        .into()
}
