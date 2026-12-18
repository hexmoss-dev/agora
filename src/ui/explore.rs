use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    model::SourceKind,
    tr,
    ui::widgets::{app_card, category_tile},
};

const EXPLORE_MAX_WIDTH: f32 = 1040.0;

pub fn view(app: &Agora, cx: &Context) -> View<Message> {
    if app.apps.is_empty() {
        return empty_state("package-x-generic-symbolic", tr!("empty-catalog-title"))
            .description(tr!("empty-catalog-body"))
            .action(tr!("menu-software-sources"), Message::OpenSources)
            .into();
    }

    let preferred = SourceKind::from(app.prefs.preferred_source);
    let show_source_badge = app.has_multiple_sources();
    let narrow = cx.narrow();
    let side_margin = if narrow { 16.0 } else { 24.0 };
    let (card_min, card_max) = if narrow {
        (260.0, 600.0)
    } else {
        (280.0, 340.0)
    };
    let (cat_min, cat_max) = if narrow {
        (160.0, 360.0)
    } else {
        (172.0, 220.0)
    };
    let mut blocks: Vec<View<Message>> = Vec::new();

    let featured: Vec<View<Message>> = app
        .apps
        .iter()
        .filter(|entry| entry.featured)
        .take(6)
        .map(|entry| app_card(entry, preferred, show_source_badge))
        .collect();
    if !featured.is_empty() {
        blocks.push(
            col![
                section_heading(tr!("explore-featured")),
                wrap_box(featured)
                    .item_width(card_min, card_max)
                    .spacing(12.0),
            ]
            .spacing(10.0)
            .into(),
        );
    }

    let categories: Vec<View<Message>> = app
        .categories_with_apps()
        .iter()
        .map(|&(category, count)| category_tile(category, count))
        .collect();
    if !categories.is_empty() {
        blocks.push(
            col![
                section_heading(tr!("explore-categories")),
                wrap_box(categories)
                    .item_width(cat_min, cat_max)
                    .spacing(10.0),
            ]
            .spacing(10.0)
            .into(),
        );
    }

    let mut candidates: Vec<&crate::model::AppEntry> =
        app.apps.iter().filter(|entry| !entry.featured).collect();
    candidates.sort_by_key(|entry| {
        (
            u8::from(matches!(entry.icon, crate::model::IconSource::Fallback)),
            u8::from(entry.summary.is_empty()),
            u8::from(entry.screenshots.is_empty()),
        )
    });
    let more_apps: Vec<View<Message>> = candidates
        .into_iter()
        .take(12)
        .map(|entry| app_card(entry, preferred, show_source_badge))
        .collect();
    if !more_apps.is_empty() {
        blocks.push(
            col![
                section_heading(tr!("explore-more")),
                wrap_box(more_apps)
                    .item_width(card_min, card_max)
                    .spacing(12.0),
            ]
            .spacing(10.0)
            .into(),
        );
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

fn section_heading(title: String) -> View<Message> {
    label(title)
        .font(Font::HEADING)
        .align(Align::Start, Align::Center)
        .into()
}
