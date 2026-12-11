//! The screen pages' layout: a layout manager whose minimum is zero,
//! like the board's.
//!
//! The pages scale to whatever the window gives them (the fonts,
//! paddings and logo follow the board's uniform scale), so their
//! content's minimum must not constrain the window: the welcome
//! panel's minimum content (the wrapping rules text, the logo, the
//! buttons) can exceed the design window height at narrow widths, and
//! a positive minimum would keep the window from shrinking and squeeze
//! the header bar. The natural size still comes from the content, so
//! the panel keeps its design sizing when space allows.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct ScalePageLayout;

    #[glib::object_subclass]
    impl ObjectSubclass for ScalePageLayout {
        const NAME: &'static str = "MillionaireQuizScalePageLayout";
        type Type = super::ScalePageLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for ScalePageLayout {}

    impl LayoutManagerImpl for ScalePageLayout {
        /// Minimum zero: the page scales to whatever the window gives
        /// it. The natural size comes from the child (the panel).
        fn measure(
            &self,
            widget: &gtk::Widget,
            orientation: gtk::Orientation,
            for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let natural = widget
                .first_child()
                .map(|child| child.measure(orientation, for_size).1)
                .unwrap_or(0);
            (0, natural, -1, -1)
        }

        /// Center the child at its natural size, shrunk to fit the
        /// page, like the box's centered alignment did.
        fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, baseline: i32) {
            let Some(child) = widget.first_child() else {
                return;
            };
            let (_, natural_w, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
            let (_, natural_h, _, _) = child.measure(gtk::Orientation::Vertical, -1);
            let child_w = natural_w.min(width);
            let child_h = natural_h.min(height);
            let allocation = gtk::Allocation::new(
                (width - child_w) / 2,
                (height - child_h) / 2,
                child_w,
                child_h,
            );
            child.size_allocate(&allocation, baseline);
        }
    }
}

glib::wrapper! {
    pub struct ScalePageLayout(ObjectSubclass<imp::ScalePageLayout>)
        @extends gtk::LayoutManager;
}

impl Default for ScalePageLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl ScalePageLayout {
    /// A layout manager whose minimum is zero, for the scale-to-fit
    /// screen pages.
    pub(crate) fn new() -> Self {
        glib::Object::builder().build()
    }
}
