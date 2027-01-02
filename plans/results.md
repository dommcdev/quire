# Step 2 results

Every test of a rule, passed or failed. An area has one row for each question, and passes only when all are right ([step 2 of the plan](../PLAN.md)). `q18-1` is from the trial with single questions: area 18, question 1. Dominic reads this to see whether the process works.

- **The tester writes the entry, not the author,** right after the test and before anything is fixed.
- One wrong line, letter or border is a failure. There is no "almost".
- Entries are never changed or removed. A second try gets a new row.

| Date | Question | Try | Author (model) | Tester (model) | Example documents | Test documents | Wrong | Result |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2027-01-01 | q18-1, which indent wins | 1 | Muse | Neon made the documents, Opus ran the test | 571, plus 120 random and 138 targeted | 30 | 30 of 30 documents, 474 of 705 values | **FAILURE** |
| 2027-01-01 | a18, question 1: which indent wins | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | about 250 paragraphs | 5 | 4 of 5 documents, 40 of 249 values | **FAILURE** |
| 2027-01-01 | a18, question 2: letter size behind "characters" | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | about 110 | 5 | 4 of 5 documents, 139 of 298 values | **FAILURE** |
| 2027-01-01 | a18, question 3: no room | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | about 80 | 5 | 5 of 5 documents, 116 of 284 values | **FAILURE** |
| 2027-01-01 | a18, question 4: mirroring | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | about 60 | 5 | 4 of 5 documents, 102 of 252 values | **FAILURE** |
| 2027-01-01 | a18, question 5: fitting the grid | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | 42 | 5 | 4 of 5 documents, 128 of 221 values | **FAILURE** |
| 2027-01-01 | a18, question 6: beside objects | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | 41 | 5 | 4 of 5 documents, 60 of 163 values | **FAILURE** |
| 2027-01-01 | a18, question 8: rounding | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | 29 | 5 | 4 of 5 documents, 102 of 338 values | **FAILURE** |
| 2027-01-01 | a18, mixed: all mixed | 1 | DeepSeek V4.1 Flash, high | Neon made the documents, Opus ran the test | – | 20 | 20 of 20 documents, 347 of 545 values | **FAILURE** |

**Passed on the first try:** 0 of 8 questions, 0 of 1 areas

## Failures

For each failure:

- **What was wrong:** the document, what the rules said, what Word did.
- **Why the example documents missed it:** never thought of, thought of but not printed, printed but misread, or a wrong rule although the examples showed it.
- **What would have caught it,** and what changes for the next try.

### q18-1, try 1 (pull request 98, commit `babdcc51`)

**What was wrong**

- **Height of lines:** 468 of 675 markers are at the wrong height, in all 30 documents, by 1 to 8 printer dots (0.12 to 1 pt). The rule's line heights are slightly off, and the error adds up down the page. Measured from one marker to the next, 255 of 645 steps are wrong.
- **Left edge:** 39 of 675 are wrong, each by one dot. 35 are in right-aligned paragraphs. The other 4 all have `w:left="1134"`, which with the margin falls exactly between two dots: the rule rounds up, Word printed the lower one.
- **Which indent wins was right everywhere.** No marker is off by more than a dot sideways, and all page counts are right. The pull request's rule for indents in characters wasn't tested, as the question doesn't name them.

**Why the examples missed it:** the height error was never printed. Every marker document had at most three markers, so errors had no room to add up; the secret documents have about 22. Its random documents were made the same way, so they passed too. Muse wrote that line heights didn't fit any formula and used a table of ratios instead, which was a sign that the rule wasn't found.

**Our part:** the question is about indents, but the test also needs exact line heights, which is area 20's subject. The issue asked for baselines, but never said how much is on a page.

**What would have caught it:** documents with 20 or more lines and paragraphs. All open issues and the guide now ask for that.

**No second try:** the trial ended that evening. The question is now part of area 18's issue.

### Area 18, indents, try 1 (branch `muse/a18`, commit `50bc660b`)

6 of 55 documents right, 1,034 of 2,350 values wrong. Not one question passed.

**What was wrong:** mostly large errors, not rounding. 418 markers are more than 10 pt off, 352 are on the wrong page, 147 are 1 to 10 pt off, and 112 are off by less than a point. Ordinary documents fail too:

- Right-aligned markers in a style with Times New Roman are 2 pt off.
- With `w:leftChars="200"` and `w:firstLineChars="200"` together, the first line is 4 pt off.
- In 15 documents with several pages, markers land on the wrong page, although every new page starts at a break.

**Why it was handed in like this:** the author stopped by itself with 17 of its own 60 check documents wrong, and said so. The instructions say to go back to the examples in that case, or to stop only when truly stuck.

**Why the examples missed it:** partly they didn't. The author's own check documents already showed errors in five of the seven questions. The script has 1,900 lines with many special cases, a sign that several rules weren't found. It reports 41 examples for objects and 29 for rounding, far fewer than the hundreds the issue asks for.

**What would have caught it:** whole pages with ordinary text in every mode, and not handing in while known errors remain.
