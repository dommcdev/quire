# How Word sets mixed text

## State and next steps

Next: check 31106–31110, then vertical changes, capitals, OpenType and East Asian and RTL lines.
Lab: `sweep/phase3-scripts/`. Synthetic DOCX, [reference environment](../reference-environment.md),
Letter, mode 15 unless noted. One dot is 0.12 pt. Compare PDF numbers within 0.006 pt.

## Questions

1. Do real bold and italic faces use their own advances and heights at every size? When missing, how does Word simulate them?
2. Do run joins, spaces and changes of size reset correction or change the baseline?
3. Which font slot and fallback draw accented letters, bullets, arrows and box drawing?
4. Do accented Latin, Greek and Cyrillic fit and kern like ASCII?
5. What changes for superscripts, subscripts, raised and lowered text, capitals and width scaling?
6. When does Word apply kerning and OpenType features?
7. How do Chinese and Japanese break, compress punctuation, make room for Latin and fit a line grid?
8. What sets the advances, order and starting edge of Arabic and Hebrew?

## Real styles · confirmed

Use the selected face's metrics, advances and hint exceptions in the [plain text model](word-text.md).
No extra width at an italic edge. `sty0`–`sty9`: 1,000/1,000 lines exact
(baseline, font size, text origin, `Tc`, `TJ` and paragraph mark origin).
All four styles of Arial, Times New Roman, Calibri, Aptos, Verdana, Cambria,
Georgia, Courier New, Arial Narrow and Palatino Linotype; every half point
from 8 through 16, then 18, 20, 22, 24, 26, 28, 32 and 36 pt. The checks use
Word's PDF font widths and operation boundaries to turn predicted dots into `TJ`.

## Simulated styles · confirmed on these faces

`sty10`–`sty16`, same sizes. For bold italic use bold if available (Garamond,
Tahoma, Agency FB), else italic (Calibri Light), else regular. For each missing
style:

- Slant the text matrix by `0.3333` in x per unit y. Keep advances. Tahoma
  italic and bold italic and Garamond bold italic: 75/75 lines exact.
- Embolden with PDF fill and stroke (`2 Tr`), line width **printed size / 35**
  (300/300 text and mark operations). Keep `/Widths`. Add **1/2048 em per
  character** to the layout advances, including spaces, before correction.
  Impact, Century and Calibri Light, bold and bold italic: all 150 mark origins
  exact; omitting the addition got 16. Arial Black (weight 900) gets neither
  the stroke nor the extra width.
- **Unknown:** the initial device advances for synthetic bold. Adding one dot
  to each hinted width gets only 98/150 `TJ` arrays. For height, keeping
  Century's 1-unit gap gives all baselines; removing it misses 14/25 per
  simulated style. Agency FB instead fits the gapless metrics from `phase2-fonts`
  for slanted runs. No general test yet for when the gap disappears.

Blind seed 31103 (all 17 families and four modes) got 480/480 baselines
and mark origins, 446/480 lines exact. All 34 errors were within `TJ`.

## Mixed text · confirmed

On a nonempty line ignore **spaces and the paragraph mark for height**.
Take the maximum ascent including gap and maximum descent **separately**
over the remaining text, then apply the usual line box and baseline rules.
For width keep every space in its own face and size. Correct across joins,
even within a word. A right-to-left run of punctuation alone in a
left-to-right paragraph (a full stop with `w:rtl`) does not stop the line
being placed on dots: in `indentation` its last line is placed as the
others are, where leaving the line unplaced put 38 of its letters off.

Blind seed 31101: 36 documents, 432 single-line paragraphs, 3–7 runs each
from the first eight families, 8–24 pt, marks of 8, 11 or 32 pt, modes
15/14/12/11. All 432 exact horizontally. Including space-only runs in height
gave 299 exact baselines; excluding them on replay gives 432. For instance,
in `mix31101-4` two 18 pt Arial spaces between 16 and 12 pt Georgia would
move the baseline down 18 dots and the next one down 21.
Fresh seed 31104 with the corrected rule: **480/480 exact**, including
every baseline, join and `TJ` in 40 documents across the four modes.

## Slots and substitution

`slots.py`: 235 isolated characters between Latin letters, 19 configurations.
**Confirmed for the examples** (regular faces, `en-US`, 6 pt, `szCs` 7 pt):

- Without a hint or with `hint="cs"` or `default`, ASCII takes `ascii`,
  as do א and ش. Accented Latin, Greek, Cyrillic, bullets, arrows, box
  drawing and other symbols take `hAnsi`. Han, kana, CJK punctuation and
  fullwidth forms take `eastAsia`. `hint="cs"` does **not** set `w:cs`.
- `w:cs` forces the complex font and size throughout. `w:rtl` does too,
  except ASCII 9 used the ASCII face at the complex size.
- `hint="eastAsia"` moves Greek, Cyrillic, the symbols and
  `¡¤§¨ª¯°±²´¶·¸º¼¿×÷` into `eastAsia`. With SimSun and `zh-CN` add
  `àáèéêìíòóùúü`; with SimSun and `en-US` those stayed in `hAnsi`.
  Extended Latin such as Ł went to `hAnsi` with MS Mincho and `ja-JP`,
  to SimSun or a substitute with SimSun and `zh-CN` or `en-US`.

**Confirmed coverage check:** in 2,585/2,585 trials with all four slots set
alike (eight core families plus Arial Narrow, Garamond, Impact), the named
face appeared exactly when its Unicode cmap had the character.

**Likely fallback by class**, only when absent:

| Examples | Substitution seen |
| --- | --- |
| ǐ, ș | Calibri for sans, Cambria for serif |
| ←↑→↓↔↕, ═║╔╬▀█░▒■▲►▼○ | Arial for sans, Times New Roman for serif |
| Ⅳ, ┼ | MS Gothic for sans, MS Mincho for serif |
| ↗↦⇒⇔∀∃∅∇∈⊕⌘①◆◇⟶ | Cambria Math |
| Ⓐ★☆☎☐☑☞☺♥♦♪✓✔✕✗✘➔➜ | Segoe UI Symbol |

For example, Calibri has `•`, `→` and `─`; `┼` goes to MS Gothic, `═` to Arial.
The choice for consecutive missing letters and other language settings is open.

Blind seed 31105 mixed the four slots and hints at random. 2,005/2,400
font names and sizes matched literally, 2,359 counting `MS-Mincho` as
`MS Mincho`. The misses included CJK forced into `cs`: with Arial or Tahoma
Word took MS Gothic, with Times New Roman it took MS Mincho.

## Accented Latin, Cyrillic and Greek · confirmed for simple letters

Use the same two widths as for ASCII. Unkerned: cmap and hinted widths.
Kerned: HarfBuzz with the script of the text and `kern` on, optional
ligatures off. Line fit uses the sum of nominal advances, trailing spaces
removed, within 2/1024 twip. Apply the normal correction to each line.

Blind seed 31102: 612 four-word paragraphs with the right indent set to
leave either the floor of the predicted width in twips or one more twip.
Eight core families, all styles, 8–16 pt. Exact PDF positions and advances
on 297/300 Latin lines, 293/295 Cyrillic, 304/304 Greek. All five misses
were kerned Cambria regular. It decomposed e.g. ë and й into a base and
mark. Enabling `ccmp` gets the glyph count but misses `TJ` on those lines.

## Chinese marks at the end of a line

Measured on 31 December 2026 in 400 lines of 20 to 22 letters (modes 11, 14 and 15, four fonts, five
languages), and 80 lines ending in two marks. Every line break is right in Quire; the space taken from a mark
is up to 5 dots off, since Word shares it out in steps before mode 15. Lines are only squeezed with `compressPunctuation` and a Chinese or Japanese
default font.

- **The language decides where a mark has its room, not the font** · *confirmed*. Text without one goes by
  the document's default, in a DOC `lidFE`.
    - **zh-TW, zh-HK:** 、。，．：； stand in the middle and give a quarter em before and after them.
    - **zh-CN:** 、。，．：；！ give half an em after them.
    - **Both:** brackets give half an em on their open side. ？ and ・ give nothing, nor ！ in zh-TW.
- **A line ending in a mark** · *confirmed*. It goes without the blank part after the mark: half an em, or a
  quarter for one in the middle. A mark that may hang (`overflowPunct`) is first squeezed in whole if there's
  room, and last hangs whole while the line is squeezed for the rest. In mode 15 the room before a mark in the
  middle counts too, in older ones only if the other marks' isn't enough.
- **Before mode 15** · *confirmed*. The first letter that doesn't fit has to be at least half inside the edge.
  That goes for opening marks, and for marks in the middle that can't hang. Right after a closing mark,
  these may be out by a whole em. A line aligned left that a mark hangs from is justified.
- **Open:** whether a closing mark that may hang is squeezed in whole in mode 15 too, Japanese marks at the
  end of a line, Korean.

## Empty font names

A `w:rFonts` slot naming `""` is no font at all: the inherited font stands. In
`font-name-is-empty` the runs and paragraph mark name `""` for ascii/hAnsi/cs over a
Normal style in Calibri, and Word prints Calibri (bold for the bold run); Quire took
Cambria. Unchecked: whitespace-only names (treated as empty), and empty names in
`.doc` font tables.
