# Quire

- **100% Microsoft Word compatibility.** Match Word on screen and in PDF. Preserve every untouched part of a document through editing and saving.
- **Google Docs feature and UI parity.** Match its layout, interactions and shortcuts. Keep the editor clean, simple and local.
- **Neovim-grade speed.** Open documents instantly and keep typing responsive on large files.

**Install any tool or font you need.** Don't work around a missing one or settle for a substitute. If you can't get it, notify Dominic with `notify` and pause the work. Keep proprietary fonts on local test machines, never in this repo or a release.

**Add few tests.** By default, check your work by running it, not by adding a test. Add layout tests only for rules measured in Word, and test whatever could lose or change part of a file. If a change breaks a test, decide whether the test or the change is wrong before editing either.

**Clean up as you go.** When you add a rule measured in Word, remove any old workarounds in the same area that it replaces.

**Follow the three steps in [PLAN.md](PLAN.md): define, measure, code.** An area is done only when nothing in it differs from Word. Don't start the next step early, and don't organize work by which documents it fixes.

Use [TODO.md](TODO.md) for current work and [REFERENCES.md](REFERENCES.md) for standards, tools and test data.
