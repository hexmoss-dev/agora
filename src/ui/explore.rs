use std::sync::Arc;

use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    model::{AppEntry, Category, FlatpakScope, SourceKind},
    tr,
    ui::widgets::{app_card, category_tile},
};

const EXPLORE_MAX_WIDTH: f32 = 1040.0;

struct ExploreMemoKey {
    catalog_rev: u64,
    empty: bool,
    preferred: SourceKind,
    preferred_scope: FlatpakScope,
    show_source_badge: bool,
    narrow: bool,
    featured: Arc<[Arc<AppEntry>]>,
    categories: Arc<[(Category, usize)]>,
    more: Arc<[Arc<AppEntry>]>,
}

impl PartialEq for ExploreMemoKey {
    fn eq(&self, other: &Self) -> bool {
        self.catalog_rev == other.catalog_rev
            && self.empty == other.empty
            && self.preferred == other.preferred
            && self.preferred_scope == other.preferred_scope
            && self.show_source_badge == other.show_source_badge
            && self.narrow == other.narrow
    }
}

pub fn view(app: &Agora, cx: &Context) -> View<Message> {
    let key = ExploreMemoKey {
        catalog_rev: app.catalog_rev(),
        empty: app.apps.is_empty(),
        preferred: SourceKind::from(app.prefs.preferred_source),
        preferred_scope: FlatpakScope::from(app.prefs.flatpak_scope),
        show_source_badge: app.has_multiple_sources(),
        narrow: cx.narrow(),
        featured: app.featured_apps(),
        categories: app.categories_with_apps(),
        more: app.more_apps(),
    };
    memo(key, build_explore_view)
}

fn build_explore_view(data: &ExploreMemoKey) -> View<Message> {
    if data.empty {
        return empty_state("package-x-generic-symbolic", tr!("empty-catalog-title"))
            .description(tr!("empty-catalog-body"))
            .action(tr!("menu-software-sources"), Message::OpenSources)
            .into();
    }

    let side_margin = if data.narrow { 16.0 } else { 24.0 };
    let card_min = if data.narrow { 260.0 } else { 280.0 };
    let cat_min = if data.narrow { 160.0 } else { 172.0 };
    let mut blocks: Vec<View<Message>> = Vec::with_capacity(3);

    if let Some(featured) =
        app_card_section(tr!("explore-featured"), &data.featured, data, card_min)
    {
        blocks.push(featured);
    }
    if let Some(categories) = category_section(&data.categories, cat_min) {
        blocks.push(categories);
    }
    if let Some(more) = app_card_section(tr!("explore-more"), &data.more, data, card_min) {
        blocks.push(more);
    }

    column(blocks)
        .spacing(28.0)
        .align(Align::Fill, Align::Start)
        .clamp(EXPLORE_MAX_WIDTH, EXPLORE_MAX_WIDTH)
        .margin(Insets {
            top: 12.0,
            right: side_margin,
            bottom: 28.0,
            left: side_margin,
        })
        .into()
}

fn app_card_section(
    heading: String,
    entries: &[Arc<AppEntry>],
    data: &ExploreMemoKey,
    card_min: f32,
) -> Option<View<Message>> {
    if entries.is_empty() {
        return None;
    }
    let cards: Vec<View<Message>> = entries
        .iter()
        .map(|entry| {
            app_card(
                entry,
                data.preferred,
                data.preferred_scope,
                data.show_source_badge,
            )
        })
        .collect();
    Some(
        col![
            section_heading(heading),
            wrap_box(cards)
                .item_width(card_min, EXPLORE_MAX_WIDTH)
                .spacing(12.0),
        ]
        .spacing(10.0)
        .into(),
    )
}

fn category_section(categories: &[(Category, usize)], cat_min: f32) -> Option<View<Message>> {
    if categories.is_empty() {
        return None;
    }
    let tiles: Vec<View<Message>> = categories
        .iter()
        .map(|&(category, count)| category_tile(category, count))
        .collect();
    Some(
        col![
            section_heading(tr!("explore-categories")),
            wrap_box(tiles)
                .item_width(cat_min, EXPLORE_MAX_WIDTH)
                .spacing(10.0),
        ]
        .spacing(10.0)
        .into(),
    )
}

fn section_heading(title: String) -> View<Message> {
    label(title)
        .font(Font::HEADING)
        .align(Align::Start, Align::Center)
        .into()
}
