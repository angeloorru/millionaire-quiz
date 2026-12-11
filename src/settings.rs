//! The persisted user settings: the display currency and the sound
//! switches. Stored as TOML in the XDG config dir; a missing or
//! invalid file falls back to dollars, the effects on, the start
//! screen's music on and the game's music off.

use gtk::glib;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::APPLICATION_ID;

/// The display currency. A questions file may use any of the supported
/// symbols for its prizes; the selected currency replaces them all at
/// display time, numbers unchanged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    /// The pound sterling.
    #[serde(alias = "gbp", alias = "£")]
    Gbp,
    /// The euro.
    #[serde(alias = "eur", alias = "€")]
    Eur,
    /// The US dollar: the fallback when nothing is saved.
    #[serde(alias = "usd", alias = "$")]
    #[default]
    Usd,
}

impl Currency {
    /// All currencies, in selector order.
    pub const ALL: [Currency; 3] = [Currency::Gbp, Currency::Eur, Currency::Usd];

    /// The symbols a questions file may use for prizes.
    pub const SYMBOLS: [char; 3] = ['£', '€', '$'];

    /// Whether `ch` is a currency symbol the game understands.
    pub fn is_symbol(ch: char) -> bool {
        Self::SYMBOLS.contains(&ch)
    }

    /// The symbol shown on the selector and in prizes.
    pub fn symbol(self) -> &'static str {
        match self {
            Currency::Gbp => "£",
            Currency::Eur => "€",
            Currency::Usd => "$",
        }
    }

    /// The full name, for the selector's tooltips.
    pub fn name(self) -> &'static str {
        match self {
            Currency::Gbp => "Pound sterling",
            Currency::Eur => "Euro",
            Currency::Usd => "US dollar",
        }
    }

    /// Replace every supported currency symbol (£, €, $) in `text`
    /// with this currency's symbol, numbers unchanged. A questions file
    /// may use whichever of the symbols it likes: the display currency
    /// wins. Unsupported symbols (like ¥) are the file author's own
    /// text and stay as written.
    pub fn swap(self, text: &str) -> String {
        let mut swapped = String::with_capacity(text.len());
        for ch in text.chars() {
            if Self::is_symbol(ch) {
                swapped.push_str(self.symbol());
            } else {
                swapped.push(ch);
            }
        }
        swapped
    }
}
/// The persisted settings. Missing fields keep their defaults, so
/// older files stay readable.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub currency: Currency,
    /// Whether the start screen plays the music, once the user picks
    /// a preference. `None` (never picked) keeps it on. A file
    /// written by an older version carries a plain boolean, which
    /// becomes the start screen's preference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<bool>,
    /// Whether the game plays the music, once the user picks a
    /// preference. `None` (never picked) keeps it off: the start
    /// screen's music ends when the game begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_music: Option<bool>,
    /// Whether the answer click, lifeline tap and button clicks play.
    #[serde(default = "enabled_by_default")]
    pub effects: bool,
}

/// The fallback for the effects switch: older settings files without
/// the key start with the effects on.
fn enabled_by_default() -> bool {
    true
}

impl Default for Settings {
    /// The fallbacks for a missing or invalid file: dollars, the
    /// effects on, the start screen's music on and the game's music
    /// unpicked (off).
    fn default() -> Self {
        Settings {
            currency: Currency::default(),
            music: None,
            game_music: None,
            effects: true,
        }
    }
}

impl Settings {
    /// The settings file: `$XDG_CONFIG_HOME/<application id>/settings.toml`.
    /// Under Flatpak XDG_CONFIG_HOME already ends in the application
    /// id, so the id appears twice in the sandbox path - expected.
    pub fn path() -> PathBuf {
        glib::user_config_dir()
            .join(APPLICATION_ID)
            .join("settings.toml")
    }

    /// Load the saved settings; a missing file (first run) and an
    /// invalid one (a warning is printed) fall back to the defaults.
    pub fn load() -> Settings {
        let path = Self::path();
        if !path.exists() {
            return Settings::default();
        }
        match Self::load_from(&path) {
            Ok(settings) => settings,
            Err(error) => {
                glib::g_warning!(
                    crate::APPLICATION_ID,
                    "Ignoring the settings file {}: {error}",
                    path.display()
                );
                Settings::default()
            }
        }
    }

    /// Read settings from `path`. A missing file is an error too: the
    /// caller (`load`) decides the fallback. Public (doc-hidden) for
    /// the tests.
    #[doc(hidden)]
    pub fn load_from(path: &Path) -> Result<Settings, String> {
        let contents = std::fs::read_to_string(path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        toml::from_str(&contents)
            .map_err(|error| format!("could not parse {}: {error}", path.display()))
    }

    /// Save to the settings file: create the directory, write a
    /// 0600 temp file, sync it, rename over the target so a crash can
    /// never leave a partial settings file behind.
    pub fn save(&self) -> Result<(), String> {
        Self::save_to(self, &Self::path())
    }

    /// Write `settings` to `path`. Public (doc-hidden) for the tests.
    /// The parent directory is created but never chmodded (the tests
    /// share parents like /tmp); the 0600 file mode is the guarantee.
    #[doc(hidden)]
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let contents = toml::to_string(self)
            .map_err(|error| format!("could not serialise the settings: {error}"))?;
        let parent = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("could not create {}: {error}", parent.display()))?;

        // The temp file lives next to the target, so the rename below
        // cannot cross devices. The mode applies at creation, and the
        // rename keeps it.
        let temporary = path.with_extension("tmp");
        let write = || -> std::io::Result<()> {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&temporary)?;
            file.write_all(contents.as_bytes())?;
            file.sync_all()
        };
        if let Err(error) = write() {
            let _ = std::fs::remove_file(&temporary);
            return Err(format!("could not write {}: {error}", temporary.display()));
        }
        std::fs::rename(&temporary, path).map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            format!("could not replace {}: {error}", path.display())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unique scratch path for a test: each test gets its own, so
    /// they can run in parallel without clobbering each other.
    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "millionaire-quiz-settings-{name}-{}",
            std::process::id()
        ))
    }

    #[test]
    fn swap_replaces_every_supported_symbol() {
        assert_eq!(Currency::Gbp.swap("£1,000"), "£1,000");
        assert_eq!(Currency::Eur.swap("£1,000"), "€1,000");
        assert_eq!(Currency::Usd.swap("£1,000"), "$1,000");
        assert_eq!(Currency::Eur.swap("no currency here"), "no currency here");
        assert_eq!(
            Currency::Eur.swap("£1,000 and $32,000"),
            "€1,000 and €32,000"
        );
        assert_eq!(Currency::Gbp.swap("€42"), "£42", "a euro file shows pounds");
        assert_eq!(Currency::Usd.swap("€42"), "$42");
        assert_eq!(
            Currency::Eur.swap("€42"),
            "€42",
            "the selected currency stays as written"
        );
        assert_eq!(
            Currency::Usd.swap("¥1,000"),
            "¥1,000",
            "unsupported symbols stay as written"
        );
    }

    #[test]
    fn display_and_symbols() {
        assert_eq!(Currency::Gbp.symbol(), "£");
        assert_eq!(Currency::Eur.symbol(), "€");
        assert_eq!(Currency::Usd.symbol(), "$");
        assert_eq!(Currency::Gbp.name(), "Pound sterling");
        assert_eq!(Currency::Eur.name(), "Euro");
        assert_eq!(Currency::Usd.name(), "US dollar");
        for symbol in Currency::SYMBOLS {
            assert!(Currency::is_symbol(symbol), "{symbol} is a currency symbol");
        }
        assert!(!Currency::is_symbol('¥'));
        assert!(!Currency::is_symbol('1'));
    }

    #[test]
    fn defaults_to_dollars() {
        assert_eq!(Currency::default(), Currency::Usd);
        assert_eq!(Settings::default().currency, Currency::Usd);
        assert_eq!(
            Settings::default().music,
            None,
            "the start screen's music starts unpicked"
        );
        assert_eq!(
            Settings::default().game_music,
            None,
            "the game's music starts unpicked"
        );
        assert!(Settings::default().effects, "the effects start on");
    }

    #[test]
    fn load_and_save_round_trip() {
        let path = scratch("round-trip");
        let settings = Settings {
            currency: Currency::Eur,
            music: Some(false),
            game_music: Some(true),
            effects: true,
        };
        settings.save_to(&path).expect("saving the settings failed");
        assert_eq!(Settings::load_from(&path), Ok(settings));
        let saved = std::fs::read_to_string(&path).expect("the saved file exists");
        assert!(
            saved.contains("music = false") && saved.contains("effects = true"),
            "the sound switches were not saved: {saved}"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_missing_file_is_an_error() {
        assert!(Settings::load_from(&scratch("missing")).is_err());
    }

    #[test]
    fn malformed_settings_are_rejected() {
        let path = scratch("malformed");
        std::fs::write(&path, "not toml at all").expect("writing the scratch file failed");
        assert!(Settings::load_from(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_unknown_currency_is_rejected() {
        let path = scratch("unknown");
        std::fs::write(&path, "currency = \"YEN\"").expect("writing the scratch file failed");
        assert!(Settings::load_from(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn lowercase_and_symbol_currencies_are_accepted() {
        let path = scratch("aliases");
        std::fs::write(&path, "currency = \"eur\"").expect("writing the scratch file failed");
        assert_eq!(
            Settings::load_from(&path).map(|settings| settings.currency),
            Ok(Currency::Eur)
        );
        std::fs::write(&path, "currency = \"€\"").expect("writing the scratch file failed");
        assert_eq!(
            Settings::load_from(&path).map(|settings| settings.currency),
            Ok(Currency::Eur)
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_settings_file_without_a_currency_defaults_to_dollars() {
        let path = scratch("empty");
        std::fs::write(&path, "").expect("writing the scratch file failed");
        assert_eq!(Settings::load_from(&path), Ok(Settings::default()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_settings_file_without_sound_switches_keeps_the_defaults() {
        let path = scratch("sound-defaults");
        std::fs::write(&path, "currency = \"GBP\"").expect("writing the scratch file failed");
        let settings = Settings::load_from(&path).expect("loading the settings failed");
        assert!(
            settings.music.is_none() && settings.game_music.is_none() && settings.effects,
            "an older file keeps the music unpicked and the effects on"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn disabled_sound_switches_load_from_the_file() {
        let path = scratch("sound-off");
        std::fs::write(
            &path,
            "currency = \"EUR\"\nmusic = false\ngame_music = false\neffects = false\n",
        )
        .expect("writing the scratch file failed");
        assert_eq!(
            Settings::load_from(&path),
            Ok(Settings {
                currency: Currency::Eur,
                music: Some(false),
                game_music: Some(false),
                effects: false,
            })
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unknown_settings_keys_are_ignored() {
        let path = scratch("unknown-key");
        std::fs::write(&path, "currency = \"USD\"\nfuture_key = true\n")
            .expect("writing the scratch file failed");
        assert!(
            Settings::load_from(&path).is_ok(),
            "a key this version does not know must not break the load"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn saving_creates_the_directory_and_a_private_file() {
        let path = scratch("private").join("nested").join("settings.toml");
        Settings::default()
            .save_to(&path)
            .expect("saving the settings failed");
        assert_eq!(Settings::load_from(&path), Ok(Settings::default()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("the settings file exists")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "the settings file is private");
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_save_over_an_existing_file_replaces_it() {
        let path = scratch("replace");
        Settings::default()
            .save_to(&path)
            .expect("saving the settings failed");
        Settings {
            currency: Currency::Gbp,
            ..Settings::default()
        }
        .save_to(&path)
        .expect("re-saving the settings failed");
        assert_eq!(
            Settings::load_from(&path),
            Ok(Settings {
                currency: Currency::Gbp,
                ..Settings::default()
            })
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("the settings file exists")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "the replaced file stays private");
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_save_into_a_file_blocked_location_is_an_error() {
        let parent = scratch("blocked");
        std::fs::write(&parent, "").expect("writing the scratch file failed");
        let result = Settings::default().save_to(&parent.join("settings.toml"));
        assert!(result.is_err(), "the parent is a file, not a directory");
        let _ = std::fs::remove_file(&parent);
    }

    #[test]
    fn a_save_over_a_directory_is_an_error() {
        let path = scratch("directory");
        std::fs::create_dir_all(&path).expect("creating the scratch dir failed");
        let result = Settings::default().save_to(&path);
        assert!(result.is_err(), "the target is a directory");
        assert!(
            !path.with_extension("tmp").exists(),
            "the temp file was cleaned up"
        );
        let _ = std::fs::remove_dir_all(&path);
    }
}
