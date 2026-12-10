//! The Settings panel the burger menu opens: the sound switches as
//! libadwaita rows, built on first open and refreshed from the saved
//! state on every open.

use adw::prelude::*;

use crate::window::MillionaireQuizWindow;

/// The panel and its switches, kept by the window.
pub(crate) struct SettingsPanel {
    pub(crate) dialog: adw::PreferencesDialog,
    pub(crate) menu_music: adw::SwitchRow,
    pub(crate) game_music: adw::SwitchRow,
    pub(crate) effects: adw::SwitchRow,
}

impl SettingsPanel {
    /// Build the panel, wiring each switch to its window handler: a
    /// flipped switch runs the same save-and-apply path the menu's
    /// toggles used to.
    pub(crate) fn build(window: &MillionaireQuizWindow) -> Self {
        let menu_music = adw::SwitchRow::builder()
            .title("Music on the start screen")
            .build();
        let game_music = adw::SwitchRow::builder()
            .title("Music during the game")
            .build();
        let effects = adw::SwitchRow::builder().title("Sound effects").build();
        let group = adw::PreferencesGroup::builder().title("Sound").build();
        group.add(&menu_music);
        group.add(&game_music);
        group.add(&effects);
        let page = adw::PreferencesPage::new();
        page.add(&group);
        let dialog = adw::PreferencesDialog::builder().title("Settings").build();
        dialog.add(&page);

        // Closing the panel resumes the frozen clock.
        let window_close = window.downgrade();
        dialog.connect_closed(move |_| {
            if let Some(window) = window_close.upgrade() {
                window.set_settings_open(false);
            }
        });

        let window_menu = window.downgrade();
        menu_music.connect_active_notify(move |switch| {
            if let Some(window) = window_menu.upgrade() {
                window.set_menu_music(switch.is_active());
            }
        });
        let window_game = window.downgrade();
        game_music.connect_active_notify(move |switch| {
            if let Some(window) = window_game.upgrade() {
                window.set_game_music(switch.is_active());
            }
        });
        let window_effects = window.downgrade();
        effects.connect_active_notify(move |switch| {
            if let Some(window) = window_effects.upgrade() {
                window.set_effects_enabled(switch.is_active());
            }
        });

        SettingsPanel {
            dialog,
            menu_music,
            game_music,
            effects,
        }
    }
}
