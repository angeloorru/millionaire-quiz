//! The win celebration: confetti falling behind the won screen's
//! panel, animated on the frame clock while the won page is visible.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

/// How long the confetti falls before it stops itself, in seconds.
const DURATION: f64 = 9.0;
/// The fall acceleration, in design px per second squared.
const GRAVITY: f64 = 300.0;
/// The sideways sway amplitude (design px) and angular speed.
const SWAY_AMPLITUDE: f64 = 28.0;
const SWAY_SPEED: f64 = 2.2;
/// How many pieces fall at once.
const PIECE_COUNT: usize = 140;
/// A piece falls this far past the bottom (design px) before it
/// recycles to the top, keeping the confetti dense for the whole
/// duration.
const RECYCLE_MARGIN: f64 = 60.0;

/// The theme's celebration colours: the logo's golds, blues and
/// cream.
const COLORS: [gtk::gdk::RGBA; 6] = [
    gtk::gdk::RGBA::new(246.0 / 255.0, 211.0 / 255.0, 101.0 / 255.0, 1.0), // #f6d365
    gtk::gdk::RGBA::new(212.0 / 255.0, 160.0 / 255.0, 23.0 / 255.0, 1.0),  // #d4a017
    gtk::gdk::RGBA::new(1.0, 233.0 / 255.0, 168.0 / 255.0, 1.0),           // #ffe9a8
    gtk::gdk::RGBA::new(74.0 / 255.0, 163.0 / 255.0, 232.0 / 255.0, 1.0),  // #4aa3e8
    gtk::gdk::RGBA::new(184.0 / 255.0, 226.0 / 255.0, 1.0, 1.0),           // #b8e2ff
    gtk::gdk::RGBA::new(253.0 / 255.0, 246.0 / 255.0, 227.0 / 255.0, 1.0), // #fdf6e3
];

/// A confetti piece: position and rotation in design coordinates, so
/// the confetti scales with the window like the board.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    /// Horizontal position as a fraction of the widget width.
    x: f64,
    /// Vertical position in design px, from the top.
    y: f64,
    /// Fall speed in design px per second.
    speed: f64,
    /// The sway phase, so every piece sways its own way.
    sway_phase: f64,
    /// Rotation in radians.
    angle: f64,
    /// Rotation speed in radians per second.
    spin: f64,
    /// The piece's size in design px.
    size: f64,
    /// The colour index.
    color: usize,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Confetti {
        pub(crate) pieces: RefCell<Vec<Piece>>,
        /// Whether the confetti is falling.
        pub(crate) running: Cell<bool>,
        /// Seconds since the last start.
        pub(crate) elapsed: Cell<f64>,
        /// The frame clock time of the last tick, in µs.
        pub(crate) last_frame: Cell<Option<i64>>,
        /// The board scale the pieces were started for.
        pub(crate) scale: Cell<f64>,
        /// The active tick callback, removed when the confetti stops.
        pub(crate) tick: RefCell<Option<gtk::TickCallbackId>>,
        /// The deterministic pseudo-random state.
        pub(crate) rng: Cell<u32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Confetti {
        const NAME: &'static str = "MillionaireQuizConfetti";
        type Type = super::Confetti;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            // Decorative: the falling confetti carries no information,
            // so assistive technology is told to skip it. GTK 4 roles
            // are per-class (there is no per-instance role API), and
            // the class hook is where a custom widget declares them.
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for Confetti {}

    impl WidgetImpl for Confetti {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let scale = self.scale.get();
            if scale <= 0.0 {
                return;
            }
            let widget = self.obj();
            let width = widget.width() as f64;
            let elapsed = self.elapsed.get();
            for piece in self.pieces.borrow().iter() {
                // The sway rides on the elapsed time, not a per-piece
                // timer: one sin per draw, no state to advance.
                let sway = (elapsed * SWAY_SPEED + piece.sway_phase).sin() * SWAY_AMPLITUDE;
                let x = piece.x * width + sway * scale;
                let y = piece.y * scale;
                let size = (piece.size * scale).max(2.0);
                snapshot.save();
                snapshot.translate(&gtk::graphene::Point::new(x as f32, y as f32));
                snapshot.rotate(piece.angle as f32);
                snapshot.append_color(
                    &COLORS[piece.color],
                    &gtk::graphene::Rect::new(
                        (-size / 2.0) as f32,
                        (-size * 0.3) as f32,
                        size as f32,
                        (size * 0.6) as f32,
                    ),
                );
                snapshot.restore();
            }
        }
    }
}

// The confetti widget: drawn behind the won screen's panel, so it
// needs no size of its own - the overlay hands it the page.
glib::wrapper! {
    pub struct Confetti(ObjectSubclass<imp::Confetti>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for Confetti {
    fn default() -> Self {
        Self::new()
    }
}

/// A tiny linear congruential generator: deterministic, so the tests
/// see the same confetti every run.
fn next_random(state: &Cell<u32>) -> u32 {
    let next = state
        .get()
        .wrapping_mul(1_664_525)
        .wrapping_add(1_013_904_223);
    state.set(next);
    next
}

impl Confetti {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    /// Start the confetti, sized for the board scale `scale` (the
    /// uniform scale the board uses). A running confetti keeps
    /// falling; starting it again with the same scale is a no-op.
    pub(crate) fn start(&self, scale: f64) {
        let imp = self.imp();
        if imp.running.get() && (imp.scale.get() - scale).abs() < 0.01 {
            return;
        }
        imp.scale.set(scale);
        imp.elapsed.set(0.0);
        imp.last_frame.set(None);
        let mut pieces = imp.pieces.borrow_mut();
        pieces.clear();
        for _ in 0..PIECE_COUNT {
            // The fields initialize in order, so each call advances
            // the generator once, deterministically.
            pieces.push(Piece {
                x: next_random(&imp.rng) as f64 / u32::MAX as f64,
                y: -40.0 - next_random(&imp.rng) as f64 / u32::MAX as f64 * 200.0,
                speed: 120.0 + next_random(&imp.rng) as f64 / u32::MAX as f64 * 140.0,
                sway_phase: next_random(&imp.rng) as f64 / u32::MAX as f64 * std::f64::consts::TAU,
                angle: 0.0,
                spin: (next_random(&imp.rng) as f64 / u32::MAX as f64 - 0.5) * 10.0,
                size: 7.0 + next_random(&imp.rng) as f64 / u32::MAX as f64 * 6.0,
                color: next_random(&imp.rng) as usize % COLORS.len(),
            });
        }
        drop(pieces);
        imp.running.set(true);
        self.queue_draw();
        // One tick callback while the confetti runs; it removes itself
        // (Break) when the confetti is done.
        if imp.tick.borrow().is_none() {
            let tick = self.add_tick_callback(|widget, clock| {
                let imp = widget.imp();
                let now = clock.frame_time();
                let dt = match imp.last_frame.get() {
                    Some(last) => ((now - last) as f64 / 1_000_000.0).clamp(0.0, 0.05),
                    None => 0.0,
                };
                imp.last_frame.set(Some(now));
                let elapsed = imp.elapsed.get() + dt;
                imp.elapsed.set(elapsed);
                if elapsed >= DURATION {
                    imp.pieces.borrow_mut().clear();
                    imp.running.set(false);
                    // The callback returns Break and destroys itself:
                    // forget the id so a later stop cannot try to
                    // remove it.
                    *imp.tick.borrow_mut() = None;
                    widget.queue_draw();
                    return glib::ControlFlow::Break;
                }
                let height = widget.height() as f64 / imp.scale.get();
                for piece in imp.pieces.borrow_mut().iter_mut() {
                    piece.speed += GRAVITY * dt;
                    piece.y += piece.speed * dt;
                    piece.angle += piece.spin * dt;
                    if piece.y > height + RECYCLE_MARGIN {
                        piece.y = -40.0;
                        piece.speed = 120.0;
                        piece.x = next_random(&imp.rng) as f64 / u32::MAX as f64;
                    }
                }
                widget.queue_draw();
                glib::ControlFlow::Continue
            });
            *imp.tick.borrow_mut() = Some(tick);
        }
    }

    /// Stop the confetti and clear the pieces: a new game must not
    /// inherit the previous one's celebration.
    pub(crate) fn stop(&self) {
        let imp = self.imp();
        imp.running.set(false);
        imp.elapsed.set(0.0);
        imp.pieces.borrow_mut().clear();
        if let Some(tick) = imp.tick.borrow_mut().take() {
            tick.remove();
        }
        self.queue_draw();
    }

    /// Whether the confetti is falling. Public (doc-hidden) for the
    /// tests.
    #[doc(hidden)]
    pub fn running(&self) -> bool {
        self.imp().running.get()
    }

    /// The number of pieces in the air. Public (doc-hidden) for the
    /// tests.
    #[doc(hidden)]
    pub fn piece_count(&self) -> usize {
        self.imp().pieces.borrow().len()
    }
}
