<!--suppress HtmlDeprecatedAttribute -->
<div align="center">
    <img src="data/resources/img/logo.svg" width="100px" alt="Millionaire Quiz" />
</div>

# Millionaire Quiz

<div align="center">
    <!-- The Flathub badge once the app is published there:
    <a href="https://flathub.org/apps/io.github.angeloorru.millionaire-quiz">
        <img src="https://dl.flathub.org/assets/badges/flathub-badge-en.svg"
             width="240px" alt="Download on Flathub" />
    </a>-->
    <a href="https://github.com/angeloorru/millionaire-quiz/releases/latest">
        <img src="https://img.shields.io/badge/Download-Flatpak-4a90d9?style=for-the-badge&logo=flatpak&logoColor=white"
             alt="Download the Flatpak bundle" />
    </a>
    <a href="https://aso-soft.itch.io/millionaire-quiz">
        <img src="https://img.shields.io/badge/Play_on-itch.io-fa5c5c?style=for-the-badge&logo=itchdotio&logoColor=white"
             alt="Play Millionaire Quiz on itch.io" />
    </a>
</div>

Each GitHub release carries a ready-to-install Flatpak bundle and an
Arch Linux package, plus a `checksums.txt` with the SHA-256 hashes of
all attached files. Download the `.flatpak` file and install it with:

```sh
flatpak install --user millionaire-quiz-vX.Y.Z.flatpak
```

Uninstall it with:

```sh
flatpak uninstall --user io.github.angeloorru.millionaire-quiz
```

On Arch Linux (or derivatives such as CachyOS, etc), use the pacman package
instead. Every package is signed with the Millionaire Quiz signing key;
import it once (fingerprint `0E2552C8D856A601399B2CDF07A2C32144937ED2`):

```sh
curl -fsSL https://angeloorru.github.io/millionaire-quiz/signing-key.gpg | sudo pacman-key --add -

sudo pacman-key --lsign-key 0E2552C8D856A601399B2CDF07A2C32144937ED2
```

Then download the `.pkg.tar.zst` and its `.pkg.tar.zst.sig` from the
release page (keep the `.sig` next to the package) and install with:

```sh
sudo pacman -U millionaire-quiz-X.Y.Z-1-x86_64.pkg.tar.zst
```

Both files are only needed for the install itself, so they can be
deleted once it finishes.

For automatic updates, add this project's package repository to
`/etc/pacman.conf` instead:

```ini
[millionaire-quiz]
SigLevel = Required DatabaseRequired
Server = https://angeloorru.github.io/millionaire-quiz/x86_64/
```

Then `sudo pacman -Syu millionaire-quiz`. The repository and its
database signature are refreshed on every release, so a regular
`pacman -Syu` picks up new versions. It serves the latest release only;
older versions stay available on the releases page.

Remove the game, whichever install method was used, with:

```sh
sudo pacman -Rns millionaire-quiz
```

If the repository was added, remove its `[millionaire-quiz]` block from
`/etc/pacman.conf` as well. Removal keeps user data: the questions and
settings live in `~/.local/share/io.github.angeloorru.millionaire-quiz/`
and `~/.config/io.github.angeloorru.millionaire-quiz/`. For a complete
cleanup, delete those directories and drop the signing key from the
keyring. Only drop the key if you do not plan to reinstall: updates
verify signatures against it.

```sh
rm -rf ~/.local/share/io.github.angeloorru.millionaire-quiz ~/.config/io.github.angeloorru.millionaire-quiz

sudo pacman-key --delete 0E2552C8D856A601399B2CDF07A2C32144937ED2
```

Millionaire Quiz is a quiz game in the classic TV game show style:
climb the prize ladder from £100 to £1,000,000 by answering fifteen
multiple-choice questions, with three lifelines to fall back on and
the option to walk away with your winnings at any time. Written in
**Rust** with **gtk-rs** and **libadwaita**.

The game ships with 156 questions: 90 easy, 24 medium, 24 hard and 18
genius. Each game plays fifteen of them through a no-repeat cycle: six
full games before a question can repeat. Difficulty climbs with the
ladder: questions 1-4 are easy, 5-8 medium, 9-12 hard and 13-15
genius, shuffled within each band. Three lifelines: 50/50, phone a
friend and ask the audience. Questions are timed: 15 seconds each for
the first five, 30 for the next five, and the final five are untimed.
Using a lifeline restarts the clock, and running out of time counts as
a wrong answer. The prize ladder runs from £100 to £1,000,000, with
safe havens at £1,000 and £32,000: a wrong answer ends the game and
pays the highest haven you cleared (£0 before the first one). You can
also walk away before answering and keep the prize of your last
correct answer. Prizes are shown in the currency picked on the welcome
screen (£, € or $; `$` until you pick one). See
[Currency](#currency). Load your own questions on any topic, stored
privately and offline, or turn the game into a study tool: revise for
an exam, practice a language, or drill a school topic. See
[Custom questions](#custom-questions).

The game sports a dark navy "game show" look drawn entirely in GTK CSS:
glossy answer bars with hexagon letter badges, a gold prize ladder on the
right and a studio-glow background. The layout is responsive: it
redistributes and scales (text included) with the window, up to full
screen.

A burger menu (top right) offers How to Play, Statistics, Settings,
Project repository, About and Quit. How to Play shows the rules without
ending a running game: Continue returns to it exactly where it was
left. The Settings panel carries three switches: the start screen's
music, the in-game music and the click/lifeline sounds (effects); the
button clicks (Start, Play Again, currency, Import questions) follow
the effects switch. Each choice is saved on change and restored at the
next launch, so a muted start stays quiet from the first moment.
Quitting is Ctrl+Q, the burger menu's Quit or closing the window.

Everything is reachable with the keyboard: Tab and the arrow keys move
between the controls, and Space or Enter activates them. A new question
focuses the first answer, so you can play without touching the mouse,
and the end screens focus Play Again.

The game renders natively through GTK 4's Wayland backend in a Wayland
session; X11 is deprecated since GTK 4.18, so this project is
Wayland-first by default.

## Dependencies

A Rust toolchain plus GTK 4 (≥ 4.10, for the file dialog) and
libadwaita development files (already installed on most GNOME
desktops). Building also requires `glib-compile-resources`, which comes
with the GTK development packages (`glib2` on Arch Linux,
`libglib2.0-dev-bin` on Debian/Ubuntu).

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

**Custom questions let you play with your own question bank on any
topic you choose: the file is stored on your machine and never
uploaded, so questions stay private and offline. That also turns the
game into a study tool: revise for an exam, practice a language, or
drill a school topic.**

The recommended way to get your own questions into the game is the
**Import questions** button on the welcome screen, next to the
currency selector: it opens a picker (through the Flatpak portal, so
it works sandboxed), validates the chosen file and reports the result
right on the start screen. A valid file shows a green "Custom questions
loaded" line, is copied into the data directory below, and the next
game plays it. If the file uses characters this system has no fonts
for, the line turns amber and names the scripts instead; the import
still succeeds, but those characters would show as empty boxes. An
invalid file never touches your existing one and the game lists what
is wrong (two errors at a time, plus how many more). The button is
disabled while a game runs.

The bundled 156-question bank is also attached to every GitHub release
as `questions.toml`, for those who want the file to edit or reuse.

You can also place the file directly, which is what the button does
for you. The game reads `questions.toml` from its data directory:

- native install: `~/.local/share/io.github.angeloorru.millionaire-quiz/questions.toml`
- flatpak: `~/.var/app/io.github.angeloorru.millionaire-quiz/data/questions.toml`

A file placed by hand that is invalid is ignored with a console
warning and the built-in questions play instead. Use the import
button for on-screen feedback about what is wrong. And edit the file
in your data directory, not the `data/resources/questions.toml` in
this repository (or inside the install directory), which is compiled
into the binary and only used when no user file exists.

```toml
[[questions]]
question = "Which of these colours is a ripe banana most likely to be?"
answers = ["Yellow", "Blue", "Purple", "Orange"]
correct_answer = "A"
level = "easy"
lifeline_fifty_fifty_hide = ["B", "C"]
lifeline_call_answer = "I've never seen a blue or purple banana, so I'd say yellow."
lifeline_audience_answer = "The audience has voted: A: 96% B: 1% C: 1% D: 2%"

[[questions]]
question = "How many legs does a spider have?"
answers = ["Six", "Eight", "Ten", "Twelve"]
correct_answer = "B"
level = "easy"
lifeline_fifty_fifty_hide = ["A", "C"]
lifeline_call_answer = "I've never counted them myself, but eight sounds about right."
lifeline_audience_answer = "The audience has voted: A: 3% B: 94% C: 2% D: 1%"
```

Add one `[[questions]]` block per question, like above. The rules:

- `question` is at most 406 characters (about seven lines on the board)
- every question must have distinct text: a game draws a random
  sample of the set, and the same text twice could ask the same
  question twice in one game
- `answers` must list exactly four texts (A, B, C, D), each at most
  38 characters; the answer buttons do not wrap, and longer texts
  would not fit
- `correct_answer` must be one of `A`–`D`; a lower-case letter is
  accepted and treated as the same answer
- `lifeline_fifty_fifty_hide` must hold two distinct letters (upper or
  lower case), neither of them the correct answer
- there is no prize to write: the game assigns the prize ladder
  itself. Question 1 is always worth £100, question 15
  £1,000,000, with safe havens at questions 5 and 10
- `milestone = true` is ignored: the havens are the ladder's fixed
  positions (questions 5 and 10 of a full game)
- `level` is **optional**, one of `easy`, `medium`, `hard` or `genius`;
  case and surrounding spaces do not matter (`Easy`, `EASY` and
  ` easy ` all work). Questions of any intended difficulty load
  fine without it. A question with no `level` is unlevelled, and a
  file with no `level` anywhere ignores difficulty entirely: all its
  questions mix into every game in random order, drawn through one
  no-repeat cycle that keeps consecutive games from repeating
  questions, whatever difficulty the author had in mind. No per-tier
  statistics are recorded for such a file. A file where any question
  carries a level plays the difficulty ladder instead: questions 1-4
  come from the easy questions, 5-8 from the medium, 9-12 from the
  hard and 13-15 from the genius, each band shuffled. When a band
  runs out of its own questions, unlevelled questions fill the gap,
  then the band repeats itself. Any other value is rejected with a
  `question N:` error
- the lifeline texts are at most 120 characters; they are plain
  strings. The game wraps them itself, so no line breaks are needed
- `lifeline_audience_answer` writes a header plus four numbered
  entries, e.g. `A: 96% B: 1% C: 1% D: 2%` (the letters may be
  lower case), all on one line. The game shows one entry per line
  with upper-case letters; `\n` still renders as a line break if you
  prefer to write it that way

Custom files are written with the standard Latin alphabet in mind:
the length limits above are calibrated for Latin glyphs, so answers
in wider scripts (CJK, Farsi) may clip at the maximum length. The
game itself renders whatever the system has fonts for, and the import
button warns when the file's scripts are not covered.

A game plays up to 15 questions, drawn through a no-repeat cycle: a
question plays again only after most of the bank has been seen, so
with the full 156-question bank six consecutive games are disjoint.
Play Again keeps the cycle, so questions stay unique across games.
Each difficulty band keeps its own cycle: when a band's questions run
out, it starts a new cycle on its own while the others carry on. The
cycle is saved to `play-history.toml` in the data directory, so it
also survives quitting and restarting the game; importing a new file
starts a fresh cycle. The money ladder is the game's constant:
question 1 is worth £100, question 15 £1,000,000, with safe havens at
questions 5 and 10. Files with fewer questions play in full, worth the
ladder's bottom rungs (a two-question file plays for £100 then £200,
for example); a levelled small file plays in difficulty order, easy
first. A file that is missing or invalid is ignored with a warning,
and the game falls back to the built-in questions. The game always
starts, it just plays the built-in set instead. The warning is printed
to the console the game was launched from (invisible when launched
from a desktop entry; check the How to Play entry in the burger menu
for the rules the game applies).

## Statistics

The burger menu's Statistics entry opens your record: games played,
win rate, current and best streaks, the best ladder position reached,
correct answers, and how often each lifeline was used. A game that
ends by timeout or walk-away still counts as played. Answers on
levelled questions also feed a "By difficulty" breakdown: the correct
and total count per tier (easy, medium, hard, genius); unlevelled
questions and timeouts add no tier entry. The numbers are saved next
to the play history, so they survive restarts, and Clear resets them
after a confirmation. Opening the page mid-game suspends the running
game like How to Play: Continue returns to it.

## Currency

The welcome screen has a small selector (£ / € / $) that picks the
currency every prize is shown in the ladder, the money counter, the
end screens and any currency symbol inside your questions, whichever of
the three the file uses. Only the symbols change; the numbers are shown
exactly as written, so £1,000 becomes €1,000 or $1,000, not a converted
amount. Symbols the game does not know (like ¥) are shown as written.

The choice is saved on selection and restored on the next launch; until
you pick one, the game shows `$`. The preference file:

- native install: `~/.config/io.github.angeloorru.millionaire-quiz/settings.toml`
- flatpak: `~/.var/app/io.github.angeloorru.millionaire-quiz/config/io.github.angeloorru.millionaire-quiz/settings.toml`

The file is written on the first selection (mode 0600) and stores the
currency as `GBP`, `EUR` or `USD` (the lowercase names and the symbols
themselves are also accepted). It also stores the sound switches:
`music = true` or `false` for the start screen, `game_music` for the
in-game music, and `effects` for the click and lifeline sounds. A file
without those keys starts with the start-screen music on, the in-game
music off and the effects on. A missing or invalid file falls back to
`$` with a warning and the same sound defaults, and a selection that
cannot be saved still applies for the running game.

## Tests and checks

Runs everything. The gameplay scenarios are split by area into six
suites; together they take about half a minute because they wait out
the game's real timers, and the responsive-layout tests present a real
window (it briefly appears on screen; use `xvfb-run -a cargo test` for a
headless run):

`cargo test`

The gameplay tests play the game's sounds and are muted by setting
`MILLIONAIRE_QUIZ_SILENT=1` themselves. Set that variable yourself to
run the game with the audio silenced. The audio-behaviour assertions
(the checks that sounds actually play) only run when
`MILLIONAIRE_QUIZ_TEST_AUDIO=1` is set, on a machine with audio; CI
never sets it and stays silent.

Run a single suite at a time (the gameplay scenarios are split by area):

`cargo test --test gameplay_flow`

`cargo test --test gameplay_sounds`

`cargo test --test gameplay_stats`

`cargo test --test gameplay_timer`

`cargo test --test gameplay_layout`

`cargo test --test gameplay_animations`

`cargo test --test styling`

`cargo test --test questions`

`cargo test --test user_questions`

`cargo test --test localisation`

`cargo test --test import`

`cargo test --test non_latin`

`cargo run --example non_latin_board_probe`: Plays a max-length question per script (CJK, Arabic, Farsi,
accented Latin), prints whether the answer labels are clipped and the
question box fits, and lists which scripts this machine has fonts for.
Needs the system fonts, so it stays out of CI and the default run.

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
every push and pull request. See `.github/workflows/ci.yml`.

## Structure

- `src/lib.rs`: the game as a library (public API used by the binary and the tests)
- `src/main.rs`: thin binary that runs the library
- `src/window.rs`: the game window and the public API (widgets, game flow, layout and sounds are re-exported from here)
- `src/widgets/`: the UI, built in code: the `Widgets` aggregate, the build orchestration and the signal wiring in `mod.rs`, the board pieces in `board.rs`, the welcome page in `welcome.rs`, the end screens in `end_screen.rs`, the statistics page in `stats.rs`, the settings panel in `settings_panel.rs`, the confetti in `confetti.rs` and the scaled style generation in `styles.rs`
- `src/game.rs`: the game state and flow (answers, verdicts, lifelines)
- `src/chain.rs`: the verdict chain's single pending timer source, with the cancel-safe `after` delays
- `src/transitions.rs`: the question transitions: the entrance, exit and verdict-flair classes and the timers that sequence them
- `src/board_layout.rs`: the custom layout manager that scales the board with the window
- `src/timer.rs`: the answer clock: a draining gold ring with the seconds left, frozen while the board is hidden or the game is suspended
- `src/sound.rs`: the game sounds: one-shot answer, lifeline and button-click effects, the looping music, and the panel mutes
- `src/stats.rs`: the persisted game statistics (games played and won, streaks, best ladder, lifeline counts), saved as TOML next to the play history
- `src/questions/`: the questions in `mod.rs` (the struct, the validation, the bank and the no-repeat draw), the cycle's persistence in `history.rs`, and the user file's reading, installing and font checks in `import.rs`; loaded from the user's data directory or the bundled TOML file compiled into the binary, with atomic installs and script checks against the system's fonts
- `src/settings.rs`: the persisted user settings: the display currency and the sound switches, in the XDG config directory with atomic private writes
- `build.rs`: compiles `data/resources.gresource.xml` into the GResource bundle embedded in the binary
- `tests/`: integration tests that drive the game through its public API (`cargo test`)
- `data/resources/`: source assets compiled into the binary: the stylesheet, the generated studio background, the letter badges, the app logo (`img/logo.svg`), the lifeline icons (Kenney CC0: see `img/KENNEY-CREDITS.txt`), the sounds and the packaged `questions.toml`
- `data/`: desktop file, metainfo and gschema for packaging; install `data/resources/img/logo.svg` as the `io.github.angeloorru.millionaire-quiz` hicolor icon
- `translations/`: gettext scaffolding (currently empty)

## Screenshot

![Screenshot](screenshot.png)