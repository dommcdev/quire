# The merge gate

`tools/gate.py` decides whether a layout change merges. It asks one question: **is the rule right wherever Word was measured?** The reasons are in [gate-proposal.md](gate-proposal.md). It replaced the gate in `tools/swarm.py` on 29 December 2026 and still uses its queue and records.

## What blocks a merge

1. **The rule's own cases.** The differences it says it fixes must be gone, apart from listed leftovers. Before the change they must be there, or the cases test nothing.
2. **Fresh cases.** The gate runs the generator with a new secret seed and exports from Word. Nothing unlisted may remain, and a leftover may not be more common than listed (less than 1% likely by chance). The author only learns how many cases failed. Seeds that failed are tried again on every later attempt until the generator changes, so trying again isn't a way through. If a rule passes after its generator changed, `gate.py status` tells the coordinator to look at it.
3. **The exact set.** Every document and case that was ever exact, in layout or in pixels, stays exact. The set grows by itself with each merge, and nothing is removed.
4. **Unexplained losses.** A real document needs an explanation if its page count was right and becomes wrong, if something the rule fixes appears more often in it, or if its total distance from Word grows by more than 5% and 5 pt.
5. **The rest.** No test may newly fail, with Word's fonts or with substitutes. Saving and reopening may not change a page. A change that alters how anything is drawn has to name a rule.

It refuses to run if Word, Windows, the printer, the locale, the template or the fonts on either side differ from `tools/environment.json`, or if any reference came from another build of Word. More fonts downloaded by Office are fine.

## Leftovers

A rule may leave small errors on its own cases, if each cause is written down in `rules/NAME.json` ([form](../rules/README.md)). What keeps the list honest:

- **Small:** at most two printer dots each, and all of a rule's leftovers together at most 1% of the glyphs in its cases. A wrong line break or page is never a leftover.
- **Specific:** an entry covers one kind of difference up to one size, in cases with certain tags. Whatever matches no entry blocks the merge. Two entries can't cover the same cases.
- **Confirmed:** someone other than the author confirms each entry. Changing anything in it except the counts, or changing the rule's seed, number of cases or generator, needs a new confirmation.
- **Only shrinking:** the counts can't be raised, a new entry can only take over part of an old one, and stored cases are compared before and after each change, whichever rule it names. When a count drops, the gate writes the lower number into the merge, and removes entries that are gone.
- **Unknown causes** need an entry of their own with what was ruled out, a narrow scope and three test cases.
- Every entry is also in TODO.md.

## Explained losses

When a right rule exposes another error, add a small document to `rules/explained.json` that shows both, add its ID to TODO.md, have someone confirm it, and submit with `--explain ID=DOCUMENT`. The gate exports the case and checks that the rule's error is gone from it, that the other error is there, and that the real document has the other error too.

## Use

```sh
tools/gate.py rule NAME --write            # try a rule on its own cases and fill in the counts
git commit ...
tools/gate.py confirm BRANCH NAME/ID --by WHO      # someone else, from another worktree
tools/gate.py submit -m "Word rule" --rule NAME    # waits, then says MERGED or REJECTED
```

A submission may change `crates/`, `app/`, `vendor/`, `rules/`, `docs/`, TODO.md, PLAN.md, REFERENCES.md and README.md. A change to a rule needs a new or changed test in `crates/*/tests/`. Up to eight waiting changes are judged on top of each other and tested together.

## What it measures

- The visible LibreOffice and web documents, the 27 fixtures and all stored cases, at 150 dpi with Word's fonts.
- Not the unseen set, not the private folder, and not the old gate's held-back fifth. No report mentions them. That fifth counts as seen, so it could be added.
- Not documents listed in the lab's `unusable.json`: they show the time or date, or otherwise don't repeat.
- Fixtures and plain-text cases are also laid out with the substitute fonts. Differences are reported and don't block until the coordinator runs `gate.py set fonts block`.

Its state is in `quire-corpus/gate/`: `exact.json`, stored `cases/`, `confirmations.jsonl`, `gate.jsonl` (decisions), `reports.jsonl`, `failing-tests.json` and `fresh.jsonl`. **`fresh.jsonl` and `made/` show the fresh cases, so authors leave them alone.** That, and who confirms, is a matter of trust: all agents run as the same user. The gate only refuses confirmations from the author's own name, worktree or session.

## Switching over

1. Merge this branch into the integration branch (`swarm/main` unless `gate.py set branch` says otherwise).
2. `gate.py environment`. If it reports a difference that was intended, run it with `--record` and commit.
3. `gate.py baseline`, then `gate.py watch plain_text`, then `gate.py baseline` again. Read `gate.py status`.
4. Tell authors to use `gate.py submit`, and make `swarm.py submit` refuse. The two share the test machine under one lock, but they keep separate baselines, so only one may merge.

The lab's `sweep.py` and `word_refs.py` need no change: they use the main checkout's `tools/`.

To go back, use the old gate again; nothing of it was changed except that `swarm.py word` keeps results per Word build.

## Coordinator

| Command | When |
| --- | --- |
| `gate.py environment --record` | after accepting a new Word, new fonts or a new `exact.py`; commit `tools/environment.json` |
| `gate.py baseline` | after the branch moved in any other way, or the environment changed |
| `gate.py watch NAME` | to protect a rule's exact cases before the rule itself is done |
| `gate.py status` | what is exact, what is left over, the latest decisions |
| `gate.py set fonts block` | once layout no longer depends on the installed fonts |

`tools/test_gate.py` checks every way to pass and fail with stand-ins for Word and Quire.
