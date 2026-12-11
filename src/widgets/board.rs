//! The in-game board: the money ladder, the lifelines, the question
//! and the answer buttons, placed on the board's layout manager at
//! design coordinates. `build_board` returns the pieces the window's
//! `Widgets` aggregate keeps.

use adw::prelude::*;
use std::cell::RefCell;

use crate::RESOURCE_BASE;
use crate::board_layout::{BoardLayout, DesignRects, Rect};
use crate::questions::answer_letter;
use crate::timer::Timer;
use crate::window::MillionaireQuizWindow;

/// The board pieces `Widgets::build` keeps.
pub(crate) struct BoardPieces {
    pub(crate) icon_call: gtk::Image,
    pub(crate) icon_audience: gtk::Image,
    pub(crate) icon_walk_away: gtk::Image,
    pub(crate) lbl_money: gtk::Label,
    /// The money ladder box the prize labels hang from.
    pub(crate) ladder: gtk::Box,
    pub(crate) lbl_ladder: RefCell<Vec<gtk::Label>>,
    pub(crate) btn_fifty_fifty: gtk::Button,
    pub(crate) btn_call: gtk::Button,
    pub(crate) btn_audience: gtk::Button,
    pub(crate) lbl_question: gtk::Label,
    pub(crate) answer_buttons: [gtk::Button; 4],
    pub(crate) answer_labels: [gtk::Label; 4],
    /// The answer letter badges, restyled when the layout flips.
    pub(crate) letter_labels: [gtk::Label; 4],
    pub(crate) lbl_lifeline_answer: gtk::Label,
    pub(crate) btn_walk_away: gtk::Button,
    /// The answer clock: the ring with the seconds left, shown while
    /// a question is timed.
    pub(crate) timer: Timer,
}

/// Build the board's children and place them on the layout at design
/// coordinates: the money counter, the ladder, the lifelines, the
/// walk-away button, the answer clock, the question and the answer
/// buttons.
pub(crate) fn build_board(
    board: &gtk::Box,
    layout: &BoardLayout,
    window: &MillionaireQuizWindow,
) -> BoardPieces {
    // The counter sits above the ladder, horizontally centered on
    // the ladder's center in both layouts: the box spans exactly
    // the ladder's x range and the text is centered in it.
    let lbl_money = gtk::Label::new(Some("£0"));
    lbl_money.set_xalign(0.5);
    lbl_money.add_css_class("lbl-money");
    place(
        board,
        layout,
        &lbl_money,
        Rect {
            x: 1093.0,
            y: 89.0,
            width: 190.0,
            height: 48.0,
        },
        Rect {
            x: 1093.0,
            y: 47.0,
            width: 190.0,
            height: 48.0,
        },
    );

    // The money ladder: the prize for each question, highest at the
    // top. `set_ladder` fills it with the running game's questions;
    // the current question's rung is highlighted in
    // `show_current_question`.
    let ladder = gtk::Box::new(gtk::Orientation::Vertical, 0);
    ladder.add_css_class("ladder");
    let lbl_ladder = RefCell::new(Vec::new());
    // In the portrait layout the ladder runs down the full right
    // side, so it stays visible in a tall window, balanced
    // between the window edge and the answer buttons (ending in
    // line with the portrait answers at 1360). The landscape
    // ladder hugs its rungs - 15 labels with a little breathing
    // room - while its bottom stays inline with the answer
    // section: y 152 + 500 = 652. Both designs keep the walk-away
    // icon's 15 design px margin off the window's right edge.
    // When the board is taller than the design, the ladder
    // stretches over the extra space.
    place_stretch(
        board,
        layout,
        &ladder,
        Rect {
            x: 1093.0,
            y: 152.0,
            width: 190.0,
            height: 500.0,
        },
        Rect {
            x: 1093.0,
            y: 110.0,
            width: 190.0,
            height: 1250.0,
        },
    );

    let lbl_lifeline_answer = gtk::Label::new(None);
    lbl_lifeline_answer.set_justify(gtk::Justification::Center);
    lbl_lifeline_answer.set_wrap(true);
    lbl_lifeline_answer.add_css_class("lbl-lifeline-answer");
    lbl_lifeline_answer.set_visible(false);
    // The lifeline message hangs 40 design px above the
    // question's top edge in both layouts (the landscape spacing):
    // when the question grows, the message rides up with it
    // instead of being covered.
    place_above_question(
        board,
        layout,
        &lbl_lifeline_answer,
        Rect {
            x: 368.0,
            y: 240.0,
            width: 337.0,
            height: 64.0,
        },
        Rect {
            x: 180.0,
            y: 714.0,
            width: 720.0,
            height: 90.0,
        },
        40.0,
    );

    let btn_fifty_fifty = lifeline_button("btn-lifeline-fifty-fifty");
    let lbl_fifty_fifty = gtk::Label::new(Some("50:50"));
    lbl_fifty_fifty.add_css_class("lbl-lifeline-50-50");
    btn_fifty_fifty.set_child(Some(&lbl_fifty_fifty));
    // The tooltip is the mouse hint; the accessible description is
    // what a screen reader announces alongside the "50:50" label.
    btn_fifty_fifty.set_tooltip_text(Some("Remove two wrong answers"));
    btn_fifty_fifty.update_property(&[gtk::accessible::Property::Description(
        "Remove two wrong answers",
    )]);
    place(
        board,
        layout,
        &btn_fifty_fifty,
        Rect {
            x: 80.0,
            y: 40.0,
            width: 61.0,
            height: 61.0,
        },
        Rect {
            x: 80.0,
            y: 40.0,
            width: 61.0,
            height: 61.0,
        },
    );
    let icon_call = lifeline_icon("icon-phone.png");
    let icon_audience = lifeline_icon("icon-audience.png");
    let btn_call = lifeline_button("btn-lifeline-call");
    btn_call.set_child(Some(&icon_call));
    // An icon button: the tooltip is its mouse hint, the accessible
    // label is what a screen reader announces.
    btn_call.set_tooltip_text(Some("Phone a friend"));
    btn_call.update_property(&[gtk::accessible::Property::Label("Phone a friend")]);
    place(
        board,
        layout,
        &btn_call,
        Rect {
            x: 200.0,
            y: 40.0,
            width: 61.0,
            height: 61.0,
        },
        Rect {
            x: 200.0,
            y: 40.0,
            width: 61.0,
            height: 61.0,
        },
    );
    let btn_audience = lifeline_button("btn-lifeline-audience");
    btn_audience.set_child(Some(&icon_audience));
    // Like the call button: an icon with its meaning in the tooltip.
    btn_audience.set_tooltip_text(Some("Ask the audience"));
    btn_audience.update_property(&[gtk::accessible::Property::Label("Ask the audience")]);
    place(
        board,
        layout,
        &btn_audience,
        Rect {
            x: 320.0,
            y: 40.0,
            width: 61.0,
            height: 61.0,
        },
        Rect {
            x: 320.0,
            y: 40.0,
            width: 61.0,
            height: 61.0,
        },
    );

    // Walk away: stop before answering the current question and keep
    // the prize of the last correct answer. A small icon button in
    // the window's top right corner, 15 design px off both edges,
    // its meaning spelled out by the tooltip.
    let icon_walk_away = gtk::Image::from_icon_name("system-log-out-symbolic");
    icon_walk_away.set_pixel_size(18);
    let btn_walk_away = lifeline_button("btn-lifeline-walk-away");
    btn_walk_away.set_child(Some(&icon_walk_away));
    btn_walk_away.set_tooltip_text(Some("Walk Away"));
    btn_walk_away.update_property(&[gtk::accessible::Property::Label("Walk Away")]);
    place(
        board,
        layout,
        &btn_walk_away,
        Rect {
            x: 1257.0,
            y: 15.0,
            width: 26.0,
            height: 26.0,
        },
        Rect {
            x: 1257.0,
            y: 15.0,
            width: 26.0,
            height: 26.0,
        },
    );

    // The answer clock sits in the top strip between Walk Away and
    // the money counter, centered on the gap. The strip is free in
    // the portrait design too, so one rect covers both layouts.
    let timer = Timer::new();
    let timer_window = window.downgrade();
    timer.set_timeout_handler(move || {
        if let Some(window) = timer_window.upgrade() {
            window.on_timeout();
        }
    });
    // The low (red) state plays the time warning and stops it when
    // the clock leaves the red.
    let low_window = window.downgrade();
    timer.set_low_handler(move |low| {
        if let Some(window) = low_window.upgrade() {
            let sound = &window.widgets().timeout_warning_sound;
            if low {
                sound.play();
            } else {
                sound.stop();
            }
        }
    });
    place(
        board,
        layout,
        timer.widget(),
        Rect {
            x: 607.0,
            y: 28.0,
            width: 84.0,
            height: 84.0,
        },
        Rect {
            x: 607.0,
            y: 28.0,
            width: 84.0,
            height: 84.0,
        },
    );

    let lbl_question = gtk::Label::new(None);
    lbl_question.set_justify(gtk::Justification::Center);
    lbl_question.set_wrap(true);
    lbl_question.add_css_class("question");
    // The question spans the answer section's width (42..1032 in
    // the landscape design; the portrait rect already matches its
    // answers), so the board reads as one column of content. In
    // the portrait layout the question sits directly above the
    // answer section, like the landscape board: its bottom edge
    // is 16 design px above the first answer row.
    place_question(
        board,
        layout,
        &lbl_question,
        Rect {
            x: 42.0,
            y: 414.0,
            width: 990.0,
            height: 90.0,
        },
        Rect {
            x: 60.0,
            y: 914.0,
            width: 950.0,
            height: 240.0,
        },
    );

    let (answer_buttons, answer_labels, letter_labels) = build_answer_buttons(board, layout);

    BoardPieces {
        icon_call,
        icon_audience,
        icon_walk_away,
        lbl_money,
        ladder,
        lbl_ladder,
        btn_fifty_fifty,
        btn_call,
        btn_audience,
        lbl_question,
        answer_buttons,
        answer_labels,
        letter_labels,
        lbl_lifeline_answer,
        btn_walk_away,
        timer,
    }
}

/// Place `widget` on the board with its design rectangle in each
/// layout: the landscape coordinates and the portrait coordinates
/// used when the board is taller than wide. Both scale with the
/// board.
fn place(
    board: &gtk::Box,
    layout: &BoardLayout,
    widget: &impl IsA<gtk::Widget>,
    landscape: Rect,
    portrait: Rect,
) {
    layout.add(board, widget, (landscape, portrait));
}

/// Like `place`, but the widget keeps the design bottom when the
/// board is taller than the design.
fn place_bottom(
    board: &gtk::Box,
    layout: &BoardLayout,
    widget: &impl IsA<gtk::Widget>,
    landscape: Rect,
    portrait: Rect,
) {
    layout.add_bottom(board, widget, (landscape, portrait));
}

/// Like `place`, but the widget is the question: it grows
/// vertically from its design bottom edge so its text always
/// fits, and its top edge anchors the lifeline answer.
fn place_question(
    board: &gtk::Box,
    layout: &BoardLayout,
    widget: &impl IsA<gtk::Widget>,
    landscape: Rect,
    portrait: Rect,
) {
    layout.add_question(board, widget, (landscape, portrait));
}

/// Like `place`, but the widget anchors `gap` design px above the
/// question's top edge, so a growing question pushes it up
/// instead of covering it.
fn place_above_question(
    board: &gtk::Box,
    layout: &BoardLayout,
    widget: &impl IsA<gtk::Widget>,
    landscape: Rect,
    portrait: Rect,
    gap: f64,
) {
    layout.add_above_question(board, widget, (landscape, portrait), gap);
}

/// Like `place`, but the widget grows over the extra vertical
/// space when the board is taller than the design.
fn place_stretch(
    board: &gtk::Box,
    layout: &BoardLayout,
    widget: &impl IsA<gtk::Widget>,
    landscape: Rect,
    portrait: Rect,
) {
    layout.add_stretch(board, widget, (landscape, portrait));
}

fn build_answer_buttons(
    board: &gtk::Box,
    layout: &BoardLayout,
) -> ([gtk::Button; 4], [gtk::Label; 4], [gtk::Label; 4]) {
    const CLASSES: [&str; 4] = [
        "btn-answer-a",
        "btn-answer-b",
        "btn-answer-c",
        "btn-answer-d",
    ];
    // Landscape: a compact 2x2 block under the question. Portrait:
    // the same 2x2 grid but much taller, filling the bottom of a
    // tall window.
    // The portrait rows end at y 1360, in line with the bottom of
    // the ladder (110 + 1250).
    const RECTS: [DesignRects; 4] = [
        (
            Rect {
                x: 42.0,
                y: 520.0,
                width: 480.0,
                height: 60.0,
            },
            Rect {
                x: 60.0,
                y: 1170.0,
                width: 470.0,
                height: 90.0,
            },
        ),
        (
            Rect {
                x: 552.0,
                y: 520.0,
                width: 480.0,
                height: 60.0,
            },
            Rect {
                x: 540.0,
                y: 1170.0,
                width: 470.0,
                height: 90.0,
            },
        ),
        (
            Rect {
                x: 42.0,
                y: 592.0,
                width: 480.0,
                height: 60.0,
            },
            Rect {
                x: 60.0,
                y: 1270.0,
                width: 470.0,
                height: 90.0,
            },
        ),
        (
            Rect {
                x: 552.0,
                y: 592.0,
                width: 480.0,
                height: 60.0,
            },
            Rect {
                x: 540.0,
                y: 1270.0,
                width: 470.0,
                height: 90.0,
            },
        ),
    ];

    let labels: [gtk::Label; 4] = std::array::from_fn(|_| {
        let label = gtk::Label::new(None);
        label.set_halign(gtk::Align::Start);
        label
    });
    // The letter badges show the bare letter; `apply_letter_style`
    // switches them to the portrait sizing when the board becomes
    // taller than wide.
    let letters: [gtk::Label; 4] = std::array::from_fn(|index| {
        let letter = gtk::Label::new(Some(&format!("{}", answer_letter(index))));
        letter.add_css_class("answer-letter");
        letter
    });
    let buttons: [gtk::Button; 4] = std::array::from_fn(|index| {
        // The button shows the answer letter followed by the
        // answer text.
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_halign(gtk::Align::Start);
        row.append(&letters[index]);
        row.append(&labels[index]);

        let button = gtk::Button::new();
        button.set_child(Some(&row));
        button.add_css_class("btn-answer");
        button.add_css_class(CLASSES[index]);
        // The answers keep the design bottom when the board is
        // taller than the design.
        place_bottom(board, layout, &button, RECTS[index].0, RECTS[index].1);
        button
    });

    (buttons, labels, letters)
}

fn lifeline_button(class: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("btn-lifeline");
    button.add_css_class(class);
    button
}

fn lifeline_icon(file: &str) -> gtk::Image {
    let image = gtk::Image::from_resource(&format!("{RESOURCE_BASE}/img/{file}"));
    image.set_pixel_size(34);
    image
}
