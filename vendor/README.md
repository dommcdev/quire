# krilla

[krilla](https://github.com/LaurenzV/krilla) 0.8.2 as published on crates.io, with its licenses (MIT or Apache-2.0) and notices added from its repository, and [`krilla.patch`](krilla.patch) applied.

**The patch** lets a caller write finished text, for PDFs with the same numbers as Word's:

- `Glyph::placed` gives a glyph's `TJ` number and the run's `Tc`. Such runs start at a plain PDF position, and krilla calculates nothing.
- `PageSettings::with_rgb_group` makes the page a transparency group, as in every PDF from Word. Renderers mix the edges of letters slightly differently inside one.
- `Font::new_with_widths` replaces the widths in `/Widths`. Ordinary runs in that font take them into account and stay where they were.
- `Image::from_jpeg_reencoded` and `Image::from_word_jpeg` run Quire's Word-exact JPEG re-encoding, cropping, and downsampling codecs on the same deferred workers as other image processing.
- `Image::from_word_lossless` encodes lossless, cropped, and downsampled rasters on those deferred workers with Word's colour spaces, `/Indexed` palettes, 1-bit greyscale, and 1-bit/8-bit soft masks.
- `Surface::push_space` writes a transform by itself instead of multiplying it into what follows, for Word's nested ones: readers round each product.
- A picture that can't be decoded stays blank instead of failing the whole document.

Whatever uses none of these is written as before.

**To update:** replace `krilla/` with the new release, keep the licenses, run `git apply vendor/krilla.patch` and `cargo test -p quire-pdf`. If krilla ever offers this itself, delete this folder and its line in the root `Cargo.toml`.

# parley_engine

[parley_engine](https://github.com/linebender/parley) 0.12.0 as published on crates.io (Apache-2.0 or MIT), with [`parley_engine.patch`](parley_engine.patch) applied (one line).

**The patch** follows rule L1 of the Unicode bidirectional algorithm: spaces, isolate initiators and closing isolates that end a paragraph take the paragraph's direction. The published crate has that line commented out. Without it, right-to-left text with isolates is laid out differently.

Rune used to ship this fix in its own copy, which Quire borrowed. It has no copy since December 2026.

**To update:** when `parley` moves to a new version, replace `parley_engine/`, run `git apply vendor/parley_engine.patch` and check that PDFs stay the same. If the published crate has the fix, delete this folder and its line in the root `Cargo.toml`.
