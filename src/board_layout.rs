//! The board's custom layout manager: places the children at design
//! coordinates scaled to the board's allocation.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use std::cell::RefCell;

use crate::widgets::Widgets;

/// A child with its design rectangle, placed at design coordinates
/// scaled to the board's allocation. The flag marks children that grow
/// vertically to fit their text (the question, the win message and the
/// lifeline answer).
pub(crate) type PlacedChild = (glib::WeakRef<gtk::Widget>, (f64, f64, f64, f64), bool);

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct BoardLayout {
        pub children: RefCell<Vec<PlacedChild>>,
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
            let scale_x = width as f64 / Widgets::DESIGN_WIDTH;
            let scale_y = height as f64 / Widgets::DESIGN_HEIGHT;
            for (child, (x, y, w, h), grow) in self.children.borrow().iter() {
                if let Some(child) = child.upgrade() {
                    let alloc_w = (w * scale_x) as i32;
                    let alloc_h = (h * scale_y) as i32;
                    let (alloc_y, alloc_h) = if *grow {
                        // Grow upward from the design bottom edge so the
                        // text always fits inside the box.
                        let (_, natural_h, _, _) =
                            child.measure(gtk::Orientation::Vertical, alloc_w);
                        let height = natural_h.max(alloc_h);
                        (((y + h) * scale_y) as i32 - height, height)
                    } else {
                        ((y * scale_y) as i32, alloc_h)
                    };
                    let allocation =
                        gtk::Allocation::new((x * scale_x) as i32, alloc_y, alloc_w, alloc_h);
                    child.size_allocate(&allocation, -1);
                }
            }
        }

        /// The board always measures at the design size. Its children
        /// are placed by fractions and scale with the allocation, so
        /// their natural sizes (which grow with the scaled fonts) must
        /// not feed back into the window's size negotiation — that
        /// would make the window resize itself whenever the fonts are
        /// rescaled or the question changes, zooming forever.
        fn measure(
            &self,
            _widget: &gtk::Widget,
            orientation: gtk::Orientation,
            _for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let size = if orientation == gtk::Orientation::Horizontal {
                Widgets::DESIGN_WIDTH
            } else {
                Widgets::DESIGN_HEIGHT
            } as i32;
            (size, size, -1, -1)
        }
    }
}

// The board's layout manager: places the children at design
// coordinates scaled to the board, and always measures at the design
// size, so scaled text cannot feed back into the window's size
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

    /// Place `widget` on the board at `(x, y, width, height)` in design
    /// coordinates, scaled proportionally with the board.
    pub fn add(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        (x, y, width, height): (f64, f64, f64, f64),
    ) {
        self.add_internal(board, widget, (x, y, width, height), false);
    }

    /// Like `add`, but the child grows vertically from its design
    /// bottom edge so long text fits inside the box.
    pub fn add_growing(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        (x, y, width, height): (f64, f64, f64, f64),
    ) {
        self.add_internal(board, widget, (x, y, width, height), true);
    }

    fn add_internal(
        &self,
        board: &impl IsA<gtk::Widget>,
        widget: &impl IsA<gtk::Widget>,
        rect: (f64, f64, f64, f64),
        grow: bool,
    ) {
        widget.set_parent(board);
        let widget: gtk::Widget = widget.clone().upcast();
        self.imp()
            .children
            .borrow_mut()
            .push((widget.downgrade(), rect, grow));
    }
}
