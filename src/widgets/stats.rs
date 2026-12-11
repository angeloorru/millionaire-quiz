//! The statistics page: the games played and won, the streaks, the
//! best ladder position, the answer and lifeline counts and the
//! per-tier breakdown, on the same navy panel shape as the other
//! screens. The rows refresh from the cached statistics on every
//! open and after a clear.

use adw::prelude::*;

use crate::stats::Stats;
use crate::window::MillionaireQuizWindow;

/// The Clear button's confirmation, built per click like the
/// questions file dialog. The response cannot be driven headlessly;
/// the tests call `window.confirm_clear_statistics` to run the
/// construction.
pub(crate) fn confirm_clear(window: &MillionaireQuizWindow) {
    let dialog = adw::AlertDialog::builder()
        .heading("Clear all statistics?")
        .body("Games, streaks, ladder and lifeline counts are reset and cannot be restored.")
        .build();
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("clear", "Clear");
    dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
    let window_weak = window.downgrade();
    dialog.choose(Some(window), gtk::gio::Cancellable::NONE, move |response| {
        if response.as_str() == "clear"
            && let Some(window) = window_weak.upgrade()
        {
            window.clear_statistics();
        }
    });
}

/// The pieces of the statistics page `Widgets::build` keeps.
pub struct StatsPage {
    /// The stack page: the panel over the dimmed backdrop.
    pub page: gtk::Box,
    /// The panel itself: its spacing scales with the window like the
    /// welcome panel.
    pub(crate) panel: gtk::Box,
    /// The Start button: mid-game it reads Continue and returns to
    /// the suspended game.
    pub btn_start: gtk::Button,
    /// The Clear statistics button, behind a confirmation.
    pub btn_clear: gtk::Button,
    /// The value labels, refreshed by `refresh`.
    pub lbl_games_played: gtk::Label,
    pub lbl_win_rate: gtk::Label,
    pub lbl_current_streak: gtk::Label,
    pub lbl_best_streak: gtk::Label,
    pub lbl_best_question: gtk::Label,
    pub lbl_correct: gtk::Label,
    pub lbl_lifeline_fifty_fifty: gtk::Label,
    pub lbl_lifeline_call: gtk::Label,
    pub lbl_lifeline_audience: gtk::Label,
    /// The per-tier section, hidden while no tier is recorded.
    pub tier_section: gtk::Box,
    /// The per-tier rows grid, rebuilt by `refresh`.
    tier_rows: gtk::Grid,
    /// The rows grid, whose spacings scale with the window.
    grid: gtk::Grid,
    /// The button row, whose spacing scales with the window.
    buttons: gtk::Box,
}

/// A whole percent, rounded half up.
fn percent(part: u64, total: u64) -> u64 {
    let Some(total) = std::num::NonZeroU64::new(total) else {
        return 0;
    };
    (part * 100 + total.get() / 2) / total
}

/// Add a name/value row to `grid` at `row`, returning the value
/// label.
fn add_row(grid: &gtk::Grid, row: i32, name: &str) -> gtk::Label {
    let name = gtk::Label::new(Some(name));
    name.add_css_class("stats-name");
    name.set_halign(gtk::Align::Start);
    let value = gtk::Label::new(Some("0"));
    value.add_css_class("stats-value");
    value.set_halign(gtk::Align::End);
    grid.attach(&name, 0, row, 1, 1);
    grid.attach(&value, 1, row, 1, 1);
    value
}

/// The statistics page: the rows on a navy panel over a dimmed
/// backdrop, sharing the shape of the other screens.
pub(crate) fn build_stats_page() -> StatsPage {
    let title = gtk::Label::new(Some("Statistics"));
    title.add_css_class("welcome-title");
    title.set_halign(gtk::Align::Center);

    let grid = gtk::Grid::new();
    grid.set_row_spacing(10);
    grid.set_column_spacing(48);
    grid.set_halign(gtk::Align::Center);
    let lbl_games_played = add_row(&grid, 0, "Games played");
    let lbl_win_rate = add_row(&grid, 1, "Win rate");
    let lbl_current_streak = add_row(&grid, 2, "Current streak");
    let lbl_best_streak = add_row(&grid, 3, "Best streak");
    let lbl_best_question = add_row(&grid, 4, "Best ladder");
    let lbl_correct = add_row(&grid, 5, "Correct answers");
    let lbl_lifeline_fifty_fifty = add_row(&grid, 6, "50:50 used");
    let lbl_lifeline_call = add_row(&grid, 7, "Phone a friend used");
    let lbl_lifeline_audience = add_row(&grid, 8, "Ask the audience used");

    // The per-tier breakdown, hidden until the tiers feature records
    // one.
    let tier_title = gtk::Label::new(Some("By difficulty"));
    tier_title.add_css_class("stats-tier-title");
    tier_title.set_halign(gtk::Align::Center);
    let tier_rows = gtk::Grid::new();
    tier_rows.set_row_spacing(6);
    tier_rows.set_column_spacing(48);
    tier_rows.set_halign(gtk::Align::Center);
    let tier_section = gtk::Box::new(gtk::Orientation::Vertical, 6);
    tier_section.append(&tier_title);
    tier_section.append(&tier_rows);
    tier_section.set_visible(false);

    let btn_start = gtk::Button::with_label("Start");
    btn_start.add_css_class("btn-gold");
    btn_start.add_css_class("pill");
    let btn_clear = gtk::Button::with_label("Clear statistics");
    btn_clear.add_css_class("pill");
    btn_clear.add_css_class("destructive-action");
    btn_clear.add_css_class("btn-plain");
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 24);
    buttons.set_halign(gtk::Align::Center);
    buttons.append(&btn_start);
    buttons.append(&btn_clear);

    let panel = gtk::Box::new(gtk::Orientation::Vertical, 18);
    panel.add_css_class("screen-panel");
    panel.append(&title);
    panel.append(&grid);
    panel.append(&tier_section);
    panel.append(&buttons);

    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.add_css_class("screen-page");
    page.set_layout_manager(Some(super::ScalePageLayout::new()));
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.set_valign(gtk::Align::Center);
    page.set_halign(gtk::Align::Center);
    page.append(&panel);

    StatsPage {
        page,
        panel,
        grid: grid.clone(),
        buttons: buttons.clone(),
        btn_start,
        btn_clear,
        lbl_games_played,
        lbl_win_rate,
        lbl_current_streak,
        lbl_best_streak,
        lbl_best_question,
        lbl_correct,
        lbl_lifeline_fifty_fifty,
        lbl_lifeline_call,
        lbl_lifeline_audience,
        tier_section,
        tier_rows,
    }
}

impl StatsPage {
    /// Scale the spacing values with the window, like the fonts and
    /// the paddings: the unscaled spacing would outgrow the scaled
    /// text at small window sizes and push content past the panel.
    pub(crate) fn scale_spacing(&self, scale: f64) {
        let round = |design: f64| (design * scale).round() as u32;
        self.panel.set_spacing((18.0 * scale).round() as i32);
        self.grid.set_row_spacing(round(10.0));
        self.grid.set_column_spacing(round(48.0));
        self.tier_rows.set_row_spacing(round(6.0));
        self.tier_rows.set_column_spacing(round(48.0));
        self.tier_section.set_spacing(round(6.0) as i32);
        self.buttons.set_spacing(round(24.0) as i32);
    }

    /// Refresh every row from `stats`, including the per-tier
    /// section's rows and visibility.
    pub(crate) fn refresh(&self, stats: &Stats) {
        self.lbl_games_played
            .set_text(&stats.games_played.to_string());
        self.lbl_win_rate.set_text(&format!(
            "{}%",
            percent(stats.games_won, stats.games_played)
        ));
        self.lbl_current_streak
            .set_text(&stats.current_streak.to_string());
        self.lbl_best_streak
            .set_text(&stats.best_streak.to_string());
        let best_question = if stats.best_question == 0 {
            "-".to_owned()
        } else {
            format!("Question {}", stats.best_question)
        };
        self.lbl_best_question.set_text(&best_question);
        self.lbl_correct.set_text(&format!(
            "{} of {}, {}%",
            stats.answers_correct,
            stats.answers_total,
            percent(stats.answers_correct, stats.answers_total)
        ));
        self.lbl_lifeline_fifty_fifty
            .set_text(&stats.lifeline_fifty_fifty.to_string());
        self.lbl_lifeline_call
            .set_text(&stats.lifeline_call.to_string());
        self.lbl_lifeline_audience
            .set_text(&stats.lifeline_audience.to_string());

        while let Some(child) = self.tier_rows.first_child() {
            self.tier_rows.remove(&child);
        }
        for (row, (tier, (correct, total))) in stats.tier_correct.iter().enumerate() {
            let name = gtk::Label::new(Some(tier));
            name.add_css_class("stats-name");
            name.set_halign(gtk::Align::Start);
            let value = gtk::Label::new(Some(&format!(
                "{} of {}, {}%",
                correct,
                total,
                percent(*correct, *total)
            )));
            value.add_css_class("stats-value");
            value.set_halign(gtk::Align::End);
            self.tier_rows.attach(&name, 0, row as i32, 1, 1);
            self.tier_rows.attach(&value, 1, row as i32, 1, 1);
        }
        self.tier_section
            .set_visible(!stats.tier_correct.is_empty());
    }
}
