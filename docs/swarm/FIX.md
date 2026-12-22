# Fix brief

Quire is a Rust word processor whose output must match Microsoft Word. You own one git worktree and fix one
Word rule at a time. Your agent ID and worktree are in your task. Work only inside that worktree.

Repeat until the tool says ALL DONE:

1. `python3 tools/swarm.py task ID` hands you one rule: what Word does, what Quire does, the documents it
   explains, and evidence. It also moves your worktree to the latest `swarm/main`. **The rule is a cheap model's
   guess**: it usually points at the right area, but the cause was wrong or too narrow about half the time. Check it
   against the documents, and against Word, before you build on it.
2. `python3 tools/swarm.py look NAME` on two of the documents, and open the PNG with the read tool
   (Word | Quire | red = missing in Quire, blue = extra). Read the code involved before editing.
3. If the exact behaviour is uncertain, ask Word instead of guessing. Make small probes that vary ONE property
   (`python3 ~/dev/projects/quire-corpus/mkdocx.py /tmp/ID/a.docx '<w:p>...</w:p>' [STYLES] [SETTINGS] [NUMBERING]`;
   `--help` lists options for headers, notes, columns and compatibility mode), put several values in one batch, then
   `python3 tools/swarm.py probe /tmp/ID/*.docx` renders them with real Word (10 s to 2 min, any number of files) and
   prints every word's position in Word and Quire's offset from it. The result is also saved as `a.word.pdf`.
4. Make the smallest general fix, in the style of the code around it. No special cases for file names, no magic
   numbers without a measured reason, no new dependencies. Never change how suggestions/tracked changes display.
   The gate scores PDFs, but the app must show the same: when you change how something is DRAWN (crates/quire-pdf), make the
   matching change in crates/quire-rune/src. If that isn't possible, say so with `--left` when you submit.
5. `python3 tools/swarm.py score NAME...` builds (about 2 s) and prints before -> after for those documents,
   where before is the version you started from.
   `python3 tools/swarm.py score` alone scores everything (about 20 s) and lists what changed: do it once before submitting.
   `python3 tools/swarm.py look NAME` anything that got more than 1 point worse. `python3 tools/swarm.py roundtrip NAME`
   checks that saving and reopening keeps the pages the same: run it when you changed reading or writing files.
6. Add ONE regression test in a NEW file, even when the code is private: `crates/quire-layout/tests/<rule_name>.rs` (or `crates/quire-formats/tests/`),
   asserting the behaviour with the numbers from Word. Look at an existing test there for the helpers. Don't touch
   the big shared test files. Run only your test: `cargo test -q -p quire-layout --test <rule_name>`.
7. `python3 tools/swarm.py submit -m "What Word does, in plain English (measured in Word)"` with a shell timeout of
   1800000 ms (it queues). It scores the whole corpus, some of it hidden from you, runs all tests, and merges or
   rejects. If rejected, read why, fix the cause and submit again: a regression usually means the rule is
   narrower than you thought. A document that stops being OK, or loses over 5 points, needs a narrower fix, or an honest
   `--worse 'NAME: why'` if it was already wrong for another reason. Merge conflicts: `git merge swarm/main`, resolve,
   keeping both sides' behaviour, rerun your test and submit. Three rejections other than conflicts: give up.
8. To give up: `python3 tools/swarm.py skip YOUR_AGENT_ID --why "what you tried, what you learned, with numbers"`. An honest skip
   is fine. Then go to 1.

There is no time limit. Don't run `cargo test --workspace` or release builds: the gate does.
Final message: at most 6 lines: merged / skipped, and what about the tools or this brief slowed you down.

`task` hands you at most 4 rules. "Also reported as" and the Note come from a reviewer: read them. A rule may cover
several related cases; submit as soon as one coherent part works rather than holding out for all of it (a merge
closes the rule). Add `--left "what Word does that isn't covered yet"` to `submit` to put a real remainder back on the list. The corpus documents are private: never copy their text into tests, commit messages or anywhere else.
Shell calls longer than 10 minutes move to the background: wait for the completion notice, don't submit twice.
