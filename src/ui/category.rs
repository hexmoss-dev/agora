use std::rc::Rc;

use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    model::{Category, SourceFilter, SourceKind},
    tr,
    ui::widgets::{app_card, category_title},
};

const CATEGORY_MAX_WIDTH: f32 = 1040.0;

pub fn page(app: &Agora, category: Category, filter: SourceFilter, cx: &Context) -> Page<Message> {
    let preferred = SourceKind::from(app.prefs.preferred_source);
    let show_source_badge = app.has_multiple_sources();
    let side_margin = if cx.narrow() { 16.0 } else { 24.0 };
    let entries: Rc<Vec<_>> = Rc::new(
        app.apps_in_category(category, filter)
            .into_iter()
            .cloned()
            .collect(),
    );

    let content: View<Message> = if entries.is_empty() {
        empty_state(category.icon_name(), tr!("empty-category-title"))
            .description(tr!("empty-category-body"))
            .into()
    } else {
        let count = entries.len();
        let grid_view = lazy_grid(3, count, (280.0, 96.0), move |index| {
            app_card(&entries[index], preferred, show_source_badge)
        })
        .fit_columns(1, 3)
        .spacing(12.0)
        .expand_width();
        grid_view
            .align(Align::Fill, Align::Start)
            .clamp(CATEGORY_MAX_WIDTH, CATEGORY_MAX_WIDTH)
            .margin(Insets::xy(side_margin, 16.0))
            .into()
    };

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
