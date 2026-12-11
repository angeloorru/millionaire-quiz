//! The answer clock: a gold ring that drains with the countdown and
//! the seconds left in the middle. The clock advances on frame ticks,
//! so it only runs while the board is on screen: suspending the game
//! (How to Play) freezes it, and `pause`/`resume` park the remaining
//! time across the suspension. A long gap between ticks (a minimized
//! window stops its frame clock) shifts the deadline by the gap, so
//! the freeze a hidden board shows is real, not just painted.
//!
//! The tick callback is attached while a countdown runs and removed
//! when it stops, so an idle board does not keep its frame clock
//! ticking.

use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The gold ring color, the palette's `#e8c34a`.
const GOLD: (f64, f64, f64) = (232.0 / 255.0, 195.0 / 255.0, 74.0 / 255.0);
/// The ring color in the last third of the countdown, the palette's
/// `#c43a3a`.
const RED: (f64, f64, f64) = (196.0 / 255.0, 58.0 / 255.0, 58.0 / 255.0);
/// The translucent navy disc behind the seconds number: the studio
/// background is busy, and the disc keeps the number readable.
const DISC: (f64, f64, f64, f64) = (11.0 / 255.0, 19.0 / 255.0, 48.0 / 255.0, 0.7);
/// The fraction of the countdown left that switches to the low (red,
/// pulsing) state.
const LOW_FRACTION: f64 = 1.0 / 3.0;
/// A gap between ticks longer than this means the frame clock was
/// paused (a minimized or hidden window): the deadline is shifted by
/// the gap, so the countdown freezes instead of silently running out.
const SUSPEND_GAP: Duration = Duration::from_millis(500);

/// The countdown state shared between the tick callback and the draw
/// function.
type SharedState = Rc<RefCell<State>>;
/// The callback fired when the countdown hits zero.
type TimeoutHandler = Box<dyn Fn() + 'static>;
/// The callback fired when the countdown enters (`true`) or leaves
/// (`false`) the low red state.
type LowHandler = Box<dyn Fn(bool) + 'static>;
/// The per-frame tick callback: `Fn` (not `FnMut`), because
/// `add_tick_callback` requires it and the body only mutates through
/// `RefCell`/`Rc`.
type TickCallback = dyn Fn(&gtk::DrawingArea, &gtk::gdk::FrameClock) -> glib::ControlFlow + 'static;

/// The mutable countdown state, shared between the tick callback and
/// the draw function.
#[derive(Default)]
struct State {
    /// Whether a countdown is active (the widget is visible then).
    running: bool,
    /// The countdown length in seconds.
    duration: f64,
    /// The instant the countdown ends, while it runs.
    deadline: Option<Instant>,
    /// The time left when the game was suspended: the clock does not
    /// advance while the board is hidden (see `pause`/`resume`).
    paused_remaining: Option<Duration>,
    /// When the last tick ran: drives the suspension-gap shift (see
    /// `SUSPEND_GAP`). `None` until the first tick of a countdown.
    last_tick: Option<Instant>,
    /// The seconds shown on the label, updated on whole-second
    /// changes.
    shown: u64,
    /// Whether the label wears the low-time style.
    low_shown: bool,
    /// Whether the label wears the dim half of the low-time pulse.
    low_dim_shown: bool,
}

/// The answer clock: the ring widget and its countdown state. The
/// countdown only advances on frame ticks, so a hidden board (the How
/// to Play page, a minimized window) freezes it; `pause`/`resume`
/// shift the deadline so the displayed time survives a suspension.
pub struct Timer {
    widget: gtk::Overlay,
    label: gtk::Label,
    /// The drawing area the tick attaches to, kept so `start` and
    /// `stop` can attach and remove the tick callback.
    area: gtk::DrawingArea,
    state: SharedState,
    /// The callback fired when the countdown hits zero, set once at
    /// build time.
    timeout_handler: Rc<RefCell<Option<TimeoutHandler>>>,
    /// The callback fired when the countdown enters or leaves the
    /// low red state, set once at build time.
    low_handler: Rc<RefCell<Option<LowHandler>>>,
    /// The tick callback, attached in `start` and removed in `stop`,
    /// so the frame clock only ticks while a countdown runs. An `Rc`
    /// so `start` can hand GTK an owning clone: the callback must be
    /// `'static`.
    tick_callback: Rc<TickCallback>,
    /// The registered tick, `Some` while the countdown runs. Shared
    /// with the tick callback itself, which clears it when the
    /// countdown hits zero and the callback removes itself.
    tick: Rc<RefCell<Option<gtk::TickCallbackId>>>,
}

impl Timer {
    pub(crate) fn new() -> Self {
        let label = gtk::Label::new(None);
        label.add_css_class("timer-label");
        label.set_halign(gtk::Align::Center);
        label.set_valign(gtk::Align::Center);

        let area = gtk::DrawingArea::new();
        area.set_can_target(false);
        area.set_hexpand(true);
        area.set_vexpand(true);

        let widget = gtk::Overlay::new();
        // The drawing area is the main child and the label the
        // overlay: the label paints on top, so the disc behind the
        // number never tints it.
        widget.set_child(Some(&area));
        widget.add_overlay(&label);
        widget.set_visible(false);
        // The countdown's meaning, for assistive technology: the
        // label itself carries the seconds.
        widget.update_property(&[gtk::accessible::Property::Description(
            "Time remaining to answer the question",
        )]);

        let state: SharedState = Rc::new(RefCell::new(State::default()));
        let timeout_handler: Rc<RefCell<Option<TimeoutHandler>>> = Rc::new(RefCell::new(None));
        let low_handler: Rc<RefCell<Option<LowHandler>>> = Rc::new(RefCell::new(None));

        let draw_state = state.clone();
        area.set_draw_func(move |_, cr, width, height| {
            let state = draw_state.borrow();
            draw_ring(&state, cr, width, height);
        });

        let tick_state = state.clone();
        let tick_label = label.clone();
        let tick_widget = widget.downgrade();
        let tick_handler = timeout_handler.clone();
        let tick_low_handler = low_handler.clone();
        let tick_slot = Rc::new(RefCell::new(None));
        let tick_slot_for_callback = tick_slot.clone();
        let tick_callback: Rc<TickCallback> = Rc::new(move |area, _clock| {
            let mut state = tick_state.borrow_mut();
            // Suspended: the board is off screen and the deadline is
            // parked (see `pause`).
            if !state.running || state.paused_remaining.is_some() {
                return glib::ControlFlow::Continue;
            }
            let now = Instant::now();
            // A long gap between ticks means the frame clock was
            // paused (a minimized or hidden window): shift the
            // deadline by the gap, so the freeze the board shows is
            // real instead of silently running the clock out.
            if let (Some(last_tick), Some(deadline)) = (state.last_tick, state.deadline.as_mut()) {
                let gap = now.saturating_duration_since(last_tick);
                if gap > SUSPEND_GAP {
                    *deadline += gap;
                }
            }
            state.last_tick = Some(now);
            let Some(deadline) = state.deadline else {
                return glib::ControlFlow::Continue;
            };
            let remaining = deadline.saturating_duration_since(now);
            if remaining.is_zero() {
                // The clock hit zero: hide it and fire the timeout
                // once.
                state.running = false;
                state.deadline = None;
                state.paused_remaining = None;
                state.last_tick = None;
                drop(state);
                if let Some(widget) = tick_widget.upgrade() {
                    widget.set_visible(false);
                }
                if let Some(handler) = tick_handler.borrow().as_ref() {
                    handler();
                }
                // The countdown is over: the callback removes itself
                // (Break unregisters it) and forgets its id, so a
                // later `stop` never removes a dead callback.
                *tick_slot_for_callback.borrow_mut() = None;
                return glib::ControlFlow::Break;
            }
            let seconds = remaining.as_secs_f64().ceil() as u64;
            if seconds != state.shown {
                state.shown = seconds;
                tick_label.set_text(&seconds.to_string());
            }
            let low = remaining.as_secs_f64() < state.duration * LOW_FRACTION;
            let mut low_fired: Option<bool> = None;
            if low != state.low_shown {
                state.low_shown = low;
                state.low_dim_shown = false;
                if low {
                    tick_label.add_css_class("timer-label-low");
                } else {
                    tick_label.remove_css_class("timer-label-low");
                    tick_label.remove_css_class("timer-label-low-dim");
                }
                low_fired = Some(low);
            }
            // The pulse: alternate two red shades every half second.
            // Driven by the tick, so the animation follows the
            // countdown and the shades are plain CSS colors.
            if low {
                let dim = (remaining.as_secs_f64() * 2.0).fract() >= 0.5;
                if dim != state.low_dim_shown {
                    state.low_dim_shown = dim;
                    if dim {
                        tick_label.add_css_class("timer-label-low-dim");
                    } else {
                        tick_label.remove_css_class("timer-label-low-dim");
                    }
                }
            }
            drop(state);
            // The low callback fires after the state is released: the
            // handler plays and stops sounds and must not run under
            // the countdown borrow.
            if let (Some(low), Some(handler)) = (low_fired, tick_low_handler.borrow().as_ref()) {
                handler(low);
            }
            // Invalidate the drawing area itself: its render node is
            // cached and only re-runs the draw function when the area
            // is damaged, so invalidating the overlay would keep
            // showing the stale ring.
            area.queue_draw();
            glib::ControlFlow::Continue
        });

        Self {
            widget,
            label,
            area,
            state,
            timeout_handler,
            low_handler,
            tick_callback,
            tick: tick_slot,
        }
    }

    /// The board child to place: the overlay with the ring and the
    /// seconds label. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn widget(&self) -> &gtk::Overlay {
        &self.widget
    }

    /// The seconds label. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn label(&self) -> &gtk::Label {
        &self.label
    }

    /// Set the callback fired when the countdown hits zero.
    pub(crate) fn set_timeout_handler(&self, handler: impl Fn() + 'static) {
        *self.timeout_handler.borrow_mut() = Some(Box::new(handler));
    }

    /// Set the callback fired when the countdown enters or leaves
    /// the low red state.
    pub(crate) fn set_low_handler(&self, handler: impl Fn(bool) + 'static) {
        *self.low_handler.borrow_mut() = Some(Box::new(handler));
    }

    /// Fire the low callback, if one is set.
    fn fire_low(&self, low: bool) {
        if let Some(handler) = self.low_handler.borrow().as_ref() {
            handler(low);
        }
    }

    /// Start (or restart) a `seconds` countdown and show the clock.
    /// Public (doc-hidden) for the tests: the red-clock scenario
    /// restarts the game's clock at a shorter duration so the red
    /// state arrives without waiting out the full 15 seconds.
    #[doc(hidden)]
    pub fn start(&self, seconds: u64) {
        let mut state = self.state.borrow_mut();
        state.running = true;
        state.duration = seconds as f64;
        state.deadline = Some(Instant::now() + Duration::from_secs(seconds));
        state.paused_remaining = None;
        state.last_tick = None;
        state.shown = seconds;
        let was_low = state.low_shown;
        state.low_shown = false;
        state.low_dim_shown = false;
        self.label.set_text(&seconds.to_string());
        self.label.remove_css_class("timer-label-low");
        self.label.remove_css_class("timer-label-low-dim");
        self.widget.set_visible(true);
        self.widget.queue_draw();
        drop(state);
        // A restart while red (a lifeline resets the clock) leaves
        // the red state and its warning behind.
        if was_low {
            self.fire_low(false);
        }
        // The tick is attached for the countdown's lifetime only, so
        // an idle board does not keep its frame clock ticking.
        if self.tick.borrow().is_none() {
            let callback = self.tick_callback.clone();
            let tick = self
                .area
                .add_tick_callback(move |area, clock| callback(area, clock));
            *self.tick.borrow_mut() = Some(tick);
        }
    }

    /// Stop the countdown and hide the clock.
    pub(crate) fn stop(&self) {
        let mut state = self.state.borrow_mut();
        state.running = false;
        state.deadline = None;
        state.paused_remaining = None;
        state.last_tick = None;
        let was_low = state.low_shown;
        state.low_shown = false;
        state.low_dim_shown = false;
        self.widget.set_visible(false);
        drop(state);
        // Stopping while red (an answer, a walk-away, the timeout)
        // silences the warning.
        if was_low {
            self.fire_low(false);
        }
        // No countdown, no ticking: the frame clock can idle.
        if let Some(tick) = self.tick.borrow_mut().take() {
            tick.remove();
        }
    }

    /// Restart the running countdown at its full length: using a
    /// lifeline resets the clock. A no-op when no countdown runs.
    /// The untimed final five.
    pub(crate) fn restart(&self) {
        let seconds = {
            let state = self.state.borrow();
            state.running.then_some(state.duration as u64)
        };
        if let Some(seconds) = seconds {
            self.start(seconds);
        }
    }

    /// Freeze the countdown while the game is suspended: the
    /// remaining time is parked and restored by `resume`. A clock
    /// that is already parked keeps its first parking: the How to
    /// Play page and the Settings panel can both pause it, and the
    /// first one owns the parked time.
    pub(crate) fn pause(&self) {
        let mut state = self.state.borrow_mut();
        if !state.running || state.paused_remaining.is_some() {
            return;
        }
        state.paused_remaining = state
            .deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now()));
        state.last_tick = None;
        let was_low = state.low_shown;
        drop(state);
        // A suspended game freezes the clock: the warning pauses with
        // it and resumes on Continue.
        if was_low {
            self.fire_low(false);
        }
    }

    /// Resume a suspended countdown from its parked remaining time.
    /// A no-op when the clock was not paused.
    pub(crate) fn resume(&self) {
        let mut state = self.state.borrow_mut();
        let mut was_low = false;
        if state.running
            && let Some(remaining) = state.paused_remaining.take()
        {
            state.deadline = Some(Instant::now() + remaining);
            state.last_tick = None;
            was_low = state.low_shown;
        }
        drop(state);
        // Back from the suspension: a still-red clock resumes its
        // warning.
        if was_low {
            self.fire_low(true);
        }
    }

    /// Whether a countdown is active. Public (doc-hidden) for the
    /// tests.
    #[doc(hidden)]
    pub fn running(&self) -> bool {
        self.state.borrow().running
    }

    /// Whether the clock is in the low (red) last third. Public
    /// (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn low(&self) -> bool {
        self.state.borrow().low_shown
    }

    /// The time left, when a countdown is active. Public (doc-hidden)
    /// for the tests.
    #[doc(hidden)]
    pub fn remaining(&self) -> Option<Duration> {
        let state = self.state.borrow();
        if let Some(remaining) = state.paused_remaining {
            return Some(remaining);
        }
        state
            .deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now()))
    }
}

/// Paint the ring: a dim gold track with the remaining time as a gold
/// arc from the top, red in the last third of the countdown.
fn draw_ring(state: &State, cr: &gtk::cairo::Context, width: i32, height: i32) {
    let (width, height) = (width as f64, height as f64);
    let line = (width.min(height) * 0.09).max(2.0);
    let (cx, cy) = (width / 2.0, height / 2.0);
    let radius = width.min(height) / 2.0 - line / 2.0 - 1.0;

    // The disc behind the number, before the track stroke.
    cr.set_source_rgba(DISC.0, DISC.1, DISC.2, DISC.3);
    cr.arc(cx, cy, radius, 0.0, 2.0 * std::f64::consts::PI);
    let _ = cr.fill();

    let (r, g, b) = GOLD;
    cr.set_source_rgba(r, g, b, 0.35);
    cr.set_line_width(line);
    let _ = cr.stroke();

    let Some(deadline) = state.deadline else {
        return;
    };
    let fraction = (deadline
        .saturating_duration_since(Instant::now())
        .as_secs_f64()
        / state.duration)
        .clamp(0.0, 1.0);
    if fraction <= 0.0 {
        return;
    }
    let (r, g, b) = if fraction < LOW_FRACTION { RED } else { GOLD };
    cr.set_source_rgb(r, g, b);
    cr.arc(
        cx,
        cy,
        radius,
        -std::f64::consts::FRAC_PI_2,
        -std::f64::consts::FRAC_PI_2 + fraction * 2.0 * std::f64::consts::PI,
    );
    let _ = cr.stroke();
}
