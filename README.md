<!--suppress HtmlDeprecatedAttribute -->
<div align="center">
    <img src="data/icons/hicolor/scalable/apps/whoWantsToBeAMillionaire.svg" width="100px" alt="Who Wants To Be a Millionaire" />
</div>

# Who Wants To Be a Millionaire

A simple version of the popular quiz game, written in **Rust** with
**gtk-rs** and **libadwaita**.

There are 10 hardcoded questions in a fixed order, no time limit, and
three lifelines: 50/50, phone a friend and ask the audience.

The game sports a dark navy "game show" look drawn entirely in GTK CSS:
glossy answer bars with hexagon letter badges, a gold prize ladder on the
right and a studio-glow background. The layout is responsive: it
redistributes and scales (text included) with the window, up to full
screen.

GTK 4 is the latest GTK stable version. It renders natively through the
Wayland backend when running in a Wayland session, and X11 is deprecated
since GTK 4.18; so this project is Wayland-first by default.

## Dependencies

A Rust toolchain plus GTK 4 and libadwaita development files (already
installed on most GNOME desktops). Building also requires
`glib-compile-resources`, which comes with the GTK development packages
(`glib2` on Arch Linux, `libglib2.0-dev-bin` on Debian/Ubuntu).

## Build and run

```sh
cargo build --release
```
```sh
cargo run
```

`cargo build --release` writes the optimized binary to
`target/release/who-wants-to-be-a-millionaire`; 

`cargo run` builds and
launches the game (debug build).

The stylesheet and images are compiled into the binary, so the game can
be launched from any working directory.

## Tests and checks

Run everything — the gameplay integration tests take ~10s because they
wait out the game's real timers, and the responsive-layout tests present
a real window (it briefly appears on screen; use `xvfb-run -a cargo test`
for a headless run):

`cargo test`

Run a single suite at a time:

`cargo test --test gameplay`

`cargo test --test questions`

Check formatting:

```sh
cargo fmt --check
```

Lint, with warnings as errors:

```sh
cargo clippy --all-targets -- -D warnings
```

Coverage report → `target/llvm-cov/html/index.html` (needs
`cargo-llvm-cov` and the `llvm-tools-preview` rustup component):

```sh
cargo llvm-cov --html
```

CI runs formatting, clippy, the tests and a ≥ 90% line-coverage floor on
every push and pull request — see `.github/workflows/ci.yml`.

## Structure

- `src/lib.rs` — the game as a library (public API used by the binary and the tests)
- `src/main.rs` — thin binary: dark color scheme, stylesheet, quit action
- `src/window.rs` — the window UI (built in code) and all gameplay logic
- `src/questions.rs` — the hardcoded questions
- `build.rs` — compiles `data/resources.gresource.xml` into the GResource bundle embedded in the binary
- `tests/` — integration tests that drive the game through its public API (`cargo test`)
- `data/resources/` — source assets compiled into the binary: the stylesheet, the generated studio background, the letter badges and the lifeline icons (Kenney CC0 — see `img/KENNEY-CREDITS.txt`)
- `data/` — desktop file, appdata and icons for packaging
- `translations/` — gettext scaffolding (currently empty)

## Screenshot

![Screenshot](screenshot.png)