# Translations

This directory keeps the gettext translation scaffolding. It is
currently empty: `Languages` lists no languages and no `.po` files
exist, and the code does not call gettext yet.

(`Languages` is the traditional gettext `LINGUAS` file. If you ever
wire this into GNOME's gettext tooling, use the conventional
`LINGUAS` name.)

When translations are actually written, the workflow for this Rust
project is:

1. Add `gettext-rs` to `Cargo.toml` and initialize it at the start of
   `main()` (`setlocale`, `bindtextdomain`, `textdomain`).
2. Wrap user-visible strings with `gettextrs::gettext("...")`.
3. Extract them into a translation template:
   `xtr src/main.rs src/window.rs -o translations/who-wants-to-be-a-millionaire.pot`
4. Add each language code to `Languages` and create
   `translations/<lang>.po`.
5. Compile the catalogs with `msgfmt` and install them to
   `$PREFIX/share/locale`.
