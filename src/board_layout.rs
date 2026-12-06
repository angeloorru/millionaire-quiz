//! The board's custom layout manager: places the children at design
//! coordinates scaled to the board's allocation.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::RefCell;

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

/// A child with its design rectangles, placed at design coordinates
/// scaled to the board's allocation. The flag marks children that grow
/// vertically to fit their text (the question, the win message and the
/// lifeline answer).
pub(crate) type PlacedChild = (glib::WeakRef<gtk::Widget>, DesignRects, bool);

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct BoardLayout {
        pub(crate) children: RefCell<Vec<PlacedChild>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BoardLayout {
        const NAME: &'static str = "MillionaireQuizBoardLayout";
        type Type = super::BoardLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for BoardLayout {}

    impl LayoutManagerImpl for BoardLayout {
        fn allocate(&self, _widget: &gtk::Widget, width: i32, height: i32, _baseline: i32) {
            // One uniform scale for both axes: scaling x and y
            // independently distorts the shapes when the window's
            // aspect ratio differs from the design (a window snapped
            // to half the screen is much taller than wide, turning
            // circles into eggs). The content keeps the active design
            // aspect ratio and is centered in the board; the board's
            // background still fills the window. A board taller than
            // wide switches to the portrait design, which rearranges
            // the pieces instead of letterboxing them.
            let portrait = Widgets::is_portrait(width as f64, height as f64);
            let scale = Widgets::uniform_scale(width as f64, height as f64, portrait);
            let content_w = (Widgets::DESIGN_WIDTH * scale).round() as i32;
            let content_h = (Widgets::design_height(portrait) * scale).round() as i32;
            let offset_x = (width - content_w) / 2;
            let offset_y = (height - content_h) / 2;
            for (child, (landscape, portrait_rect), grow) in self.children.borrow().iter() {
                if let Some(child) = child.upgrade() {
                    let rect = if portrait { *portrait_rect } else { *landscape };
                    let alloc_w = (rect.width * scale).round() as i32;
                    let alloc_h = (rect.height * scale).round() as i32;
                    let (alloc_y, alloc_h) = if *grow {
                        // Grow upward from the design bottom edge so the
                        // text always fits inside the box.
                        let (_, natural_h, _, _) =
                            child.measure(gtk::Orientation::Vertical, alloc_w);
                        let height = natural_h.max(alloc_h);
                        (
                            ((rect.y + rect.height) * scale).round() as i32 - height,
                            height,
                        )
                    } else {
                        ((rect.y * scale).round() as i32, alloc_h)
                    };
                    let allocation = gtk::Allocation::new(
                        offset_x + (rect.x * scale).round() as i32,
                        offset_y + alloc_y,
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

impl BoardLayout {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    /// Place `widget` on the board with its design rectangle in each
    /// layout (landscape and portrait), scaled proportionally with the
    /// board.
    pub fn add(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
    ) {
        self.add_internal(board, widget, rects, false);
    }

    /// Like `add`, but the child grows vertically from its design
    /// bottom edge so long text fits inside the box.
    pub fn add_growing(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
    ) {
        self.add_internal(board, widget, rects, true);
    }

    fn add_internal(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rects: DesignRects,
        grow: bool,
    ) {
        widget.set_parent(board);
        let widget: gtk::Widget = widget.clone().upcast();
        self.imp()
            .children
            .borrow_mut()
            .push((widget.downgrade(), rects, grow));
    }
}
