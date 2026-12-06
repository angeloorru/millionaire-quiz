//! The board's custom layout manager: places the children at design
//! coordinates scaled to the board's allocation.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::{Cell, RefCell};

use crate::widgets::Widgets;

/// A design rectangle: the position and size of a board child in
/// design coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The design rectangle in each layout: landscape and portrait.
pub type DesignRects = (Rect, Rect);

/// How a board child uses the vertical space when the board differs
/// from the active design.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Vertical {
    /// Anchored to the design top: the extra space stays below.
    Top,
    /// Shifted down with the extra space: keeps the design bottom.
    Bottom,
    /// Grows over the extra space (the ladder).
    Stretch,
    /// The question: grows upward from its design bottom edge so long
    /// text fits, and its top edge anchors the lifeline answer.
    Question,
    /// The lifeline answer: grows upward, anchored `gap` design px
    /// above the question's top edge, so a growing question pushes it
    /// up instead of covering it.
    AboveQuestion { gap: f64 },
}

/// A child with its design rectangles, placed at design coordinates
/// scaled to the board's allocation (see `Vertical`).
pub(crate) type PlacedChild = (glib::WeakRef<gtk::Widget>, DesignRects, Vertical);

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct BoardLayout {
        pub(crate) children: RefCell<Vec<PlacedChild>>,
        /// The layout the last `decide` settled on: the sticky state
        /// the hysteresis swings around.
        pub(crate) portrait: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BoardLayout {
        const NAME: &'static str = "MillionaireQuizBoardLayout";
        type Type = super::BoardLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for BoardLayout {}

    impl BoardLayout {
        /// The sticky orientation decision (see the public `decide`):
        /// the previous layout sticks until the board is clearly the
        /// other shape, so a resize crossing the square boundary does
        /// not flip the design frame by frame.
        pub(crate) fn decide(&self, width: f64, height: f64) -> bool {
            let was_portrait = self.portrait.get();
            let portrait = if was_portrait {
                // Leave the portrait design only when the board is
                // clearly wider than tall.
                width <= height + SQUARE_MARGIN
            } else {
                height > width + SQUARE_MARGIN
            };
            self.portrait.set(portrait);
            portrait
        }
    }

    impl LayoutManagerImpl for BoardLayout {
        fn allocate(&self, _widget: &gtk::Widget, width: i32, height: i32, _baseline: i32) {
            // One uniform scale for both axes: scaling x and y
            // independently distorts the shapes when the window's
            // aspect ratio differs from the design (a window snapped
            // to half the screen is much taller than wide, turning
            // circles into eggs). The content keeps the active design
            // aspect ratio; the board's background still fills the
            // window. A board taller than wide switches to the
            // portrait design, which rearranges the pieces instead of
            // letterboxing them; the switch is sticky (see `decide`),
            // so a resize that crosses the square boundary does not
            // flip the design frame by frame.
            let portrait = self.decide(width as f64, height as f64);
            let scale = Widgets::uniform_scale(width as f64, height as f64, portrait);
            let content_w = (Widgets::DESIGN_WIDTH * scale).round() as i32;
            let content_h = (Widgets::design_height(portrait) * scale).round() as i32;
            // The vertical letterbox, when the board is taller than
            // the content: the extra space is distributed instead of
            // left as a band — top children anchor to the design top,
            // bottom children keep the design bottom, and stretch
            // children (the ladder) grow over it, so the sections
            // keep the show's arrangement at any height. The
            // horizontal letterbox stays centered: the ladder side
            // keeps the board balanced when the window is wider than
            // the design.
            let extra = height - content_h;
            let offset_x = (width - content_w) / 2;
            // The question's top edge, computed first: the lifeline
            // answer anchors to it, so a growing question pushes the
            // answer up instead of covering it.
            let question_top = self.children.borrow().iter().find_map(
                |(child, (landscape, portrait_rect), vertical)| {
                    if !matches!(vertical, Vertical::Question) {
                        return None;
                    }
                    let rect = if portrait { *portrait_rect } else { *landscape };
                    let child = child.upgrade()?;
                    let alloc_w = (rect.width * scale).round() as i32;
                    let alloc_h = (rect.height * scale).round() as i32;
                    let (_, natural_h, _, _) = child.measure(gtk::Orientation::Vertical, alloc_w);
                    let height = natural_h.max(alloc_h);
                    Some(((rect.y + rect.height) * scale).round() + extra as f64 - height as f64)
                },
            );
            for (child, (landscape, portrait_rect), vertical) in self.children.borrow().iter() {
                if let Some(child) = child.upgrade() {
                    let rect = if portrait { *portrait_rect } else { *landscape };
                    let alloc_w = (rect.width * scale).round() as i32;
                    let alloc_h = (rect.height * scale).round() as i32;
                    let (alloc_y, alloc_h) = match vertical {
                        Vertical::Top => ((rect.y * scale).round() as i32, alloc_h),
                        Vertical::Stretch => ((rect.y * scale).round() as i32, alloc_h + extra),
                        Vertical::Bottom => ((rect.y * scale).round() as i32 + extra, alloc_h),
                        Vertical::Question => {
                            // Grow upward from the design bottom edge
                            // (shifted by the extra), so the text
                            // always fits inside the box.
                            let (_, natural_h, _, _) =
                                child.measure(gtk::Orientation::Vertical, alloc_w);
                            let height = natural_h.max(alloc_h);
                            (
                                ((rect.y + rect.height) * scale).round() as i32 + extra - height,
                                height,
                            )
                        }
                        Vertical::AboveQuestion { gap } => {
                            // Grow upward, anchored `gap` design px
                            // above the question's top edge.
                            let (_, natural_h, _, _) =
                                child.measure(gtk::Orientation::Vertical, alloc_w);
                            let height = natural_h.max(alloc_h);
                            let bottom = question_top
                                .unwrap_or((rect.y + rect.height) * scale + extra as f64);
                            (
                                (bottom - gap * scale - height as f64).round() as i32,
                                height,
                            )
                        }
                    };
                    let allocation = gtk::Allocation::new(
                        offset_x + (rect.x * scale).round() as i32,
                        alloc_y,
                        alloc_w,
                        alloc_h,
                    );
                    child.size_allocate(&allocation, -1);
                }
            }
        }

        /// The board's natural size is the design size, so the window
        /// opens unscaled. Its children are placed by fractions and
        /// scale with the allocation, so their natural sizes (which
        /// grow with the scaled fonts) must not feed back into the
        /// window's size negotiation — that would make the window
        /// resize itself whenever the fonts are rescaled or the
        /// question changes, zooming forever.
        ///
        /// The minimum is zero, though: a snapped window is smaller
        /// than the design size, and a positive minimum would make the
        /// board overflow the window and clip the header bar's right
        /// edge. The children scale down to whatever the board gets.
        fn measure(
            &self,
            _widget: &gtk::Widget,
            orientation: gtk::Orientation,
            _for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let natural = if orientation == gtk::Orientation::Horizontal {
                Widgets::DESIGN_WIDTH
            } else {
                Widgets::DESIGN_HEIGHT
            } as i32;
            (0, natural, -1, -1)
        }
    }
}

// The board's layout manager: places the children at design
// coordinates scaled to the board, and measures at the design size,
// so scaled text cannot feed back into the window's size
// negotiation.
glib::wrapper! {
    pub struct BoardLayout(ObjectSubclass<imp::BoardLayout>)
        @extends gtk::LayoutManager;
}

impl Default for BoardLayout {
    fn default() -> Self {
        Self::new()
    }
}

/// A window must be this much taller than wide (or wider than tall)
/// before the board switches designs. Real snapped shapes are far
/// beyond it (half a monitor is ~1:2), so the margin only absorbs
/// near-square resizes.
const SQUARE_MARGIN: f64 = 80.0;

impl BoardLayout {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    /// The layout for a board of `width` x `height`: the portrait
    /// design when the board is clearly taller than wide. The decision
    /// is sticky around the square boundary — the previous layout
    /// sticks until the board is clearly the other shape — so dragging
    /// the window across the boundary does not flip the design back
    /// and forth frame by frame. Public (doc-hidden) for the tests.
    #[doc(hidden)]
    pub fn decide(&self, width: f64, height: f64) -> bool {
        self.imp().decide(width, height)
    }

    /// Place `widget` on the board with its design rectangle in each
    /// layout (landscape and portrait), scaled proportionally with the
    /// board and anchored to the design top.
    pub fn add(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
    ) {
        self.add_internal(board, widget, rects, Vertical::Top);
    }

    /// Like `add`, but the child keeps the design bottom when the
    /// board is taller than the design.
    pub fn add_bottom(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
    ) {
        self.add_internal(board, widget, rects, Vertical::Bottom);
    }

    /// Place the question: it grows upward from its design bottom
    /// edge so long text fits inside the box, and its top edge is the
    /// anchor the lifeline answer hangs from.
    pub fn add_question(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
    ) {
        self.add_internal(board, widget, rects, Vertical::Question);
    }

    /// Like `add_question`, but the child anchors `gap` design px
    /// above the question's top edge, so a growing question pushes it
    /// up instead of covering it.
    pub fn add_above_question(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
        gap: f64,
    ) {
        self.add_internal(board, widget, rects, Vertical::AboveQuestion { gap });
    }

    /// Like `add`, but the child grows over the extra vertical space
    /// when the board is taller than the design.
    pub fn add_stretch(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
    ) {
        self.add_internal(board, widget, rects, Vertical::Stretch);
    }

    fn add_internal(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
        vertical: Vertical,
    ) {
        widget.set_parent(board);
        let widget: gtk::Widget = widget.clone().upcast();
        self.imp()
            .children
            .borrow_mut()
            .push((widget.downgrade(), rects, vertical));
    }
}
