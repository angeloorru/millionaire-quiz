//! The end screens: the won, lost and walked-away pages share the
//! shape - a message over a Play Again / Quit row, on a navy panel
//! over a dimmed backdrop - so they share the struct and the
//! builder.

use adw::prelude::*;

/// An end screen: the message label over a Play Again / Quit row, on
/// a navy panel over a dimmed backdrop. The won, lost and walked-away
/// screens share the shape, so they share the struct.
pub struct EndScreen {
    /// The stack page: the panel over the dimmed backdrop.
    pub page: gtk::Box,
    /// The message label (the prize text is set by the game flow).
    pub message: gtk::Label,
    pub play_again: gtk::Button,
    pub quit: gtk::Button,
    /// The panel and the button row, whose spacings scale with the
    /// window.
    panel: gtk::Box,
    buttons: gtk::Box,
}

/// The walked-away screen's initial message in the canonical
/// currency, before the game flow replaces it with the actual
/// prize.
pub(crate) const WALKED_AWAY_TEXT: &str = "You walk away with £0.";

/// A centred end screen: `message` over a Play Again / Quit row, on
/// a navy panel over a dimmed backdrop.
pub(crate) fn build_end_page(message: &str) -> EndScreen {
    let label = gtk::Label::new(Some(message));
    label.set_justify(gtk::Justification::Center);
    label.set_wrap(true);
    label.add_css_class("end-message");
    label.set_halign(gtk::Align::Center);

    let play_again = gtk::Button::with_label("Play Again");
    play_again.add_css_class("btn-gold");
    play_again.add_css_class("pill");
    let quit = gtk::Button::with_label("Quit");
    quit.add_css_class("pill");
    quit.add_css_class("btn-plain");

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    buttons.set_halign(gtk::Align::Center);
    buttons.append(&play_again);
    buttons.append(&quit);

    let panel = gtk::Box::new(gtk::Orientation::Vertical, 32);
    panel.add_css_class("screen-panel");
    panel.append(&label);
    panel.append(&buttons);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("screen-page");
    page.set_layout_manager(Some(super::ScalePageLayout::new()));
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.set_valign(gtk::Align::Center);
    page.set_halign(gtk::Align::Center);
    page.append(&panel);

    EndScreen {
        page,
        message: label,
        play_again,
        quit,
        panel: panel.clone(),
        buttons: buttons.clone(),
    }
}

impl EndScreen {
    /// Scale the spacing values with the window, like the fonts and
    /// the paddings.
    pub(crate) fn scale_spacing(&self, scale: f64) {
        self.panel.set_spacing((32.0 * scale).round() as i32);
        self.buttons.set_spacing((24.0 * scale).round() as i32);
    }
}
