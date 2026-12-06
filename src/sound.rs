//! Game sounds, loaded from the GResource bundle compiled in by
//! `build.rs`.

use gtk::prelude::*;
use std::cell::{Cell, RefCell};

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
    /// Muted by the window menu's music toggle: applies to the
    /// current stream and to every fresh one, so a restart cannot
    /// unmute.
    muted: Cell<bool>,
}

impl Sound {
    /// A one-shot sound at full volume.
    pub(crate) fn new(path: &'static str) -> Self {
        Self {
            stream: RefCell::new(gtk::MediaFile::new()),
            path,
            volume: if silent() { 0.0 } else { 1.0 },
            looping: false,
            muted: Cell::new(false),
        }
    }

    /// A looping background track, quieter than the one-shot sounds.
    pub(crate) fn music(path: &'static str) -> Self {
        Self {
            stream: RefCell::new(gtk::MediaFile::new()),
            path,
            volume: if silent() { 0.0 } else { 0.5 },
            looping: true,
            muted: Cell::new(false),
        }
    }

    /// Play the sound from the start. A muted sound stays silent: the
    /// stream is not started at all, so nothing is decoded behind the
    /// mute.
    pub(crate) fn play(&self) {
        let mut stream = self.stream.borrow_mut();
        *stream = gtk::MediaFile::for_resource(&format!("{RESOURCE_BASE}/{}", self.path));
        stream.set_volume(self.volume);
        stream.set_loop(self.looping);
        if !self.muted.get() {
            stream.play();
        }
    }

    /// Mute or unmute. Muting stops the stream entirely — the track
    /// is not decoded at zero volume, and the audio device is left to
    /// the other sounds. Unmuting resumes only the looping background
    /// track; a one-shot sound stays silent until its next play (a
    /// stale click must not fire on unmute).
    pub(crate) fn set_muted(&self, muted: bool) {
        self.muted.set(muted);
        let stream = self.stream.borrow();
        if muted {
            stream.set_playing(false);
        } else {
            stream.set_volume(self.volume);
            if self.looping {
                stream.play();
            }
        }
    }

    /// Whether the sound is muted. The tests use this to pin the
    /// menu toggle (the test run is silent, so a volume check could
    /// not tell muted and unmuted apart).
    pub(crate) fn is_muted(&self) -> bool {
        self.muted.get()
    }

    /// The current stream. The tests use the identity to pin that each
    /// play builds a fresh one.
    pub(crate) fn stream(&self) -> gtk::MediaFile {
        self.stream.borrow().clone()
    }
}
