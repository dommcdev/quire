# Open-source word processors in December 2026: the "Google Docs, but local and native" question

*Compiled 2026-12-12. Sources: GitHub API (repo metadata, releases and READMEs pulled today), vendor blogs and release notes, Google Docs Help Center, Workspace Updates blog, and Linux news coverage (Phoronix, OMG! Ubuntu, FOSS Force, heise, linuxiac). Unless a line says otherwise, every claim has a source. Items marked **(unverified)** come from memory and were not re-checked.*

---

## 0. TL;DR

* **Nothing available today fits all the criteria.** No mature open-source app combines a Google-Docs-style minimal UI, strong DOCX *and* ODT, paginated editing, and native Wayland.
  * The established suites have the format engines but either the wrong UI or the wrong toolkit.
  * The new 2026 native Rust projects all copy **Microsoft Word's ribbon**, not Google Docs. They are also alpha-quality and largely built by AI agents.
* **The closest options today:**
  1. **Collabora Office for Desktop (26.04.6.3, 10 Dec 2026).** LibreOffice engine plus the Collabora Online HTML/JS UI, wrapped in **Qt6 WebEngine** on Linux (Flatpak/Snap). It has a cleaner UI than LibreOffice and the best ODT support, and DOCX is decent (LibreOffice-class). Qt6 should run natively on Wayland. It is not "native" in the GTK/Rust sense, and the UI is still Office-like (tabbed/notebookbar).
  2. **EdenText (v0.17, AGPL).** A local-only browser/PWA word processor with real page layout, ODT and DOCX, track changes, comments and a modern UI. It is in beta and runs in the browser.
  3. **WordCraft (Rust/egui, Apache/MIT, alpha).** The most complete native Rust word processor (DOCX/ODT, paginated, comments, track changes). It is a Word clone with a ribbon, and it **defaults to XWayland**. It is worth watching or even forking.
* **There is a real gap for a native Rust word processor with Google Docs-style UX.** The new entrants (WordCraft, ibisOffice, BetterOffice, CasualOffice/opendoc) show the workable architecture: a custom layout engine, a command-based edit model, pixel-diff fidelity corpora, metric-compatible fonts and lossless OOXML round-trips. They also show the cost: DOCX layout fidelity is the long pole. Even LibreOffice gets exact page counts on only about 76% of a real-world DOCX corpus (BetterOffice benchmark).

---

## 1. Established suites

### LibreOffice (The Document Foundation)
* **Status:** very active. 26.2 shipped Feb 2026 and **26.8.0 on 26 Aug 2026**; the latest point release is 26.8.3 (12 Nov 2026). Twice-yearly majors. The GitHub mirror was pushed today.
* **License / stack:** MPL-2.0/LGPL (the GitHub mirror shows GPL-3.0). C++, VCL toolkit with gtk3, qt5/qt6 and kf6 backends.
* **26.8 highlights:**
  * Paragraph Composer: multi-line, Knuth-Plass-style justification.
  * OpenType variable fonts.
  * **Writer "Draft view"**, which hides headers, footers and margins. This is LibreOffice's answer to pageless mode.
  * Per-module notebookbar colours; style previews unified across the notebookbar, toolbar and sidebar.
  * Large BiDi/RTL work; faster opening of image-heavy documents.
  * Chartex round-trip; side-by-side compare infrastructure.
  * An explicit "no AI" stance.
* **UI:** the classic menus plus toolbars, or the "Tabbed" notebookbar (since 5.3; improved in 26.8). It is still dense, and the dialogs are huge.
* **DOCX:** good but imperfect. In BetterOffice's corpus of 1,776 DOCX files, LibreOffice 26.2.3 matched Word's page count in 1,353 of 1,776 cases, with mean SSIM 0.776.
* **ODT:** the reference implementation.
* **Wayland:** native through the gtk3 and qt6/kf6 VCL backends. Generally good.
* **Pagination:** full print layout, plus Web view and the new Draft view.

### Collabora Office for Desktop (new, web-UI based) and Collabora Office Classic
* **Status:** first release Nov 2025. The 26.04 series started 1 Jul 2026, and **26.04.6.3 (10 Dec 2026)** is declared "enterprise ready". It is free to download (Flathub `com.collaboraoffice.Office`, Snap, MS Store, Mac App Store), with paid support available.
* **Stack:**
  * LibreOffice core ("engine") runs in-process via LOKit.
  * The UI is Collabora Online's HTML/JS/canvas front end, served locally.
  * **Linux: a Qt6 WebEngine app (`coda-qt`)**. Windows uses WebView2 and macOS uses WKWebView.
  * The engine and the online code now live in one monorepo.
  * License: MPL-2.0 (LibreOffice-derived).
* **Collabora Office Classic 26.04.2** (7 Dec 2026) is the VCL/LibreOffice-style desktop app.
* **Features:**
  * Tabbed windows on Linux (26.04.4).
  * Native file pickers through the portal; dark mode through the portal.
  * Markdown copy/paste and import/export; multi-page view; document compare.
  * Optional AI, off by default.
  * Documents open read-only by default, with an "Editing Mode" button.
  * Cloud sync to Nextcloud, OpenCloud and Seafile, either "edit offline then sync" or live co-editing.
* **DOCX/ODT:** the same as LibreOffice (same engine).
* **Wayland:** Qt6 WebEngine supports native Wayland. Native-by-default in the Flatpak is likely **(unverified)**.
* **UI fit:** it is the most "web-app-like" open-source desktop suite, but its UI is still an Office-style tabbed toolbar rather than Google Docs' single toolbar.
* **Pagination:** yes. Tiles are rendered by the LibreOffice core.

### ONLYOFFICE Desktop Editors
* **Status:** active. **v10.0.0 on 13 Oct 2026**, described as a "fully rebuilt app".
  * AI moved to an optional add-on.
  * Redesigned start window; local templates removed (online only).
  * On Linux, only "thinner window frames and window shadow".
* **License / stack:** AGPL-3.0 with additional attribution terms. C++ core (x2t converter) plus the sdkjs/web-apps JavaScript editors inside **CEF** (Chromium Embedded) with a Qt shell.
* **DOCX:** excellent, because DOCX is its native internal model. This is why Euro-Office forked it.
* **ODT:** goes through conversion and is weaker.
* **Wayland:** **XWayland only.**
  * The long-standing issues #561 (2021), #1259, #1453 and #1996 cover blurry fractional scaling, missing native Wayland support, Flatpak not running on native Wayland, and IME problems.
  * As of July 2025 the community considered native Wayland "not implementable" with their CEF build.
  * Nothing in the v10 notes changes this.
* **UI:** an Office-style ribbon.
* **Pagination:** yes; it renders pages to canvas.

### Euro-Office / "Nextcloud Office Desktop" (ONLYOFFICE fork)
* **Status:**
  * Announced 27 Mar 2026 by IONOS and Nextcloud, with backers including Proton, XWiki, OpenProject, Open-Xchange and others.
  * Document Server released 9 Jun 2026 in Nextcloud Hub 26 Spring.
  * **Desktop app released 13 Nov 2026** (9.3.8; DEB/RPM on Linux).
  * There is an ongoing licensing and attribution dispute with ONLYOFFICE. TDF criticised the fork for defaulting new files to OOXML; a format setting is planned for 9.4.
* **Stack / Wayland:** the same as ONLYOFFICE (CEF). Euro-Office issue #54 shows fractional-scaling problems on KDE Wayland.
* **Community spin-off: `euro-office-lite`** (AGPL, alpha v0.18). It puts the Euro-Office editors (sdkjs + x2t) in **Tauri v2 / WebKitGTK**, which gives native Wayland through GTK (it draws its own GTK title bar on Wayland). It is one or two developers and alpha, but it is an interesting proof that ONLYOFFICE-class DOCX can run on native Wayland in a lighter shell.

### Calligra Words (KDE)
* **Status:** maintained and released with KDE Gear: 26.08.3 (5 Nov 2026) and 26.12.0 (10 Dec 2026), the latter with ODF 1.4 compatibility work, leak fixes, and font/undo fixes in Words. Calligra 4.0 (Aug 2024) ported it to Qt6/KF6 and simplified the UI with a sidebar design.
* **License / stack:** GPL-2.0+, C++/Qt6/KF6.
* **Wayland:** native (Qt6).
* **ODT:** native. **DOCX:** import filter; export is limited/weak **(unverified detail)**.
* **Assessment:** a small developer base and frame-based editing. Not a practical DOCX workhorse.
* **Pagination:** yes.

### AbiWord
* **Status:** maintenance only. 3.0.7 (Jul 2025) and **3.0.8 (18 Feb 2026)**: memory-leak fixes, list and OpenXML import/export fixes, removal of dead plugins. **Removed from Debian testing in Sep 2026.** No Windows build.
* **License / stack:** GPL-2.0+, C++/GTK3. Wayland works through GTK3.
* **DOCX/ODT:** basic import and export. Fidelity is poor for complex documents.
* **Pagination:** yes (print layout).
* **Assessment:** lightweight and clean-ish, but effectively stagnant.

### SoftMaker FreeOffice / Office (not open source)
* Proprietary freeware/commercial with a native Linux build. It has historically had excellent DOCX fidelity and a choice of ribbon or classic menu UI. **(2026 version and Wayland status unverified.)**

### WPS Office (not open source)
* Proprietary (Kingsoft) Linux build, Qt-based, with strong DOCX layout and an Office-like UI. Linux builds have historically lagged and run via XWayland **(unverified for 2026)**.

---

## 2. Collaborative "Docs-like" web editors (server-based; mostly flowing text)

| Project | Status (Dec 2026) | Stack | DOCX/ODT | Paged? | Notes |
|---|---|---|---|---|---|
| **La Suite "Docs"** (DINUM/ANCT, suitenumerique/docs) | v6.1.1 (26 Nov 2026), ~17k★, MIT | Django + React + **BlockNote** (ProseMirror/Tiptap + Yjs) | DOCX/ODT/PDF **export** (BlockNote exporters); import limited **(unverified)** | **No**, block-based flowing | Notion/Docs hybrid. Needs a server. No desktop app. |
| **CryptPad** | 2026.10.2 (30 Nov 2026), AGPL | JS; the "Document" app embeds the ONLYOFFICE editors (E2EE); "Rich text" uses CKEditor | DOCX/ODT via the ONLYOFFICE app | Yes (Document app) / no (Rich text) | End-to-end encrypted. Server-based. |
| **Etherpad** | v3.3.26 (11 Dec 2026), Apache-2.0 | Node/TypeScript | DOCX/ODT export through server-side LibreOffice | No | Real-time pad. Minimal formatting. |
| **AFFiNE** | canary daily, ~83k★, MIT + EE parts | TypeScript, BlockSuite, Electron desktop | Markdown/HTML/Notion import; no serious DOCX | No (docs plus whiteboard) | Local-first knowledge base, not a word processor. |
| **EdenText** (stffnb/edentext) | v0.17.0 (11 Dec 2026), AGPL, beta, ~700★ | Browser PWA, local-only processing, optional E2EE relay for collaboration | **ODT and DOCX** open/save, PDF export, templates | **Yes** (real page layout, headers/footers, footnotes, columns) | The closest thing to "Google Docs but local", in a browser. Track changes, comments, compare, citations, LaTeX formulas. Layout tested against LibreOffice. |
| **CasualOffice Docs** | Sep 2026, small | TS web, self-hosted, real-time co-editing | DOCX | Yes | Sister project to the Rust `opendoc` engine. |
| **Univer** (dream-num) | @univerjs 1.6.3, Apache-2.0, ~33k★ | TS canvas "Office SDK" | Docs module exists; sheets-first | Partial | An SDK, not an app. |

---

## 3. New native and Rust projects (mostly created in 2026)

> **Caveat.** Almost all of these appeared between May and Nov 2026, often with one or two contributors and very fast commit velocity. Several READMEs openly describe agent-driven development; WordCraft's `docs/gaps.md` gives "Opus 5.5 agent wall-clock estimates" per gap. Star counts are not a maturity signal (WordCraft reached about 19k★ / 5.3k forks in about 9 weeks). Fidelity claims are **self-reported**.

| Project | Created / latest | License | UI toolkit | Formats | Paged? | Wayland | UI style |
|---|---|---|---|---|---|---|---|
| **WordCraft** (storytold, "ArtCraft" team) | Oct 2026 / v0.21 nightlies, 35 releases, ~100 contributors | MIT OR Apache-2.0 | **egui** (wgpu), vello_cpu raster, Krilla PDF | DOCX r/w, .doc import, ODT, RTF, HTML, MD, LaTeX, PDF export | **Yes** (print layout + web layout + draft + read mode) | **XWayland by default** (winit lacks Wayland file DnD); native Wayland is opt-in | **Word clone**: ribbon, backstage, styles gallery |
| **ibisOffice** (ibisjp) | Oct 2026 / v0.8.12 (11 Dec) | AGPL-3.0 | **GPUI** (Zed), GPU rendering; WASM + WebGPU web build | DOCX/XLSX/PPTX plus .doc/.rtf/.odt/.html/.pdf conversion | Yes, targets Word-identical layout ("70,000 pixel-diff tests") | GPUI has native Wayland (ibis specifically unverified) | Office clone |
| **BetterOffice** (openooxml) | Jul 2026 / daily | Apache-2.0 | Engines only: Rust → WASM, React editors, Python | DOCX/XLSX/PPTX, lossless round-trip of untouched parts | Yes (renderer) | n/a (library/web) | Library; WOPI app for Nextcloud |
| **CasualOffice opendoc** | Jul 2026 / no releases | Apache-2.0 | Rust engine + embeddable web editor, viewer SDK | DOCX (+ODT in `core`) | Yes, deterministic layout | n/a | Word-like, with long "shipped" feature lists |
| **Kition** | Jul 2026 / v0.2.1 | Apache-2.0 | Rust desktop "16 editors" workspace | DOCX etc. | Yes | Linux "experimental" | AI-agent workspace |
| **Kantor** | Nov 2026 / v0.40.2 | AGPL-3.0 | Rust | DOCX/XLSX/PPTX | ? | ? | Office-like |
| **Weave-Office** | Nov 2026 | MIT | Rust desktop suite, "built for AI agents" | Office formats | ? | ? | — |
| **ApexDesk** | Oct 2026 / v1.2.2 | **PolyForm Strict, not open source** | Rust | DOCX/ODT/XLSX/ODS… | Yes | ? | Office-like |
| **tuna-os/gtk-office-suite** ("Letters") | Jun 2026, ~25★ | GPL-3.0 | **GTK4 / libadwaita** (Rust) | — | ? | Native (GTK4) | GNOME-native; tiny and early |
| **rust-office** (rsasaki0109) | Sep 2026, ~13★ | Apache-2.0 | Rust | ODT/DOCX/XLSX/PPTX | ? | ? | LibreOffice-class ambitions |
| **Typforge** | May 2026, nightly | non-standard license | **GPUI** + Typst | Typst only (no DOCX) | Yes (Typst pages) | Native (GPUI) | Zed-like minimal |
| **Loki** (AppThere) | Apr 2026, 3★ | Apache-2.0 | Rust, desktop + mobile | — | ? | ? | — |
| **euro-office-lite** | Jun 2026 / v0.18.11-alpha | AGPL-3.0 | **Tauri v2 / WebKitGTK** shell + Euro-Office JS editors + x2t | DOCX/ODT (ONLYOFFICE engine) | Yes | **Native** (GTK) | ONLYOFFICE UI |

Related GPUI/egui editors, Markdown rather than DOCX: quiet-md (GPUI, ~3.9k★), velotype, markion, markverse, Ferrite (egui), gpui-kit-markdown-editor. These confirm that **GPUI is the 2026 toolkit of choice for native Rust document UIs**.

---

## 4. Libraries and building blocks

### 4.1 Web rich-text frameworks (for comparison)
* **ProseMirror:** prosemirror-view 1.44.3 (Dec 2026). The GitHub repos were **archived Apr 2026** after the project moved to `code.haverbeke.berlin`.
* **Tiptap** 3.35, **Lexical** 0.54, **Slate** 0.147, **BlockNote** 0.57: all active.
* Built on contenteditable and flowing by nature. **Pagination requires a separate layout engine.** That is what SuperDoc, eigenpal and Docen each built.

### 4.2 DOCX in JS/TS
* **docx** (dolanmiu) 9.16: generation only.
* **mammoth** 1.13: semantic DOCX→HTML, lossy by design.
* **docx-preview / docxjs** 0.4.1: DOCX→HTML rendering with approximate page breaks.
* **SuperDoc** (`superdoc/docx-editor`): AGPL + commercial. ProseMirror state with its **own pagination engine**; edits write back to OOXML; tracked changes and comments; Agent SDK.
* **eigenpal docx-editor** (`@docx-editor.dev/*` 2.44): open core plus a "Pro" license for tracked changes and collaboration. Headless layout engine, PDF engine, metric-compatible fonts package.
* **Docen** (MIT): Tiptap model plus a **canvas painter (LeaferJS)** and a Word-rules pagination engine; Markdown⇄DOCX.

### 4.3 DOCX/ODT in Rust
* **docx-rs** (bokuweb): writer plus basic reader, WASM.
* **ooxmlsdk** (KaiserY): Open XML SDK port, schema-generated typed model; good for lossless round-trip.
* **litchi** (OLE2 + OOXML + ODF + iWork parsing).
* **office_oxide** (fast multi-format, multi-language bindings).
* **office2pdf** (pure-Rust DOCX/XLSX/PPTX → PDF).
* **betteroffice-docx** (crates.io).
* **doxx** (terminal viewer).
* **hwpers** (shows the same pattern for HWP).

### 4.4 Converters
* **Pandoc 3.14** (Nov 2026): DOCX and ODT readers/writers. Structural and lossy for layout, but the gold standard for semantic conversion.
* **weavon** (Nov 2026): a Rust "drop-in Pandoc 3.14 replacement", Apache-2.0, ~1.2k★.

### 4.5 Typst
* **Typst 0.15.1** (Jul 2026): an excellent Rust pagination and typesetting engine (incremental via comemo, PDF via Krilla). It has **no DOCX import or export** (Pandoc bridges the two), and it is not designed around interactive WYSIWYG editing or Word semantics.
* **Krilla** (Typst's PDF writer) is reused by WordCraft.

### 4.6 Rust text stack
* **Layout and shaping:** Parley (Linebender rich-text layout + `PlainEditor`), cosmic-text (used by COSMIC/iced and GPUI-on-Linux), swash/skrifa (fontations), HarfRust/rustybuzz (shaping).
* **Unicode:** unicode-bidi, ICU4X segmenter or unicode-linebreak.
* **Hyphenation:** `hyphenation` (Knuth-Liang).
* **Spelling and grammar:** spellbook (Hunspell-compatible), Harper (grammar).
* **Rendering:** vello / vello_cpu / tiny-skia. **PDF:** krilla. **Accessibility:** AccessKit.

### 4.7 Rust GUI toolkits for a word processor
* **GPUI (Zed) + gpui-kit (longbridge, ~22k★):**
  * Native Wayland and X11, GPU text, good IME.
  * Used by ibisOffice, Typforge and many 2026 editors.
  * API churn; tied to Zed's needs.
* **egui:** immediate mode, fast to build (WordCraft proves a full word processor is feasible). winit limitations on Wayland (file DnD, IME quirks) led WordCraft to default to XWayland. Less "native" look.
* **iced:** Elm architecture; the COSMIC desktop shows strong Wayland support. Has a text editor and rich_text widgets; pages would be a custom canvas.
* **GTK4 + libadwaita (gtk-rs):**
  * Best Linux integration: native Wayland, IME (text-input-v3), portals, print dialog, accessibility.
  * The GNOME HIG fits a "clean minimal" aesthetic well.
  * The page canvas would be a custom widget (GtkSnapshot or a GL area with vello).
  * Linux-first; weaker on Windows and macOS.
* **Slint, Xilem/Masonry (+Parley/vello), Floem, Vizia:** viable but less proven for document-scale rich text in 2026.

---

## 5. (a) Comparison table

Legend: DOCX/ODT quality ★ (1–5) is a judgement from the evidence above. "Paged" means WYSIWYG print-layout editing. "Flow" means flowing text with no pages.

| App | OSS license | Maintained (latest) | Tech | DOCX | ODT | Paged | Native Wayland | UI vs "Google Docs" | Verdict for this user |
|---|---|---|---|---|---|---|---|---|---|
| LibreOffice Writer | MPL/LGPL | ✅ 26.8.3 (Nov 2026) | C++/VCL (gtk3/qt6) | ★★★½ | ★★★★★ | ✅ + Web + **Draft** | ✅ | ✗ dense menus and toolbars; Tabbed UI | Already rejected |
| Collabora Office Desktop | MPL | ✅ 26.04.6.3 (10 Dec 2026) | LO core + JS UI in **Qt6 WebEngine** | ★★★½ | ★★★★★ | ✅ | ✅ (Qt6; likely) | ◐ cleaner web UI, still Office-ish | **Best current try** |
| Collabora Office Classic | MPL | ✅ 26.04.2 (7 Dec 2026) | LO VCL | ★★★½ | ★★★★★ | ✅ | ✅ | ✗ | Same as LibreOffice |
| ONLYOFFICE Desktop | AGPL (+terms) | ✅ 10.0.0 (13 Oct 2026) | C++ x2t + JS in CEF/Qt | ★★★★½ | ★★★ | ✅ | ✗ XWayland only | ✗ ribbon | Already rejected |
| Euro-Office / Nextcloud Office Desktop | AGPL | ✅ 9.3.8 (Nov 2026) | ONLYOFFICE fork, CEF | ★★★★½ | ★★★ | ✅ | ✗ (scaling bugs) | ✗ ribbon | Same problems as ONLYOFFICE |
| euro-office-lite | AGPL | ✅ alpha (Dec 2026) | Tauri/WebKitGTK + Euro-Office JS | ★★★★ | ★★★ | ✅ | ✅ | ✗ ribbon | Interesting but alpha |
| Calligra Words | GPL-2+ | ✅ 26.12 (Dec 2026) | C++/Qt6/KF6 | ★★ | ★★★½ | ✅ | ✅ | ◐ sidebar UI | Too weak on DOCX |
| AbiWord | GPL-2+ | ⚠ maintenance, 3.0.8 (Feb 2026) | C++/GTK3 | ★★ | ★★ | ✅ | ✅ (GTK3) | ◐ simple but dated | Stagnant |
| FreeOffice/SoftMaker | ✗ proprietary | ✅ (unverified) | C++ | ★★★★½ | ★★★ | ✅ | ? | ribbon or classic | Not OSS |
| WPS Office | ✗ proprietary | ? | Qt | ★★★★ | ★★ | ✅ | ✗? | ribbon | Not OSS |
| EdenText | AGPL | ✅ v0.17 beta (Dec 2026) | Browser PWA (local-only) | ★★★ | ★★★½ | ✅ | via browser | ✅ modern, uncluttered **(per screenshots/README)** | **Best "Docs-like" web option** |
| La Suite Docs | MIT | ✅ v6.1.1 | Django/React/BlockNote | export only | export only | ✗ flow | n/a (web) | ✅ Notion/Docs-like | Server, not local |
| CryptPad | AGPL | ✅ 2026.10.2 | JS (+ONLYOFFICE) | ★★★★ (ONLYOFFICE) | ★★★ | ✅/✗ | n/a | ribbon / simple | Server |
| Etherpad | Apache-2.0 | ✅ v3.3.26 | Node | via LO | via LO | ✗ flow | n/a | minimal pad | Not a word processor |
| AFFiNE | MIT (+EE) | ✅ daily | TS/Electron | ✗ | ✗ | ✗ | Electron | block editor | Not a word processor |
| **WordCraft** | MIT/Apache | ✅ alpha nightlies | Rust **egui** | ★★★ (self-estimated ~60% ready) | ★★½ | ✅ (+web/draft/read) | ⚠ XWayland default, native opt-in | ✗ Word ribbon clone | **Watch or fork** |
| **ibisOffice** | AGPL | ✅ v0.8.12 | Rust **GPUI** | ★★★½ (claimed pixel parity) | ★★ (conversion) | ✅ | ✅ (GPUI) | ✗ Office clone | Watch; single developer |
| BetterOffice | Apache-2.0 | ✅ daily | Rust→WASM/React/Py | ★★★½ (SSIM 0.82 vs LO 0.78) | ✗ | ✅ | n/a | library | **Reusable engine** |
| CasualOffice opendoc | Apache-2.0 | ✅ (no releases) | Rust engine + web editor | ★★★ | ★★ | ✅ | n/a | Word-like | Reusable engine |
| Typforge | other | ✅ nightly | Rust GPUI + Typst | ✗ | ✗ | ✅ (Typst) | ✅ | ✅ minimal | Typst, not DOCX |
| tuna-os Letters | GPL-3 | ✅ early | Rust GTK4/libadwaita | ? | ? | ? | ✅ | ✅ GNOME | Too early |
| SuperDoc | AGPL + commercial | ✅ | TS, ProseMirror + own layout | ★★★★ | ✗ | ✅ | n/a | embeddable | Library |
| eigenpal docx-editor | open core + Pro | ✅ 2.44 | TS | ★★★½ | ✗ | ✅ | n/a | embeddable | Library |
| Docen | MIT | ✅ | TS, Tiptap + canvas | ★★★ | ✗ | ✅ | n/a | Fluent UI | Library |

---

## 6. (b) Lessons and gaps for a new native Rust word processor

### 6.1 Why DOCX is hard (what the landscape shows)

1. **OOXML specifies serialization, not layout.** Word's line breaking, table autofit, float placement, compatibility switches (`w:compat`, `compatibilityMode` 14/15), and the "do it like Word 97" flags are behaviour, not spec. Every serious 2026 engine treats fidelity as an empirical problem:
   * ibisOffice runs about 70k pixel diffs against Word-made PDFs.
   * BetterOffice measures SSIM and page counts over a 1,776-document corpus.
   * WordCraft and opendoc keep "parity checklists" against Word for Mac 16.113.
   * **Budget for a corpus and a pixel-diff harness from day one.**
2. **Fonts decide pagination.** Without metric-compatible fonts (Carlito for Calibri, Caladea for Cambria, Liberation for Arial/Times/Courier, plus Aptos substitutes for 2023+ documents), every line break shifts. BetterOffice and eigenpal both ship "same advance widths as Microsoft core fonts" font packs. Use font fallback per script, and embedded-font support.
3. **The style and numbering resolution chain is deep:** docDefaults → table style (conditional formats: firstRow, band1Horz…) → numbering (abstractNum / num / lvlOverride) → paragraph style (basedOn chain) → character style → direct formatting, plus theme fonts and colours and `w:rFonts` per script (ascii/hAnsi/eastAsia/cs). List numbering across restarts, `numId` reuse and legacy list styles is a classic bug farm.
4. **Story parts and sections:**
   * Section properties live on the *last paragraph* of each section.
   * Headers and footers per section (first/even/default), plus link-to-previous.
   * Footnotes and endnotes in separate parts. Footnote placement feeds back into pagination, so layout must be iterative or fixpoint.
   * Comments span `comments.xml`, `commentsExtended`, `commentsIds` and `commentsExtensible`.
5. **Fields:** complex fields (`fldChar` begin/separate/end, which can nest), PAGE/NUMPAGES/TOC/REF/SEQ/HYPERLINK, and cached results. TOC and cross-reference page numbers need a layout pass, so the pipeline is layout → field update → relayout.
6. **Floating objects:** DrawingML `wp:anchor` with relativeFrom, wrap modes (square, tight, through, topAndBottom, behind/in front), overlap rules, plus legacy VML, `mc:AlternateContent`, charts, SmartArt and OLE. WordCraft and opendoc both list charts and SmartArt round-trip as open gaps.
7. **Tracked changes are everywhere.** `w:ins`, `w:del`, `w:moveFrom`/`moveTo`, `rPrChange`/`pPrChange`/`tblPrChange`/`sectPrChange`, cell-level insertions. This is "suggesting mode" for interop, and it is essential if users exchange DOCX with Word users.
8. **Round-trip without loss.** Users expect "open, fix a typo, save" to keep everything. Both BetterOffice ("preserves untouched file parts losslessly") and ibisOffice ("files that stay Microsoft Office files") make this a core design rule.
   * Keep a typed model for what you edit.
   * Keep the original XML (or a lossless DOM such as ooxmlsdk) for what you don't.
   * Re-serialize only dirty parts.
9. **ODT is a second model, not a dialect.** ODF uses automatic styles, list styles, frames and different section, page-style and header semantics. Supporting both well means:
   * an internal model that is a superset of both (as LibreOffice does), **or**
   * picking DOCX as canonical, keeping ODT import/export as a high-quality converter, and documenting what is lossy. EdenText does both natively and tests against LibreOffice.
10. **Scale.** Long documents (100–1,000+ pages) need incremental layout: cache per paragraph, re-lay only from the dirty point forward, and render only visible pages. WordCraft reports about 1.4 ms relayout per keystroke on 188 pages; Docen slices pages lazily.

### 6.2 Platform and toolkit lessons (Linux/Wayland specifically)
* **Wayland is where Chromium/CEF stacks fail** (ONLYOFFICE and Euro-Office stuck on XWayland, blurry fractional scaling, fcitx candidate windows). **winit stacks have gaps too**: WordCraft runs XWayland by default because winit lacks Wayland file drag-and-drop. Validate these early:
  * fractional scaling (wp-fractional-scale-v1)
  * IME (text-input-v3, preedit inside the page canvas)
  * clipboard with rich MIME types (text/html, RTF, image/png) and primary selection
  * DnD
  * portals (file chooser, print)
  * client- vs server-side decorations
* **GTK4** gives all of the above for free on Linux. **GPUI** has native Wayland and is proven by Zed and ibisOffice. **egui/winit** is fastest to build with but has the gaps above.
* **Printing:** generate PDF (Krilla) and hand it to the GTK print dialog or the XDG print portal.
* **Accessibility:** AccessKit (egui/iced/Xilem) or GTK's AT-SPI. Paginated canvases are invisible to screen readers unless you expose a text tree.
* **Spell check offline:** Hunspell dictionaries (spellbook) and hyphenation patterns. WordCraft ships a separate data repo for this.

### 6.3 Architecture patterns the 2026 projects converged on
* **A command-based edit model.** Every edit is a command with IDs and final values: one undo unit, one collaboration op, one macro step, one CLI/MCP call. WordCraft has 422 commands and drives the ribbon, shortcuts, command palette, CLI and MCP from the same list. ibisOffice and BetterOffice do the same.
* **Layered crates:** geometry → document model → fonts/shaping/proofing → layout (line breaking, pagination, tables, notes, hit testing) → format IO (docx, odt, md) → render (vello/vello_cpu) + PDF (krilla) → engine (session, undo, commands) → UI (swappable). WordCraft's layering is a good reference, and it builds for WASM too.
* **Headless first:** CLI convert and render (`docx → pdf/png`) and a JSON/MCP control channel make the engine testable and agent-friendly. This is now table stakes in 2026; Google Docs itself shipped an MCP server (Nov 2026).

### 6.4 What Google Docs gets right in UI (and what nobody in open source copies)
* **One slim toolbar, one menu bar, no ribbon.** The toolbar holds only high-frequency actions; everything else is one menu away, and **Tool finder (Alt+/)** searches every menu command. WordCraft, ibisOffice, ONLYOFFICE, LibreOffice and Collabora all copy Word's ribbon or notebookbar instead. **This is the clearest gap.**
* **A small, opinionated style set:** Normal text, Title, Subtitle, Heading 1–6, with "Update 'Heading 1' to match", "Save as my default styles" and "Reset styles". There is no style manager dialog.
* **A left panel for "Tabs & outlines"**: an auto outline from headings, plus document tabs (up to 100, nested 3 levels, emoji icons).
* **Pages vs Pageless** as a per-document setting. Pageless offers a text-width choice (Narrow/Medium/Wide/Full), responsive images and wide scrolling tables; page features hide but are preserved. LibreOffice 26.8's Draft view is a step in this direction.
* **Comments and suggestions in the right margin as cards.** Suggesting mode is a mode switch (Editing/Suggesting/Viewing) rather than a buried "Track Changes" toggle, and "Review suggested edits" gives accept/reject-all with a preview.
* **Autoformat and Markdown:** list detection (`* `, `1. `), smart quotes, substitutions, Markdown autodetect for headings, bold, italic, strikethrough and links. Copy and paste Markdown, download as .md, and native .md editing (Oct 2026).
* **The @ menu / slash-style insert**: one keystroke to insert anything (chips, tables, images, building blocks, headings, lists, dropdowns).
* **Side panels instead of modal dialogs** for image options, TOC options, watermark, citations, variables and version history.
* **Version history** with automatic snapshots, named versions and restore. Locally, this could be implemented as periodic snapshots in a sidecar file or an embedded history store.
* **Live word count** (an optional status pill) and a minimal, calm visual design: white page on a light grey canvas, no status-bar clutter.

### 6.5 Gaps and opportunities
1. A **GTK4/libadwaita or GPUI** app with **Google-Docs-like chrome** (menu bar, slim toolbar, outline/tabs panel, margin comments, suggesting mode, pageless toggle) on top of a **lossless DOCX engine**. The engine could be built in-house or adopted from BetterOffice (Apache-2.0), CasualOffice opendoc (Apache-2.0) or WordCraft's crates (MIT/Apache), with ODT as a solid second format.
2. **Pageless editing that saves to DOCX/ODT.** Pageless is a *view* plus a doc-level flag. In DOCX it could map to a custom setting, falling back to normal sections.
3. **Native Wayland done right** (fractional scaling, IME, DnD, rich clipboard), which no DOCX-strong editor offers today except via LibreOffice/Collabora.
4. **Speed:** instant startup and per-keystroke incremental layout. ibisOffice's benchmarks show LibreOffice and ONLYOFFICE taking 1.7–3.2 s to first page on a 150-page DOCX; a native Rust app can do it in under 0.5 s.
5. **Avoid scope creep.** Google Docs' feature set (section 7) is much smaller than Word's and covers most real-world document work. WordCraft's "97% of ribbon commands, ~60% ready" shows how long the tail of a Word clone is.

---

## 7. (c) Google Docs word-processor feature inventory (as of Dec 2026)

Key: **[C]** cloud, collaboration or Google-service-only; makes no sense or needs a substitute in a local single-user app. **[C→local]** collaborative in origin but worth keeping locally (DOCX interop or single-user value). **[AI]** Gemini/cloud AI. Unmarked items are core local features. *"(mem)" means the detail is from memory and not re-verified today.*

### 7.1 Document chrome
* Title field (rename inline); star; Move **[C]**; Drive status/cloud-saved indicator **[C]**. Locally: file name, dirty indicator, autosave.
* Top right: version-history clock **[C→local]**, comment history **[C→local]**, Meet **[C]**, Share **[C]**, Gemini **[AI]**, avatar **[C]**.
* Menu bar: File, Edit, View, Insert, Format, Tools, Extensions **[C]**, Help. "Hide the menus" (compact mode, Ctrl+Shift+F).
* Left panel: **Show tabs & outlines** (document tabs, subtabs up to 3 levels, max 100 tabs, emoji per tab, copy link to tab **[C]**, per-tab outline from headings).
* Right side: comment and suggestion cards in the margin; side panels (image options, TOC options, citations, variables, watermark, version history, Gemini **[AI]**).
* Rulers: horizontal and vertical, with indent markers (first-line, left, right), margin drag and tab stops.

### 7.2 File menu
* New (Document / From template gallery); Open (Ctrl+O); Make a copy; Import (mem).
* **Share** (share with others, publish to web) **[C]**; **Email** (email this file, email collaborators, draft email) **[C]**.
* **Download:** .docx, .odt, .rtf, .pdf, .txt, .html (zipped), .epub, **.md**. With tabs, choose current tab or all tabs.
* **Approvals** **[C]**; **eSignature** **[C]** (mem: under Tools/Insert).
* Rename; Move; Add shortcut to Drive; Move to trash **[C]**.
* **Version history:** Name current version; See version history (Ctrl+Alt+Shift+H) **[C→local]**.
* Make available offline **[C]**; Details **[C]**; Security limitations **[C]**.
* Language (document language).
* **Page setup:** Pages | Pageless.
  * Pages: Apply to (whole document / this section / from here), Orientation, Paper size, Page colour, Margins (top/bottom/left/right), **Set as default**.
  * Pageless: background colour only.
* Print (Ctrl+P): current tab or all tabs.

### 7.3 Edit menu
* Undo (Ctrl+Z), Redo (Ctrl+Shift+Z / Ctrl+Y = repeat last action), Cut, Copy, Paste, **Paste without formatting** (Ctrl+Shift+V), Select all, Delete, **Find and replace** (Ctrl+H; match case, regular expressions, ignore diacritics (mem)).
* Context menu (when Markdown is enabled): **Copy as Markdown**, **Paste from Markdown**. Also "Select all matching text", "Update 'X' to match" (mem).

### 7.4 View menu
* **Mode:** Editing / Suggesting / Viewing (Ctrl+Alt+Shift+Z / X / C).
* **Text width** (pageless): Narrow / Medium / Wide / Full.
* Show ruler; **Show tabs & outlines**; Show equation toolbar; **Show non-printing characters**; **Show section breaks**; Full screen. Zoom from the toolbar (Ctrl +/−/0).

### 7.5 Insert menu
* **Image:** upload from computer, search the web **[C]**, Drive **[C]**, Photos **[C]**, by URL **[C→local]**, camera.
* **Table:** size grid and table templates (mem).
* **Building blocks:** meeting notes **[C]**, email draft **[C]**, product roadmap, review tracker, project assets, content launch tracker, **code block**, custom building blocks (Workspace) **[C]**. Templated tables are mostly local-capable except Calendar/Gmail-linked ones.
* **Smart chips:**
  * People **[C]**, Files **[C]**, Date (local), Calendar events **[C]**, Place **[C]**, Finance **[C]**
  * **Dropdown** (local; reusable definitions with colours)
  * **Variables** (Workspace; local-capable: template fields)
  * Placeholder chips; stopwatch and timer (mem).
* **@ menu** (type `@`): chips, building blocks, lists, images, tables, charts, headings, links, dropdowns.
* **Link** (Ctrl+K); **Drawing** (new / from Drive); **Chart** (bar, column, line, pie, from Sheets **[C]**).
* Horizontal line; **Emoji**; **Special characters** (search, draw a symbol); **Equation**; **Audio buttons** **[AI]**.
* **Page elements:**
  * **Header**, **Footer**
  * **Page number** (top/bottom, every page / skip first, page count, more options: apply to section, start at)
  * **Footnote** (no endnotes)
  * **Table of contents** (with page numbers / dotted leaders / blue links; options panel)
  * **Watermark** (text or image; pages mode only)
  * **Inline caption**, **Cross reference**, **Table of captions** (new Nov 2026; DOCX-compatible).
* **Break:** page break (Ctrl+Enter), section break (next page), section break (continuous).
* **Bookmark**; **Comment** (Ctrl+Alt+M) **[C→local]**; emoji reaction **[C]**; document **Tab** (mem: also from the tabs panel).

### 7.6 Format menu
* **Text:** bold, italic, underline, strikethrough, superscript, subscript, size ±, **Capitalization** (lowercase / UPPERCASE / Title Case), small caps (Ctrl+Shift+K).
* **Paragraph styles:**
  * Normal text, Title, Subtitle, Heading 1–6, each with "Apply" and "Update to match".
  * Options: Save as my default styles **[C→local]**, Use my default styles, Reset styles.
  * **Borders and shading** (paragraph borders, background, padding).
* **Align & indent:** left, centre, right, justified; Indentation options (left/right; special: first line / hanging).
* **Line & paragraph spacing:**
  * Single, 1.15, 1.5, Double, Custom (line spacing, space before/after).
  * Add/remove space before/after; **Add page break before**; **Keep with next**; **Keep lines together**; **Prevent single lines** (widow/orphan).
* **Columns:** 1, 2, 3, More options (count, spacing, line between).
* **Bullets & numbering:** numbered, bulleted and **checklist** (strike-through-on-check option); list options (restart numbering, continue previous, bullet/number style, custom symbol).
* **Headers & footers** (margins; different first page; different odd/even; link to previous). **Page numbers.** **Page orientation** (per section; can also be set for a selection via the right-click "Change page to landscape").
* **Switch to Pageless / Pages format.**
* **Table:**
  * Insert/delete rows and columns; delete table; merge/unmerge cells; distribute rows/columns.
  * **Sort** ascending/descending; **pin header rows**.
  * Table properties panel: column width, minimum row height, cell padding, alignment, table indent, cell vertical alignment, borders, background, allow row to overflow across pages, header rows.
* **Image:** Image options panel (size & rotation, **text wrapping**: inline / wrap text / break text / behind text / in front of text; position; recolour; adjustments: transparency, brightness, contrast; **alt text**); crop; replace; reset.
* **Clear formatting** (Ctrl+\\).

### 7.7 Tools menu
* **Spelling and grammar:** check (F7 / Ctrl+Alt+X), show spelling suggestions, show grammar suggestions, personal dictionary. Autocorrect is local.
* **Word count** (Ctrl+Shift+C): pages, words, characters, characters excluding spaces; "Display word count while typing".
* **Review suggested edits** (accept/reject all, preview) **[C→local]**; **Compare documents** (now also .docx, Nov 2026) **[C→local]**.
* **Citations** (APA/MLA/Chicago sources sidebar, bibliography); **Variables**; **Line numbers** (mem); **Linked objects** **[C]**.
* **Dictionary** (Ctrl+Shift+Y) **[C]**; **Translate document** **[C]**; **Voice typing** (Ctrl+Shift+S) **[C]**, which could be local Whisper; **Audio > Listen to this tab** **[AI]**, which could be local TTS; **Explore** (Ctrl+Alt+Shift+I) **[C]**; Activity dashboard **[C]**.
* **Notification settings** **[C]**; **Accessibility** (screen reader, braille).
* **Preferences:**
  * General: automatically capitalise words, **automatically detect lists**, **automatically detect links**, **use smart quotes**, **Enable Markdown**, show link details, smart compose **[AI]**, suggested action items, show emoji reaction options **[C]**.
  * **Substitutions** table: (c)→©, ->→→, 1/2→½, etc.
  * Personal dictionary.
* **Gemini** (Help me write/refine, summarize, generate images, Docs Live voice on mobile) **[AI]**.
* **Extensions:** add-ons, Apps Script **[C]**. **Help:** help, training, updates, keyboard shortcuts (Ctrl+/), report abuse **[C]**.

### 7.8 Toolbar (left to right, desktop, approximate)
* Tool finder / search the menus
* Undo, Redo, Print, Spelling & grammar check, **Paint format**, Zoom
* **Styles dropdown** (Normal text…), **Font**, **Font size** (− n +)
* Bold, Italic, Underline, **Text colour**, **Highlight colour**
* Insert link, Add comment, Insert image
* **Align**, **Line & paragraph spacing**, **Checklist**, **Bulleted list**, **Numbered list**, Decrease indent, Increase indent, Clear formatting
* Overflow ⋮ (narrow windows), then right side: **Mode dropdown** (Editing/Suggesting/Viewing), hide menus ^
* Contextual: image toolbar (crop, image options), table, equation toolbar; RTL/LTR buttons appear when an RTL language is enabled.

### 7.9 Lists, tables, images, headers/footers, footnotes, page numbers, TOC (behaviour summary)
* **Lists:**
  * Autodetect on typing `* `, `- `, `1. `, `a) `; Tab/Shift+Tab to demote/promote; Enter on an empty item exits.
  * Checklists (Ctrl+Shift+9) with optional strike-through.
  * Restart/continue numbering; multilevel with per-level glyphs.
* **Tables:** column resize by drag, row and column insert from the context menu, merge, sort, pinned header rows, borders and shading, cell padding, table templates, "allow row to overflow".
* **Images:** inline or floating with five wrap modes, crop, rotate (Alt+→ 15°), alt text, recolour/adjust, drag handles.
* **Headers/footers:** per section; different first page; different odd/even; link to previous; header/footer margins.
* **Footnotes:** auto-numbered and shown at page bottom; at the end in pageless. **No endnotes.**
* **Page numbers:** header or footer, skip first page, start at N, page count field, per section.
* **TOC:** three styles, clickable, refresh button, options panel (which heading levels, indentation, formatting).
* **New (Nov 2026):** inline captions, cross-references and table of captions.

### 7.10 Keyboard shortcuts (PC; Mac uses ⌘ for Ctrl)
* **Common:** Ctrl+C / X / V, **Ctrl+Shift+V** (paste plain), Ctrl+Z, Ctrl+Shift+Z, **Ctrl+Y** (repeat last action), Ctrl+K (link), Alt+Enter (open link), Ctrl+/ (shortcut list), Ctrl+S (no-op save), Ctrl+P, Ctrl+O, Ctrl+F, **Ctrl+H** (find & replace), Ctrl+G / Ctrl+Shift+G (find next/previous), **Ctrl+Shift+F** (compact mode), **Ctrl+Enter** (page break), **Alt+/** (Tool finder), Ctrl+Alt+Shift+Z/X/C (edit/suggest/view), Ctrl +/−/0 (zoom).
* **Text:** Ctrl+B / I / U, **Alt+Shift+5** (strike), **Ctrl+.** (superscript), **Ctrl+,** (subscript), **Ctrl+Alt+C / Ctrl+Alt+V** (copy/paste formatting), **Ctrl+\\** or Ctrl+Space (clear formatting), **Ctrl+Shift+. / ,** (font size ±), Ctrl+Shift+K (small caps).
* **Paragraph:** **Ctrl+] / [** (indent), **Ctrl+Alt+0** (Normal text), **Ctrl+Alt+1…6** (Heading 1–6), **Ctrl+Shift+L / E / R / J** (align left/centre/right/justify), **Ctrl+Shift+7 / 8 / 9** (numbered/bulleted/checklist), **Ctrl+Shift+↑/↓** (move paragraph).
* **Images:** Ctrl+Alt+Y (alt text), Ctrl+Alt+K/J/B/W/I/Q (resize), Alt(+Shift)+←/→ (rotate 15°/1°).
* **Comments and footnotes:** **Ctrl+Alt+M** (comment), Ctrl+Alt+Shift+A (comment history/discussion), **Ctrl+Alt+F** (footnote). Ctrl+Alt+N/P then C/F/U moves to next/previous comment, footnote or suggestion; Ctrl+Alt+O then U reviews suggestions. On a selected comment: R reply, J/K next/previous, E resolve, U exit.
* **Selection:** Ctrl+A; Shift+arrows; Ctrl+Shift+←/→ (word); Shift+Home/End; Ctrl+Shift+Home/End; double-click (word), triple-click (paragraph); multi-select via Ctrl+Alt+Shift+←/→.
* **Navigation:**
  * Ctrl+Alt+N/P then H (heading), 1–6, G (graphic), O (list), I (list item), L (link), B (bookmark), W (formatting change), R (edit in history).
  * Ctrl+Alt+Shift+T then S/D/I/K/B/V/J/L/M/G/E for table navigation.
  * **Ctrl+Shift+PgDn/PgUp** (next/previous document tab).
* **Tools:** Ctrl+Alt+Shift+H (version history), Ctrl+Alt+Shift+I (Explore), **Ctrl+Alt+X / F7** (spelling), Ctrl+Shift+Y (dictionary), **Ctrl+Shift+C** (word count), Ctrl+Shift+S (voice typing), **Ctrl+' / Ctrl+;** (next/previous misspelling), Ctrl+Alt then O,H / O,F (insert or go to header/footer), Ctrl+Alt+Enter (toggle checkbox).
* **Menus:** Alt+F/E/V/I/O/T/H (Chrome) or Alt+Shift+letter (other browsers); Ctrl+Shift+X / Shift+F10 (context menu).

### 7.11 Defaults (mem; verify before cloning)
* Arial 11 pt, line spacing 1.15, 1-inch margins, Letter or A4 by locale.
* Title 26 pt; Subtitle 15 pt grey (#666666); H1 20 pt; H2 16 pt; H3 14 pt (#434343); H4 12 pt (#666666); H5 11 pt (#666666); H6 11 pt italic (#666666).
* Headings carry space-before and space-after and "keep with next".

### 7.12 Collaboration and comment features: keep locally or drop
| Feature | Local single-user verdict |
|---|---|
| Real-time co-editing, cursors, Share, permissions, Publish to web, Email collaborators, Approvals, eSignature, notifications, activity dashboard, assign comments / @-mention notifications | **Drop** (or a future optional sync layer) |
| People, file, calendar, place and finance chips; meeting-notes and email building blocks; linked Sheets/Slides objects; image search on web/Drive/Photos; Explore; Translate; Dictionary | **Drop**, or substitute local equivalents (date chip, dropdown, variables, local file links) |
| Gemini, Smart Compose, Audio/Listen, Docs Live, voice typing | **Drop**, or make optional local equivalents (Whisper, Piper/espeak TTS, local LLM) |
| Add-ons, Apps Script | Drop; a command/CLI/MCP API is the local analogue |
| **Comments** (threads, resolve) | **Keep.** Map to DOCX comments and ODT annotations; useful for notes-to-self and reviewing received files |
| **Suggesting mode / review suggested edits** | **Keep.** It is DOCX/ODT tracked changes; essential for Word interop |
| **Version history / named versions / compare documents** | **Keep** as local snapshots (autosave history store) plus compare-two-files |
| Offline, Drive saving indicator | N/A (always local); replace with autosave and crash recovery |

---

## 8. Sources (key)
* LibreOffice 26.8: whatsnew.libreoffice.org/26.8; TDF blog 2026-08-26; Phoronix; heise; 9to5Linux; libreoffice.com.br timeline.
* Collabora Office: collaboraoffice.com blog (2025-11-26, 2026-07-01, 2026-12-10); 26.04 release notes; Qt build docs (collaboraonline.github.io/post/build-co-linux); FOSS Force; It's FOSS.
* ONLYOFFICE 10.0: onlyoffice.com blog 2026-10-13; GitHub CHANGELOG; GitHub issues #561, #1259, #1453, #1996, #2287.
* Euro-Office: nextcloud.com/office; OMG! Ubuntu 2026-11-13; FOSS Force 2026-11-16; TechGefrickel; wz-it.com comparison; Euro-Office/DesktopEditors issue #54.
* Calligra: apps.kde.org/calligra; KDE Gear 26.12 coverage. AbiWord: Debian tracker, GNOME GitLab tags, Wikipedia.
* GitHub API metadata and READMEs (pulled 2026-12-12): storytold/wordcraft (+docs/gaps.md), ibisjp/ibis-office, openooxml/betteroffice, stffnb/edentext, CasualOffice/opendoc, KitionAI/kition, Flint6872/typforge, delmarguillen/euro-office-lite, apexdesk/apexdesk, superdoc/docx-editor, eigenpal/docx-editor, DemoMacro/docen, and others listed in section 3; npm registry versions.
* Google Docs: support.google.com/docs answers 179738 (shortcuts), 11528737 (pages/pageless), 10296604 (page setup), 86629 (headers/footers/page numbers/footnotes), 11526892 (breaks), 116338 (TOC), 11560109 (watermark), 15499791 (tabs), 10710316 / 11276813 / 15740443 / 13584275 (chips, @ menu, building blocks, variables), 12014036 (Markdown), 16386234 (audio); Workspace Updates 2026-10 (native .md), 2026-11 (captions/cross-references; .docx compare; CSE real-time); Docs API release notes (MCP server GA, Nov 2026).
