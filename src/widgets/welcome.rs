//! The welcome page: the game title, the rules, the currency
//! selector and the Start button, over a dimmed backdrop and on a
//! navy panel. The panel's pieces are sized to fit the design board
//! (673px tall) at scale 1 and scale with the window like the
//! board, so the panel always fits: at the design size, maximized,
//! and in a snapped window.

use adw::prelude::*;

use super::{FeedbackKind, Widgets};
use crate::RESOURCE_BASE;
use crate::settings::Currency;

/// The pieces of the welcome page `Widgets::build` keeps.
pub(crate) struct WelcomePage {
    pub(crate) page: gtk::Box,
    pub(crate) btn_start: gtk::Button,
    pub(crate) panel: gtk::Box,
    pub(crate) logo: gtk::Image,
    pub(crate) rules: gtk::Label,
    pub(crate) details: gtk::Label,
    pub(crate) feedback: gtk::Label,
    pub(crate) btn_questions_file: gtk::Button,
    pub(crate) currency_buttons: [gtk::Button; 3],
}

/// The welcome screen's rules in the canonical currency; the
/// display currency swaps the £ signs (see `Currency::swap`).
pub(crate) const RULES_TEXT: &str = "Answer fifteen questions to win £1 million. Three lifelines help\n\
             you along the way: 50:50, phone a friend and ask the audience.\n\
             The first five questions give you 15 seconds each, the next five\n\
             30 seconds, and the final five are untimed. A lifeline restarts the\n\
             clock, and running out of time counts as a wrong answer.\n\
             £1,000 and £32,000 are safe havens: answer wrong after clearing one\n\
             and you still leave with that prize; before them, you leave with £0.\n\
             You can also walk away at any time and keep the prize of your last\n\
             correct answer.";

/// The extra notes the How to Play entry adds below the rules:
/// what the game does with the currency choice and the questions
/// file when they cannot be used. Kept to two lines so the panel
/// still fits the board (see `welcome_panel_fits_the_window_at_any_size`).
/// No currency symbols on purpose: the text names the behaviour,
/// not the amounts.
pub(crate) const DETAILS_TEXT: &str = "Your currency choice is saved for the next launch; an unreadable \
         preference file falls back to dollars. An unreadable questions file \
         is ignored with a warning and the built-in questions play.";

/// The welcome page: the game title, the rules, the currency
/// selector and the Start button, over a dimmed backdrop and on a
/// navy panel. The panel's pieces are sized to fit the design board
/// (673px tall) at scale 1 and scale with the window like the
/// board, so the panel always fits: at the design size, maximized,
/// and in a snapped window.
pub(crate) fn build_welcome_page() -> WelcomePage {
    let title = gtk::Label::new(Some("Millionaire Quiz"));
    title.add_css_class("welcome-title");
    title.set_halign(gtk::Align::Center);

    let logo = gtk::Image::from_resource(&format!("{RESOURCE_BASE}/img/logo.svg"));
    logo.set_pixel_size(120);
    logo.set_halign(gtk::Align::Center);

    // The rules text is filled by `set_currency`, so it always
    // shows the selected currency.
    let rules = gtk::Label::new(None);
    rules.set_justify(gtk::Justification::Center);
    rules.set_wrap(true);
    rules.add_css_class("welcome-rules");
    rules.set_halign(gtk::Align::Center);

    // The How to Play extras: shown only when the rules page is
    // opened from the burger menu, never on the start page.
    let details = gtk::Label::new(Some(DETAILS_TEXT));
    details.set_justify(gtk::Justification::Center);
    details.set_wrap(true);
    details.add_css_class("welcome-details");
    details.set_halign(gtk::Align::Center);
    details.set_visible(false);

    // The import result: a success line or the first validation
    // errors, in the notes' slot so the panel keeps fitting.
    let feedback = gtk::Label::new(None);
    feedback.set_justify(gtk::Justification::Center);
    feedback.set_wrap(true);
    feedback.set_lines(3);
    feedback.set_ellipsize(gtk::pango::EllipsizeMode::End);
    feedback.set_max_width_chars(72);
    feedback.add_css_class("welcome-feedback");
    feedback.set_halign(gtk::Align::Center);
    feedback.set_visible(false);

    // The controls row: the currency selector (£ / € / $, the
    // active one highlighted in gold) and the questions-file
    // import.
    let currency_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    currency_row.set_halign(gtk::Align::Center);
    let currency_buttons = std::array::from_fn(|index| {
        let currency = Currency::ALL[index];
        let button = gtk::Button::with_label(currency.symbol());
        button.add_css_class("currency-btn");
        button.add_css_class("pill");
        button.set_tooltip_text(Some(currency.name()));
        currency_row.append(&button);
        button
    });
    let btn_questions_file = gtk::Button::with_label("Import questions");
    btn_questions_file.add_css_class("currency-btn");
    btn_questions_file.add_css_class("pill");
    btn_questions_file.set_tooltip_text(Some("Import a questions file"));
    currency_row.append(&btn_questions_file);

    let btn_start = gtk::Button::with_label("Start");
    btn_start.add_css_class("btn-gold");
    btn_start.add_css_class("pill");
    btn_start.set_halign(gtk::Align::Center);

    let panel = gtk::Box::new(gtk::Orientation::Vertical, 18);
    panel.add_css_class("screen-panel");
    panel.append(&logo);
    panel.append(&title);
    panel.append(&rules);
    panel.append(&details);
    panel.append(&feedback);
    panel.append(&currency_row);
    panel.append(&btn_start);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("screen-page");
    page.set_layout_manager(Some(super::ScalePageLayout::new()));
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.set_valign(gtk::Align::Center);
    page.set_halign(gtk::Align::Center);
    page.append(&panel);

    WelcomePage {
        page,
        btn_start,
        panel,
        logo,
        rules,
        details,
        feedback,
        btn_questions_file,
        currency_buttons,
    }
}

impl Widgets {
    /// The welcome screen's controls (the currency selector and the
    /// questions-file import) are insensitive while a game runs,
    /// including the suspended How to Play view, so the board cannot
    /// be left in a different currency - or question set - from the
    /// selector.
    pub(crate) fn set_welcome_sensitive(&self, sensitive: bool) {
        for button in &self.currency_buttons {
            button.set_sensitive(sensitive);
        }
        self.btn_questions_file.set_sensitive(sensitive);
    }

    /// Show or hide the How to Play notes. The logo steps aside for
    /// them: the panel is sized so the start page fills the board, and
    /// the notes need the logo's row to fit (see
    /// `welcome_panel_fits_the_window_at_any_size`). Public (doc-hidden)
    /// for the tests.
    #[doc(hidden)]
    pub fn set_details_visible(&self, visible: bool) {
        self.welcome_details.set_visible(visible);
        if visible {
            // The notes and an import result share one slot.
            self.welcome_feedback.set_visible(false);
        }
        self.welcome_logo
            .set_visible(!visible && !self.welcome_feedback.get_visible());
    }

    /// Show an import result in the notes slot: the notes and the logo
    /// step aside so the panel keeps fitting; only one extra block
    /// shows at a time. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn show_feedback(&self, text: &str, kind: FeedbackKind) {
        self.welcome_details.set_visible(false);
        self.welcome_logo.set_visible(false);
        self.welcome_feedback.set_text(text);
        for class in ["success", "error", "warning"] {
            self.welcome_feedback.remove_css_class(class);
        }
        self.welcome_feedback.add_css_class(match kind {
            FeedbackKind::Success => "success",
            FeedbackKind::Error => "error",
            FeedbackKind::Warning => "warning",
        });
        self.welcome_feedback.set_visible(true);
    }

    /// Hide the import result and bring the logo back unless the notes
    /// are showing. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn clear_feedback(&self) {
        self.welcome_feedback.set_visible(false);
        if !self.welcome_details.get_visible() {
            self.welcome_logo.set_visible(true);
        }
    }
}
