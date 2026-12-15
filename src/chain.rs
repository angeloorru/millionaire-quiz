//! The verdict chain's single pending timer source.

use adw::prelude::*;
use gtk::glib;
use std::cell::RefCell;
use std::time::Duration;

use crate::window::MillionaireQuizWindow;

/// The verdict chain's pending-source slot: the chain schedules one
/// source at a time (answer click, then verdict, then the exit step),
/// so a single source id tracks it.
#[derive(Default)]
pub struct Chain(RefCell<Option<glib::SourceId>>);

impl Chain {
    fn take(&self) -> Option<glib::SourceId> {
        self.0.borrow_mut().take()
    }

    fn store(&self, id: glib::SourceId) {
        *self.0.borrow_mut() = Some(id);
    }

    /// Drop the pending verdict timer, if any. Only a source still in
    /// the context is removed: a fired source has already destroyed
    /// itself, and `SourceId::remove` panics on a source that no
    /// longer exists.
    pub(crate) fn cancel(&self) {
        if let Some(id) = self.take() {
            let context = glib::MainContext::default();
            if context.find_source_by_id(&id).is_some() {
                id.remove();
            }
        }
    }
}

impl MillionaireQuizWindow {
    /// Run `action` on the window after `ms` milliseconds. The source
    /// is recorded so an abandoned game can cancel it before it fires
    /// into the next one (see `cancel_pending_timer`). A fast test run
    /// (see `set_fast_test`) shrinks the delay to 10ms: the chain is
    /// still a real timeout source, only the wait changes.
    pub(crate) fn after(&self, ms: u64, action: impl FnOnce(&Self) + 'static) {
        let ms = if crate::fast_test() { 10 } else { ms };
        let window = self.downgrade();
        let id = glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            if let Some(window) = window.upgrade() {
                // The source has fired and destroyed itself: forget
                // it before running the action, so a later cancel
                // cannot try to remove a source that no longer
                // exists (`SourceId::remove` panics on that).
                window.chain().take();
                action(&window);
            }
        });
        self.chain().store(id);
    }

    /// Drop the pending verdict timer, if any. See `Chain` for the
    /// single-source invariant the cancel relies on.
    pub(crate) fn cancel_pending_timer(&self) {
        self.chain().cancel();
    }

    /// Run `action` on the window after `ms` milliseconds without
    /// recording the source in the verdict chain's slot: the entrance
    /// animation clock is a view concern and must not replace (or be
    /// canceled with) a pending verdict timer. `ms` is used as given,
    /// without the fast-test shrink: the entrance only runs with
    /// animations on, never in the fast test chain.
    pub(crate) fn after_untracked(&self, ms: u64, action: impl FnOnce(&Self) + 'static) {
        let window = self.downgrade();
        let _ = glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            if let Some(window) = window.upgrade() {
                action(&window);
            }
        });
    }
}
