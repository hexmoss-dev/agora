use meridian_toolkit::prelude::*;

use crate::{
    app::{Agora, Message},
    settings::{CheckInterval, FlatpakScopeSetting, PreferredSourceSetting},
    tr,
};

pub fn dialog_view(app: &Agora) -> View<Message> {
    let preferred_index = usize::from(app.prefs.preferred_source == PreferredSourceSetting::Native);
    let scope_index = usize::from(app.prefs.flatpak_scope == FlatpakScopeSetting::System);

    let general_section = section(tr!("pref-section-sources")).rows(views![
        combo_row(
            tr!("pref-preferred-source"),
            [tr!("source-flatpak"), tr!("source-native")],
            preferred_index,
            |idx| Message::SetPreferredSource(if idx == 1 {
                PreferredSourceSetting::Native
            } else {
                PreferredSourceSetting::Flatpak
            }),
        )
        .subtitle(tr!("pref-preferred-source-desc")),
        combo_row(
            tr!("pref-flatpak-scope"),
            [tr!("scope-user"), tr!("scope-system")],
            scope_index,
            |idx| Message::SetFlatpakScope(if idx == 1 {
                FlatpakScopeSetting::System
            } else {
                FlatpakScopeSetting::User
            }),
        )
        .subtitle(tr!("pref-flatpak-scope-desc")),
        switch_row(
            tr!("pref-show-system-packages"),
            app.prefs.show_system_packages,
            Message::SetShowSystemPackages(!app.prefs.show_system_packages),
        )
        .subtitle(tr!("pref-show-system-packages-desc")),
    ]);

    let interval_choices = [
        tr!("interval-6h"),
        tr!("interval-daily"),
        tr!("interval-weekly"),
    ];
    let updates_section = section(tr!("pref-section-updates")).rows(views![
        switch_row(
            tr!("pref-auto-check"),
            app.prefs.auto_check_updates,
            Message::SetAutoCheckUpdates(!app.prefs.auto_check_updates),
        )
        .subtitle(tr!("pref-auto-check-desc")),
        combo_row(
            tr!("pref-check-interval"),
            interval_choices,
            app.prefs.check_interval.index(),
            |idx| Message::SetCheckInterval(CheckInterval::from_index(idx)),
        )
        .enabled(app.prefs.auto_check_updates)
        .subtitle(if app.prefs.auto_check_updates {
            tr!("pref-check-interval-desc")
        } else {
            tr!("pref-check-interval-disabled")
        }),
        switch_row(
            tr!("pref-skip-metered"),
            app.prefs.skip_metered_connections,
            Message::SetSkipMetered(!app.prefs.skip_metered_connections),
        )
        .subtitle(tr!("pref-skip-metered-desc")),
        switch_row(
            tr!("pref-native-offline"),
            app.prefs.native_offline_updates,
            Message::SetNativeOfflineUpdates(!app.prefs.native_offline_updates),
        )
        .subtitle(tr!("pref-native-offline-desc")),
    ]);

    settings_dialog(tr!("dialog-preferences"), Message::CloseModal)
        .page(tr!("pref-page-general"), [general_section])
        .page(tr!("pref-page-updates"), [updates_section])
        .into()
}
