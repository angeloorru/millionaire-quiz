<!--suppress HtmlDeprecatedAttribute -->
<div align="center">
    <img src="data/resources/img/logo.svg" width="100px" alt="Millionaire Quiz" />
</div>

# Millionaire Quiz

A simple version of the popular quiz game, written in **Rust** with
**gtk-rs** and **libadwaita**.

The game ships with 15 questions played in a fixed order, and three
lifelines: 50/50, phone a friend and ask the audience. The UK clock
format times the questions: 15 seconds for the first five, 30 for the
next five, and the final five are untimed. Using a lifeline restarts the
clock, and running out of time counts as a wrong answer. The prize
ladder follows the show, from £100 to £1,000,000, with safe havens at
£1,000 and £32,000: a wrong answer ends the game and pays the highest
haven you cleared (£0 before the first one). You can also walk away
before answering and keep the prize of your last correct answer. The
questions can be replaced with your own — see
[Custom questions](#custom-questions).

The game sports a dark navy "game show" look drawn entirely in GTK CSS:
glossy answer bars with hexagon letter badges, a gold prize ladder on the
right and a studio-glow background. The layout is responsive: it
redistributes and scales (text included) with the window, up to full
screen.

A burger menu (top right) offers How to Play, Music, Effects, About and
Quit. How to Play shows the rules without ending a running game:
Continue returns to it exactly where it was left. The Music and Effects
entries mute the background track and the click/lifeline sounds
independently; both apply only while a game runs.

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
`target/release/millionaire-quiz`.

`cargo run` builds and
launches the game (debug build).

The stylesheet, images, sounds and the packaged questions file are
compiled into the binary, so the game can be launched from any working
directory.

## Custom questions

To play your own questions, put a `questions.toml` in the game's user
data directory:

- native install: `~/.local/share/io.github.angeloorru.millionaire-quiz/questions.toml`
- flatpak: `~/.var/app/io.github.angeloorru.millionaire-quiz/data/questions.toml`

```toml
[[questions]]
question = "Which of these colours is a ripe banana most likely to be?"
answers = ["Yellow", "Blue", "Purple", "Orange"]
correct_answer = "A"
money_earned_if_answered = "£100"
lifeline_fifty_fifty_hide = ["B", "C"]
lifeline_call_answer = "I've never seen a blue or purple\n banana, so I'd say yellow."
lifeline_audience_answer = "The audience has voted:\nA: 96%\nB: 1%\nC: 1%\nD: 2%"

[[questions]]
question = "How many legs does a spider have?"
answers = ["Six", "Eight", "Ten", "Twelve"]
correct_answer = "B"
money_earned_if_answered = "£200"
lifeline_fifty_fifty_hide = ["A", "C"]
lifeline_call_answer = "I've never counted them myself,\n but eight sounds about right."
lifeline_audience_answer = "The audience has voted:\nA: 3%\nB: 94%\nC: 2%\nD: 1%"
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

A game plays up to 15 questions. The bundled bank has exactly 15, so
every game plays all of them in the listed difficulty order. Files with
more than 15 questions get a random pick of 15 on every new game (played
in file order, so a difficulty progression survives), and files with
fewer play in full. The money ladder, the prize and the win message
follow the set. A file that is missing or invalid is ignored with a
warning, and the game falls back to the built-in questions.

## Tests and checks

Run everything — the gameplay integration tests take ~20s because they
wait out the game's real timers, and the responsive-layout tests present
a real window (it briefly appears on screen; use `xvfb-run -a cargo test`
for a headless run):

`cargo test`

The gameplay tests play the game's sounds and are muted by setting
`MILLIONAIRE_QUIZ_SILENT=1` themselves. Set that variable yourself to
run the game with the audio silenced.

Run a single suite at a time:

`cargo test --test gameplay`

`cargo test --test questions`

`cargo test --test user_questions`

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
- `src/timer.rs` — the answer clock: a draining gold ring with the seconds left, frozen while the game is suspended
- `src/sound.rs` — the game sounds: one-shot answer and lifeline effects, the looping music, and the menu mutes
- `src/questions.rs` — the questions: loaded from the user's data directory or the bundled TOML file, with the embedded set as fallback
- `build.rs` — compiles `data/resources.gresource.xml` into the GResource bundle embedded in the binary
- `tests/` — integration tests that drive the game through its public API (`cargo test`)
- `data/resources/` — source assets compiled into the binary: the stylesheet, the generated studio background, the letter badges, the app logo (`img/logo.svg`), the lifeline icons (Kenney CC0 — see `img/KENNEY-CREDITS.txt`), the sounds and the packaged `questions.toml`
- `data/` — desktop file, appdata and gschema for packaging; install `data/resources/img/logo.svg` as the `millionaire-quiz` hicolor icon
- `translations/` — gettext scaffolding (currently empty)

## Screenshot

![Screenshot](screenshot.png)