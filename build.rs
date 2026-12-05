//! Compile `data/resources.gresource.xml` into the GResource bundle that
//! `src/lib.rs` embeds with `gio::resources_register_include!`.
//!
//! The game loads its stylesheet and images from the bundle instead of
//! `data/resources/`, so it works from any working directory and inside
//! a sandbox.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    // The bundle is a build output: regenerate it when the manifest or any
    // asset it references changes. Cargo scans the directory.
    println!("cargo:rerun-if-changed=data/resources.gresource.xml");
    println!("cargo:rerun-if-changed=data/resources");

    let manifest_dir = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR for builds"),
    );
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR for builds"));

    // The XML's `style.css` and `img/...` entries resolve against the
    // sourcedir, not against the XML file, so point it at data/resources/.
    let status = Command::new("glib-compile-resources")
        .arg("--generate")
        .arg("--target")
        .arg(out_dir.join("resources.gresource"))
        .arg("--sourcedir")
        .arg(manifest_dir.join("data/resources"))
        .arg(manifest_dir.join("data/resources.gresource.xml"))
        .status()
        .unwrap_or_else(|error| {
            panic!(
                "could not run glib-compile-resources: {error}\n\
                 Install the GLib development tools (glib2 on Arch Linux, \
                 libglib2.0-dev-bin on Debian/Ubuntu) and try again"
            )
        });

    assert!(
        status.success(),
        "glib-compile-resources failed ({status}); see the error above"
    );
}
