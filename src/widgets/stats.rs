//! The statistics page: the games played and won, the streaks, the
//! best ladder position, the answer and lifeline counts and the
//! per-tier breakdown, on the same navy panel shape as the other
//! screens. The rows refresh from the cached statistics on every
//! open and after a clear.

use adw::prelude::*;

use crate::questions::Tier;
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
    /// The per-tier strip, rebuilt by `refresh`: two lines of
    /// name/value pairs, short enough that the buttons keep their
    /// place.
    tier_flow: gtk::FlowBox,
    /// The spacing between a tier's name and value, scaled with the
    /// window like the strip's own spacings.
    tier_group_spacing: std::cell::Cell<u32>,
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

    // The per-tier breakdown, hidden until a levelled answer records
    // one. The strip packs the tiers two per line, so the section
    // adds one compact block instead of four rows: the buttons below
    // keep their place on the panel.
    let tier_title = gtk::Label::new(Some("By difficulty"));
    tier_title.add_css_class("stats-tier-title");
    tier_title.set_halign(gtk::Align::Center);
    let tier_flow = gtk::FlowBox::new();
    tier_flow.set_row_spacing(6);
    tier_flow.set_column_spacing(24);
    tier_flow.set_max_children_per_line(2);
    tier_flow.set_halign(gtk::Align::Center);
    let tier_section = gtk::Box::new(gtk::Orientation::Vertical, 6);
    tier_section.append(&tier_title);
    tier_section.append(&tier_flow);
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

    // The rows grid lives in a scrollable middle section: a window
    // shorter than the full panel scrolls the rows instead of
    // pushing the title, the difficulty strip or the buttons out of
    // the panel. Everything but the rows is pinned, so it stays
    // visible at any window size, and a window that fits the whole
    // panel looks exactly as it always did (the natural height
    // propagates, so the panel keeps its centered one-glance
    // sizing).
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_propagate_natural_width(true);
    scroller.set_propagate_natural_height(true);
    scroller.set_child(Some(&grid));

    let panel = gtk::Box::new(gtk::Orientation::Vertical, 18);
    panel.add_css_class("screen-panel");
    panel.append(&title);
    panel.append(&scroller);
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
        tier_flow,
        tier_group_spacing: std::cell::Cell::new(8),
    }
}

/// The display form of a tier name: "easy" becomes "Easy". The files
/// and the saved statistics keep the exact lowercase names; only the
/// screen capitalises.
fn capitalise(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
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
        self.tier_flow.set_row_spacing(round(6.0));
        self.tier_flow.set_column_spacing(round(24.0));
        self.tier_group_spacing.set(round(8.0));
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

        while let Some(child) = self.tier_flow.first_child() {
            self.tier_flow.remove(&child);
        }
        // The four tiers in ladder order first, then any other key a
        // hand-written stats file carries, so the strip reads Easy,
        // Medium, Hard, Genius.
        let mut rows: Vec<(&str, &(u64, u64))> = Tier::ALL
            .iter()
            .filter_map(|tier| {
                stats
                    .tier_correct
                    .get(tier.name())
                    .map(|entry| (tier.name(), entry))
            })
            .collect();
        for (name, entry) in &stats.tier_correct {
            if Tier::from_name(name).is_none() {
                rows.push((name.as_str(), entry));
            }
        }
        let group_spacing = self.tier_group_spacing.get() as i32;
        for (name, (correct, total)) in rows {
            let group = gtk::Box::new(gtk::Orientation::Horizontal, group_spacing);
            let label = gtk::Label::new(Some(&capitalise(name)));
            label.add_css_class("stats-name");
            let value = gtk::Label::new(Some(&format!(
                "{} of {}, {}%",
                correct,
                total,
                percent(*correct, *total)
            )));
            value.add_css_class("stats-value");
            group.append(&label);
            group.append(&value);
            self.tier_flow.append(&group);
        }
        self.tier_section
            .set_visible(!stats.tier_correct.is_empty());
    }

    /// The strip's labels in display order: each tier's name followed
    /// by its value. The tests use this to pin the strip without
    /// walking widgets. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn tier_texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        let mut child = self.tier_flow.first_child();
        while let Some(item) = child {
            // A FlowBox wraps every child in a FlowBoxChild: walk
            // through it to the group.
            let item = item
                .downcast_ref::<gtk::FlowBoxChild>()
                .expect("a tier strip entry");
            let group_widget = item.child().expect("a tier strip entry carries a group");
            let group = group_widget
                .downcast_ref::<gtk::Box>()
                .expect("a tier strip group");
            let mut label = group.first_child();
            while let Some(current) = label {
                texts.push(
                    current
                        .downcast_ref::<gtk::Label>()
                        .expect("a tier strip label")
                        .text()
                        .to_string(),
                );
                label = current.next_sibling();
            }
            child = item.next_sibling();
        }
        texts
    }
}
