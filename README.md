<!--suppress HtmlDeprecatedAttribute -->
<div align="center">
    <img src="data/icons/hicolor/scalable/apps/whoWantsToBeAMillionaire.svg" width="100px" alt="Who Wants To Be a Millionaire" />
</div>

# Who Wants To Be a Millionaire

A simple version of the popular quiz game, written in **Rust** with
**gtk-rs** and **libadwaita**.

The game ships with 10 questions played in a fixed order, no time limit,
and three lifelines: 50/50, phone a friend and ask the audience. A
welcome screen opens each session, and a wrong answer ends the game,
paying the highest safe-haven prize you cleared. The questions can be
replaced with your own — see
[Custom questions](#custom-questions).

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

The stylesheet, images, sounds and the packaged questions file are
compiled into the binary, so the game can be launched from any working
directory.

## Custom questions

To play your own questions, put a `questions.toml` in the game's user
data directory:

- native install: `~/.local/share/io.github.angeloorru.whoWantsToBeAMillionaire/questions.toml`
- flatpak: `~/.var/app/io.github.angeloorru.whoWantsToBeAMillionaire/data/questions.toml`

```toml
[[questions]]
question = "Which of these names is not in the title of a Shakespeare play?"
answers = ["Hamlet", "Romeo", "Macbeth", "Darren"]
correct_answer = "D"
money_earned_if_answered = "£100,000"
lifeline_fifty_fifty_hide = ["A", "B"]
lifeline_call_answer = "I know that Hamlet and Romeo\n are but Darren looks like\n it could be the one that is not."
lifeline_audience_answer = "The audience has voted:\nA: 2%\nB: 7%\nC: 38%\nD: 53%"

[[questions]]
question = "What sort of animal is Walt Disney's Dumbo?"
answers = ["Deer", "Rabbit", "Elephant", "Donkey"]
correct_answer = "C"
money_earned_if_answered = "£200,000"
lifeline_fifty_fifty_hide = ["A", "D"]
lifeline_call_answer = "Dumbo was the Elephant,\n wasn't it?"
lifeline_audience_answer = "The audience has voted:\nA: 7%\nB: 3%\nC: 80%\nD: 10%"
```

Add one `[[questions]]` block per question, like above. The rules:

- `answers` must list exactly four texts (A, B, C, D)
- `correct_answer` must be one of `A`–`D`
- `lifeline_fifty_fifty_hide` must hold two distinct letters, neither of
  them the correct answer
- `money_earned_if_answered` must start with `£` — the game is not
  localised yet, so the prize is shown exactly as written
- `milestone = true` (optional) marks a safe haven: a wrong answer pays
  the highest cleared haven, £0 if none
- `\n` in the lifeline texts renders as a line break

A game plays 10 questions: files with more than 10 questions get a
random pick of 10 on every new game (played in file order, so a
difficulty progression survives), and files with fewer play in full.
The money ladder, the prize and the win message follow the set. A file
that is missing or invalid is ignored with a warning, and the game falls
back to the built-in questions.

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
- `src/main.rs` — thin binary that runs the library
- `src/window.rs` — the game window and the public API (widgets, game flow, layout and sounds are re-exported from here)
- `src/widgets.rs` — the UI, built in code
- `src/game.rs` — the game state and flow (answers, verdicts, lifelines)
- `src/board_layout.rs` — the custom layout manager that scales the board with the window
- `src/sound.rs` — one-shot answer and lifeline sounds
- `src/questions.rs` — the questions: loaded from the user's data directory or the bundled TOML file, with the embedded set as fallback
- `build.rs` — compiles `data/resources.gresource.xml` into the GResource bundle embedded in the binary
- `tests/` — integration tests that drive the game through its public API (`cargo test`)
- `data/resources/` — source assets compiled into the binary: the stylesheet, the generated studio background, the letter badges, the lifeline icons (Kenney CC0 — see `img/KENNEY-CREDITS.txt`), the sounds and the packaged `questions.toml`
- `data/` — desktop file, appdata and icons for packaging
- `translations/` — gettext scaffolding (currently empty)

## Screenshot

![Screenshot](screenshot.png)