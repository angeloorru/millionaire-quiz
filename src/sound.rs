//! One-shot game sounds, loaded from the GResource bundle compiled in by
//! `build.rs`.

use gtk::prelude::*;
use std::cell::RefCell;

use crate::RESOURCE_BASE;

/// A one-shot sound. Each play builds a fresh `gtk::MediaFile`: replaying
/// an ended `MediaStream` loses audio (the GStreamer sink does not
/// restart properly after EOS), so a stream is never reused.
pub(crate) struct Sound {
    stream: RefCell<gtk::MediaFile>,
    /// The resource path of the sound file, under `RESOURCE_BASE`.
    path: &'static str,
}

impl Sound {
    pub(crate) fn new(path: &'static str) -> Self {
        Self {
            stream: RefCell::new(gtk::MediaFile::new()),
            path,
        }
    }

    /// Play the sound from the start.
    pub(crate) fn play(&self) {
        let mut stream = self.stream.borrow_mut();
        *stream = gtk::MediaFile::for_resource(&format!("{RESOURCE_BASE}/{}", self.path));
        stream.play();
    }

    /// The current stream. The tests use the identity to pin that each
    /// play builds a fresh one.
    pub(crate) fn stream(&self) -> gtk::MediaFile {
        self.stream.borrow().clone()
    }
}
