//! Game sounds, loaded from the GResource bundle compiled in by
//! `build.rs`.

use gtk::prelude::*;
use std::cell::RefCell;

use crate::RESOURCE_BASE;

/// Whether the `MILLIONAIRE_QUIZ_SILENT` environment variable mutes the
/// game: the streams still play (the tests rely on that), but at zero
/// volume.
fn silent() -> bool {
    std::env::var_os("MILLIONAIRE_QUIZ_SILENT").is_some()
}

/// A game sound. Each play builds a fresh `gtk::MediaFile`: replaying an
/// ended `MediaStream` loses audio (the GStreamer sink does not restart
/// properly after EOS), so a stream is never reused.
pub(crate) struct Sound {
    stream: RefCell<gtk::MediaFile>,
    /// The resource path of the sound file, under `RESOURCE_BASE`.
    path: &'static str,
    /// The volume each fresh stream plays at, 0.0-1.0.
    volume: f64,
    /// Whether playback loops.
    looping: bool,
}

impl Sound {
    /// A one-shot sound at full volume.
    pub(crate) fn new(path: &'static str) -> Self {
        Self {
            stream: RefCell::new(gtk::MediaFile::new()),
            path,
            volume: if silent() { 0.0 } else { 1.0 },
            looping: false,
        }
    }

    /// A looping background track, quieter than the one-shot sounds.
    pub(crate) fn music(path: &'static str) -> Self {
        Self {
            stream: RefCell::new(gtk::MediaFile::new()),
            path,
            volume: if silent() { 0.0 } else { 0.5 },
            looping: true,
        }
    }

    /// Play the sound from the start.
    pub(crate) fn play(&self) {
        let mut stream = self.stream.borrow_mut();
        *stream = gtk::MediaFile::for_resource(&format!("{RESOURCE_BASE}/{}", self.path));
        stream.set_volume(self.volume);
        stream.set_loop(self.looping);
        stream.play();
    }

    /// The current stream. The tests use the identity to pin that each
    /// play builds a fresh one.
    pub(crate) fn stream(&self) -> gtk::MediaFile {
        self.stream.borrow().clone()
    }
}
