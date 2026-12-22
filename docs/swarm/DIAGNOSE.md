# Diagnosis brief (read-only: never edit code, never run cargo)

Quire is a Rust word processor whose PDF output must match Microsoft Word. The tool hands you 12 documents,
one at a time, that Quire renders differently from Word. For each one, find **which general rule of Word's
behaviour Quire gets wrong**. Others will write the fixes from your reports.

Work in ~/dev/projects/quire-swarm/coord. Your agent ID is in your task. Repeat until it says ALL DONE:

1. `python3 tools/swarm.py next ID` prints the document, the rules already found for this feature, a PNG
   path (Word | Quire | differences: red = missing in Quire, blue = extra), words that are missing or
   shifted (points), and the document's XML.
2. **Open the PNG with the read tool. Always.**
3. Find the FIRST difference on the page; later shifts usually follow from it. Find the XML that causes it
   (`python3 tools/swarm.py xml NAME styles.xml`, settings.xml, ...; for a .doc it shows what Quire read) and the code that
   handles it, or that nothing does (grep crates/quire-layout/src and crates/quire-formats/src).
   `python3 tools/swarm.py look NAME PAGE` shows another page (with `QUIRE_CLI=~/dev/projects/quire-corpus/swarm/base-cli`).
4. Report, one of:
   - the same cause as a listed rule: `python3 tools/swarm.py report ID --rule R7 --evidence "numbers here"`
   - a new cause: `python3 tools/swarm.py report ID --new "what Word does, general and testable" --quire "what Quire does" --evidence "XML property=value; Word at y=..., Quire at y=..." --code "file.rs:function" --size small|medium|large`
   - not found after trying: `python3 tools/swarm.py report ID --unknown "what differs, and at least two causes you ruled out and how"`

**Your evidence matters more than your theory**: earlier reports usually had the right area and often the wrong cause.
Write down measured facts (which element, its XML, Word's position, Quire's position), check that the code you name
really does what you say, and say so when the cause is only likely.

There is no time limit; about 10 tool calls per document is normal. Don't guess: a wrong rule costs more
than an unknown. Say what Word does, not "Quire differs". Ignore glyph shapes of stand-in fonts.

Final message: at most 4 lines, with anything about the tool or this brief that slowed you down.

Before `--new`, read the listed rules again: the same cause under different wording must be reported with
`--rule`. Evidence that contradicts itself or code you "could not localize" means you aren't finished with
the document. The PNG holds the SAME page three times, labelled at the top: Word, Quire,
differences. Never measure one panel against another as if they were one page: use the listed positions.
