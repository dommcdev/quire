# krilla

[krilla](https://github.com/LaurenzV/krilla) 0.8.2 as published on crates.io, with its licenses (MIT or Apache-2.0) and notices added from its repository, and [`krilla.patch`](krilla.patch) applied (125 lines).

**The patch** lets a caller write finished text, for PDFs with the same numbers as Word's:

- `Glyph::placed` gives a glyph's `TJ` number and the run's `Tc`. Such runs start at a plain PDF position, and krilla calculates nothing.
- `PageSettings::with_rgb_group` makes the page a transparency group, as in every PDF from Word. Renderers mix the edges of letters slightly differently inside one.
- `Font::new_with_widths` replaces the widths in `/Widths`. Ordinary runs in that font take them into account and stay where they were.

Whatever uses none of these is written as before.

**To update:** replace `krilla/` with the new release, keep the licenses, run `git apply vendor/krilla.patch` and `cargo test -p quire-pdf`. If krilla ever offers this itself, delete this folder and its line in the root `Cargo.toml`.
