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
    let side_margin = if cx.narrow() { 16.0 } else { 24.0 };
    let mut blocks: Vec<View<Message>> = Vec::new();

    let featured: Vec<View<Message>> = app
        .apps
        .iter()
        .filter(|entry| entry.featured)
        .take(6)
        .map(|entry| app_card(entry, preferred))
        .collect();
    if !featured.is_empty() {
        blocks.push(
            col![
                section_heading(tr!("explore-featured")),
                wrap_box(featured).item_width(280.0, 360.0).spacing(12.0),
            ]
            .spacing(10.0)
            .into(),
        );
    }

    let categories: Vec<View<Message>> = app
        .categories_with_apps()
        .into_iter()
        .map(|(category, count)| category_tile(category, count))
        .collect();
    if !categories.is_empty() {
        blocks.push(
            col![
                section_heading(tr!("explore-categories")),
                wrap_box(categories).item_width(175.0, 240.0).spacing(10.0),
            ]
            .spacing(10.0)
            .into(),
        );
    }

    let more_apps: Vec<View<Message>> = app
        .apps
        .iter()
        .filter(|entry| !entry.featured)
        .take(12)
        .map(|entry| app_card(entry, preferred))
        .collect();
    if !more_apps.is_empty() {
        blocks.push(
            col![
                section_heading(tr!("explore-more")),
                wrap_box(more_apps).item_width(280.0, 360.0).spacing(12.0),
            ]
            .spacing(10.0)
            .into(),
        );
    }

    overlay![
        column(blocks)
            .spacing(28.0)
            .clamp(EXPLORE_MAX_WIDTH, EXPLORE_MAX_WIDTH)
            .margin(Insets {
                top: 12.0,
                right: side_margin,
                bottom: 28.0,
                left: side_margin,
            })
    ]
    .align(Align::Center, Align::Start)
    .into()
}

fn section_heading(title: String) -> View<Message> {
    label(title)
        .font(Font::HEADING)
        .align(Align::Start, Align::Center)
        .into()
}
