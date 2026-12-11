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
    /// Whether the stream was prepared by `prepare` and is ready to
    /// play instantly.
    prepared: Cell<bool>,
    /// Whether the run is silent (`MILLIONAIRE_QUIZ_SILENT`, set by
    /// the tests). A silent run never builds a GStreamer pipeline:
    /// building one under CI's Xvfb (no audio device, software GL)
    /// can deadlock, and the tests never need playback - only the
    /// stream identity, the stored volume/loop properties and the
    /// mute flags.
    silent: bool,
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
            prepared: Cell::new(false),
            silent: silent(),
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
            prepared: Cell::new(false),
            silent: silent(),
        }
    }

    /// Build the stream ahead of the moment it must be audible: a
    /// `play` right after reuses it, cutting the media backend's
    /// startup latency. A silent run never builds a pipeline, so
    /// nothing happens there.
    pub(crate) fn prepare(&self) {
        if self.silent {
            return;
        }
        let stream = gtk::MediaFile::for_resource(&format!("{RESOURCE_BASE}/{}", self.path));
        stream.set_volume(self.volume);
        stream.set_loop(self.looping);
        *self.stream.borrow_mut() = stream;
        self.prepared.set(true);
    }

    /// Play the sound from the start. A muted sound stays silent: the
    /// stream is not started at all, so nothing is decoded behind the
    /// mute.
    pub(crate) fn play(&self) {
        let mut stream = self.stream.borrow_mut();
        if self.silent {
            // A silent run never assigns a file: no GStreamer pipeline
            // is ever built. Building one under CI's Xvfb (no audio
            // device, software GL) can deadlock nondeterministically,
            // and even setting volume or loop on an empty stream hits
            // the unprepared player (the media backend warns). The
            // tests only need the fresh stream identity and the
            // configured volume/loop - exposed through `Widgets`, not
            // through the stream.
            *stream = gtk::MediaFile::new();
            self.prepared.set(false);
            return;
        }
        // A prepared stream goes straight to playing; anything else
        // is rebuilt, so a replayed stream never restarts an ended
        // pipeline.
        if !self.prepared.get() {
            *stream = gtk::MediaFile::for_resource(&format!("{RESOURCE_BASE}/{}", self.path));
            stream.set_volume(self.volume);
            stream.set_loop(self.looping);
        }
        self.prepared.set(false);
        if !self.muted.get() {
            stream.play();
        }
    }

    /// Stop playback entirely: a fresh stream replaces the current
    /// one, so a later play starts clean and the tests can pin the
    /// stop by the stream identity in a silent run too.
    pub(crate) fn stop(&self) {
        *self.stream.borrow_mut() = gtk::MediaFile::new();
        self.prepared.set(false);
    }

    /// Mute or unmute. Muting stops the stream entirely - the track
    /// is not decoded at zero volume, and the audio device is left to
    /// the other sounds. Unmuting resumes only the looping background
    /// track; a one-shot sound stays silent until its next play (a
    /// stale click must not fire on unmute).
    pub(crate) fn set_muted(&self, muted: bool) {
        self.muted.set(muted);
        if self.silent {
            // No stream ever starts in a silent run: the flag is the
            // only state there is.
            return;
        }
        if muted {
            // A stream that never carried a file has no backend to
            // stop; touching it logs GStreamer criticals through the
            // unprepared player.
            if self.has_stream() {
                self.stream.borrow().set_playing(false);
            }
        } else if self.looping {
            // The looping track resumes. A stream that never carried
            // a file (a fresh window, a saved mute) gets a real
            // pipeline first: volume or play on an empty MediaFile
            // hits the unprepared backend and logs GStreamer
            // criticals.
            if !self.has_stream() {
                let stream =
                    gtk::MediaFile::for_resource(&format!("{RESOURCE_BASE}/{}", self.path));
                stream.set_volume(self.volume);
                stream.set_loop(self.looping);
                *self.stream.borrow_mut() = stream;
                self.prepared.set(false);
            }
            self.stream.borrow().play();
        }
    }

    /// Whether the current stream carries a real file. An empty
    /// `MediaFile` (freshly built, not yet played) has no backend to
    /// talk to: volume, play and stop on it log GStreamer criticals.
    /// The `prepared` flag cannot tell: `play` clears it the moment a
    /// stream starts, while the file stays.
    fn has_stream(&self) -> bool {
        self.stream.borrow().file().is_some()
    }

    /// Whether the sound is muted. The tests use this to pin the
    /// menu toggle (the test run is silent, so a volume check could
    /// not tell muted and unmuted apart).
    pub(crate) fn is_muted(&self) -> bool {
        self.muted.get()
    }

    /// The configured volume. The tests read the configuration
    /// directly: in a silent run the stream carries no properties.
    pub(crate) fn volume(&self) -> f64 {
        self.volume
    }

    /// Whether playback is configured to loop. Like `volume`, the
    /// tests read this from the `Sound` in a silent run.
    pub(crate) fn looping(&self) -> bool {
        self.looping
    }

    /// The current stream. The tests use the identity to pin that each
    /// play builds a fresh one.
    pub(crate) fn stream(&self) -> gtk::MediaFile {
        self.stream.borrow().clone()
    }
}
