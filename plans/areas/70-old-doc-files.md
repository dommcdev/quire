# 70. Old .doc files
What the binary format stores differently from .docx, what must be read, and what Word lays out differently in such files. Also, as a guest without an area of its own: imported parts and web-page remains in .docx. Each setting's effect is measured in its own area; the numbers in brackets name it.

## Settings
Shared types: `w:CT_PixelsMeasure/`, `w:CT_TwipsMeasure/`, `w:CT_SignedTwipsMeasure/`, `w:CT_Divs/` (attribute `w:val`). Source: Microsoft's MS-DOC. 32% of our documents are .doc. "Sprm" is Microsoft's word for one stored property; the code follows the name.

**File and text**
- A container (MS-CFB) with streams `WordDocument`, `0Table` or `1Table` (`fWhichTblStm` says which), `Data`, `ObjectPool`, property sets `SummaryInformation` and `DocumentSummaryInformation`, `Macros`, `MsoDataStore` (custom XML), signatures.
- **Header** (FIB): `nFib` version (00C1 Word 97) and, if there, `nFibNew`, which counts instead (00D9 Word 2000, 0101 2002, 010C 2003, 0112 2007), `lid`, `fDot`, `fGlsy`, `fComplex`, `fHasPic`, `cQuickSaves`, `fEncrypted`, `fObfuscated`, `lKey`, `fExtChar`, `fFarEast`, `fReadOnlyRecommended`, `fWriteReservation`, `fLoadOverride`, `fLoadOverridePage`, `fMac`. Lengths: `ccpText`, `ccpFtn`, `ccpHdd`, `ccpAtn`, `ccpEdn`, `ccpTxbx`, `ccpHdrTxbx`.
- **Text** in pieces (Clx), each 8-bit (Windows-1252 with exceptions) or 16-bit; quick saves put pieces out of order and add properties to a piece (Prm).
- **Order of stories**: main, footnotes, headers, comments, endnotes, text boxes, text boxes in headers.
- **Special characters** (codes in hex, like all codes here): 01 picture or object, 02 automatic note number, 03 note separator, 04 continuation separator, 05 comment mark, 07 cell or row end, 08 drawn object, 09 tab, 0B line break, 0C page or section end, 0D paragraph, 0E column break, 13, 14, 15 field begin, separator, end, 1E and 1F hyphens that don't break and optional ones, 28 symbol, A0 fixed space.
- **Properties**: direct ones in pages of 512 bytes (`PlcfBteChpx`, `PlcfBtePapx`), with styles (`STSH`), pieces, lists and table styles, applied in Microsoft's order (MS-DOC 2.4.6).

**Character properties**
- Bold, italic, size (7, 64): `sprmCFBold` 0835, `sprmCFItalic` 0836, `sprmCFBoldBi` 085C, `sprmCFItalicBi` 085D, `sprmCHps` 4A43, `sprmCHpsBi` 4A61, `sprmCMajority` CA47, `sprmCPropRMark90` CA57.
- Fonts, language, character set (5, 62, 64): `sprmCRgFtc0` 4A4F, `sprmCRgFtc1` 4A50, `sprmCRgFtc2` 4A51, `sprmCFtcBi` 4A5E, `sprmCRgLid0_80` 486D, `sprmCRgLid1_80` 486E, `sprmCRgLid0` 4873, `sprmCRgLid1` 4874, `sprmCLidBi` 485F, `sprmCIdctHint` 286F, `sprmCFBiDi` 085A, `sprmCFComplexScripts` 0882, `sprmCFNoProof` 0875.
- Caps, hidden, effects (9, 13, 14): `sprmCFCaps` 083B, `sprmCFSmallCaps` 083A, `sprmCFVanish` 083C, `sprmCFOutline` 0838, `sprmCFShadow` 0839, `sprmCFEmboss` 0858, `sprmCFImprint` 0854, `sprmCFSpecVanish` 0818, `sprmCFWebHidden` 0811, `sprmCFFldVanish` 0802, `sprmCFSdtVanish` 2A90, `sprmCSfxText` 2859.
- Lines, spacing, scale, height (6, 8, 10, 11): `sprmCKul` 2A3E, `sprmCCvUl` 6877, `sprmCFStrike` 0837, `sprmCFDStrike` 2A53, `sprmCDxaSpace` 8840, `sprmCHpsKern` 484B, `sprmCCharScale` 4852, `sprmCIss` 2A48, `sprmCHpsPos` 4845, `sprmCFitText` CA76, `sprmCFUsePgsuSettings` 0868.
- Colour, highlight, shading, border (11, 12): `sprmCIco` 2A42, `sprmCIcoBi` 4A60, `sprmCCv` 6870, `sprmCHighlight` 2A0C, `sprmCShd80` 4866, `sprmCShd` CA71, `sprmCBrc80` 6865, `sprmCBrc` CA72.
- Hyphenation, line end, East Asian (15, 16, 63): `sprmCHresi` 484E, `sprmCLbcCRJ` 2879, `sprmCFELayout` CA78, `sprmCKcd` 2A34, `sprmCNeedFontFixup` 2A86.
- Style and reset (25): `sprmCIstd` 4A30, `sprmCIstdPermute` CA31, `sprmCPlain` 2A33, `sprmCCnf` CA85.
- Special characters, pictures, objects, fields, list pictures, equations (14, 26, 48, 58, 66, 69): `sprmCFSpec` 0855, `sprmCSymbol` 6A09, `sprmCPicLocation` 6A03, `sprmCFData` 0806, `sprmCFOle2` 080A, `sprmCFObj` 0856, `sprmCPbiIBullet` 6887, `sprmCPbiGrf` 4888, `sprmCFMathPr` C81A.
- Changes and editing sessions (61): `sprmCFRMarkDel` 0800, `sprmCFRMarkIns` 0801, `sprmCIbstRMark` 4804, `sprmCIbstRMarkDel` 4863, `sprmCDttmRMark` 6805, `sprmCDttmRMarkDel` 6864, `sprmCIdslRMark` 4807, `sprmCIdslRMarkDel` 4867, `sprmCPropRMark` CA89, `sprmCDispFldRMark` CA62, `sprmCWall` 2A83, `sprmCRsidProp` 6815, `sprmCRsidText` 6816, `sprmCRsidRMDel` 6817.

**Paragraph properties**
- Style and level (25): `sprmPIstd` 4600, `sprmPIstdPermute` C601, `sprmPIncLvl` 2602, `sprmPOutLvl` 2640, `sprmPTIstdInfo` C66C, `sprmPCnf` C666, `sprmPIstdListPermute` C669.
- Alignment, indents, mirrored (17, 18, 64): `sprmPJc80` 2403, `sprmPJc` 2461, `sprmPDxaRight80` 840E, `sprmPDxaLeft80` 840F, `sprmPNest80` 4610, `sprmPDxaLeft180` 8411, `sprmPDxaRight` 845D, `sprmPDxaLeft` 845E, `sprmPNest` 465F, `sprmPDxaLeft1` 8460, `sprmPDxcRight` 4455, `sprmPDxcLeft` 4456, `sprmPDxcLeft1` 4457, `sprmPFMirrorIndents` 2470, `sprmPFBiDi` 2441, `sprmPFAdjustRight` 2448.
- Spacing (20, 21): `sprmPDyaLine` 6412, `sprmPDyaBefore` A413, `sprmPDyaAfter` A414, `sprmPDylBefore` 4458, `sprmPDylAfter` 4459, `sprmPFDyaBeforeAuto` 245B, `sprmPFDyaAfterAuto` 245C, `sprmPFContextualSpacing` 246D, `sprmPFOpenTch` 245A, `sprmPWAlignFont` 4439.
- Keeping together, line numbers, hyphens (16, 23, 44): `sprmPFKeep` 2405, `sprmPFKeepFollow` 2406, `sprmPFPageBreakBefore` 2407, `sprmPFWidowControl` 2431, `sprmPFNoLineNumb` 240C, `sprmPFNoAutoHyph` 242A.
- Tabs and lists (19, 27): `sprmPChgTabsPapx` C60D, `sprmPChgTabs` C615, `sprmPIlvl` 260A, `sprmPIlfo` 460B.
- Borders and shading (22): `sprmPBrcTop80` 6424, `sprmPBrcLeft80` 6425, `sprmPBrcBottom80` 6426, `sprmPBrcRight80` 6427, `sprmPBrcBetween80` 6428, `sprmPBrcBar80` 6629, `sprmPBrcTop` C64E, `sprmPBrcLeft` C64F, `sprmPBrcBottom` C650, `sprmPBrcRight` C651, `sprmPBrcBetween` C652, `sprmPBrcBar` C653, `sprmPShd80` 442D, `sprmPShd` C64D.
- Frames and drop caps (24): `sprmPDxaAbs` 8418, `sprmPDyaAbs` 8419, `sprmPDxaWidth` 841A, `sprmPPc` 261B, `sprmPWr` 2423, `sprmPWHeightAbs` 442B, `sprmPDcs` 442C, `sprmPDyaFromText` 842E, `sprmPDxaFromText` 842F, `sprmPFLocked` 2430, `sprmPFrameTextFlow` 443A, `sprmPFNoAllowOverlap` 2462, `sprmPTtwo` 2471.
- East Asian (63, 45): `sprmPFKinsoku` 2433, `sprmPFWordWrap` 2434, `sprmPFOverflowPunct` 2435, `sprmPFTopLinePunct` 2436, `sprmPFAutoSpaceDE` 2437, `sprmPFAutoSpaceDN` 2438, `sprmPFUsePgsuSettings` 2447.
- Tables and nesting (28, 36): `sprmPFInTable` 2416, `sprmPFTtp` 2417, `sprmPItap` 6649, `sprmPDtap` 664A, `sprmPFInnerTableCell` 244B, `sprmPFInnerTtp` 244C, `sprmPTableProps` 646B, `sprmPHugePapx` 6646.
- Changes, web blocks, sessions (61): `sprmPFNumRMIns` 2443, `sprmPNumRM` C645, `sprmPPropRMark` C66F, `sprmPWall` 2664, `sprmPIpgp` 6465, `sprmPRsid` 6467.

**Table properties** (on the row-end paragraph)
- Columns, widths, indent, alignment (28): `sprmTDefTable` D608, `sprmTDxaLeft` 9601, `sprmTDxaGapHalf` 9602, `sprmTDxaCol` 7623, `sprmTInsert` 7621, `sprmTDelete` 5622, `sprmTTableWidth` F614, `sprmTWidthIndent` F661, `sprmTFAutofit` 3615, `sprmTCellWidth` D635, `sprmTFCellNoWrap` D639, `sprmTCellNoWrapStyle` 347D, `sprmTJc90` 5400, `sprmTJc` 548A, `sprmTFBiDi` 560B, `sprmTFBiDi90` 5664.
- Heights (29): `sprmTDyaRowHeight` 9407, `sprmTCellFHideMark` D642.
- Margins, spacing, alignment in cells (30): `sprmTCellPadding` D632, `sprmTCellPaddingDefault` D634, `sprmTCellPaddingStyle` D63E, `sprmTCellSpacingDefault` D633, `sprmTFitText` F636, `sprmTVertAlign` D62C, `sprmTCellVertAlignStyle` 347C.
- Merged and uneven (31): `sprmTMerge` 5624, `sprmTSplit` 5625, `sprmTVertMerge` D62B, `sprmTWidthBefore` F617, `sprmTWidthAfter` F618.
- Borders (32): `sprmTTableBorders80` D605, `sprmTTableBorders` D613, `sprmTSetBrc80` D620, `sprmTSetBrc` D62F, `sprmTBrcTopCv` D61A, `sprmTBrcLeftCv` D61B, `sprmTBrcBottomCv` D61C, `sprmTBrcRightCv` D61D, `sprmTCellBrcType` D662, `sprmTCellBrcTopStyle` D47F, `sprmTCellBrcBottomStyle` D680, `sprmTCellBrcLeftStyle` D681, `sprmTCellBrcRightStyle` D682, `sprmTCellBrcInsideHStyle` D683, `sprmTCellBrcInsideVStyle` D684, `sprmTCellBrcTL2BRStyle` D685, `sprmTCellBrcTR2BLStyle` D686.
- Shading (33): `sprmTDefTableShd80` D609, `sprmTDefTableShd` D612, `sprmTDefTableShd2nd` D616, `sprmTDefTableShd3rd` D60C, `sprmTDefTableShdRaw` D670, `sprmTDefTableShdRaw2nd` D671, `sprmTDefTableShdRaw3rd` D672, `sprmTSetShd` D62D, `sprmTSetShdOdd` D62E, `sprmTSetShdTable` D660, `sprmTCellShdStyle` D687.
- Styles (34): `sprmTIstd` 563A, `sprmTTlp` 740A, `sprmTCHorzBands` 3488, `sprmTCVertBands` 3489, `sprmTCnf` D66A.
- Across pages (35): `sprmTFCantSplit90` 3403, `sprmTFCantSplit` 3466, `sprmTTableHeader` 3404, `sprmTFKeepFollow` 3619.
- Floating (37): `sprmTPc` 360D, `sprmTDxaAbs` 940E, `sprmTDyaAbs` 940F, `sprmTDxaFromText` 9410, `sprmTDyaFromText` 9411, `sprmTDxaFromTextRight` 941E, `sprmTDyaFromTextBottom` 941F, `sprmTFNoAllowOverlap` 3465.
- Turned text (38): `sprmTTextFlow` 7629.
- Changes, web blocks, sessions (61): `sprmTPropRMark` D667, `sprmTWall` 3668, `sprmTIpgp` 7469, `sprmTRsid` 7479.
- Names with 80 or 90 are older forms; files often hold both.

**Section properties**
- Paper, margins, trays (39): `sprmSXaPage` B01F, `sprmSYaPage` B020, `sprmSBOrientation` 301D, `sprmSDmPaperReq` 5026, `sprmSDxaLeft` B021, `sprmSDxaRight` B022, `sprmSDyaTop` 9023, `sprmSDyaBottom` 9024, `sprmSDzaGutter` B025, `sprmSFRTLGutter` 322A, `sprmSDmBinFirst` 5007, `sprmSDmBinOther` 5008, `sprmSTextFlow` 5033, `sprmSFBiDi` 3228.
- Start, headers (40, 41): `sprmSBkc` 3009, `sprmSFTitlePage` 300A, `sprmSDyaHdrTop` B017, `sprmSDyaHdrBottom` B018.
- Columns (42): `sprmSCcolumns` 500B, `sprmSDxaColumns` 900C, `sprmSFEvenlySpaced` 3005, `sprmSDxaColWidth` F203, `sprmSDxaColSpacing` F204, `sprmSLBetween` 3019.
- Borders (43): `sprmSBrcTop80` 702B, `sprmSBrcLeft80` 702C, `sprmSBrcBottom80` 702D, `sprmSBrcRight80` 702E, `sprmSBrcTop` D234, `sprmSBrcLeft` D235, `sprmSBrcBottom` D236, `sprmSBrcRight` D237, `sprmSPgbProp` 522F.
- Line numbers (44): `sprmSLnc` 3013, `sprmSNLnnMod` 5015, `sprmSDxaLnn` 9016, `sprmSLnnMin` 501B.
- Grid, vertical alignment (45, 46): `sprmSDxtCharSpace` 7030, `sprmSDyaLinePitch` 9031, `sprmSClm` 5032, `sprmSVjc` 301A.
- Notes (47): `sprmSFEndnote` 3012, `sprmSFpc` 303B, `sprmSRncFtn` 303C, `sprmSRncEdn` 303E, `sprmSNFtn` 503F, `sprmSNfcFtnRef` 5040, `sprmSNEdn` 5041, `sprmSNfcEdnRef` 5042.
- Page numbers (58): `sprmSNfcPgn` 300E, `sprmSFPgnRestart` 3011, `sprmSPgnStart97` 501C, `sprmSPgnStart` 7044, `sprmScnsPgn` 3000, `sprmSiHeadingPgn` 3001.
- Forms, changes, sessions (60, 61): `sprmSFProtected` 3006, `sprmSPropRMark` D243, `sprmSWall` 3239, `sprmSRsid` 703A.

**Picture border properties** (48)
- `sprmPicBrcTop80` 6C02, `sprmPicBrcLeft80` 6C03, `sprmPicBrcBottom80` 6C04, `sprmPicBrcRight80` 6C05, `sprmPicBrcTop` CE08, `sprmPicBrcLeft` CE09, `sprmPicBrcBottom` CE0A, `sprmPicBrcRight` CE0B.

**Document properties** (Dop, grown with each version: base, 95, 97, 2000, 2002, 2003, 2007, 2010, 2013)
- Pages and notes: `fFacingPages`, `fpc`, `rncFtn`, `nFtn`, `epc`, `nEdn`, `nfcFtnRef`, `nfcEdnRef`, `fSnapBorder`, `fIncludeHeader`, `fIncludeFooter`, `f2on1`, `fFolioPrint`, `fReverseFolio`, `iFolioPages`, `iGutterPos` (gutter at the top) (39, 43, 47).
- Text: `dxaTab`, `fAutoHyphen`, `fHyphCapitals`, `dxaHotZ`, `cConsecHypLim` (16, 19); `fKerningPunct`, `iJustification`, `iLevelOfKinsoku`, `iCustomKsu`, `fJapaneseUseLevel2`, `rgxchFPunct`, `rgxchLPunct` (63); `istdTableDflt` (34); `xaGrid`, `yaGrid`, `dxaGrid`, `dyaGrid`, `dyGridDisplay`, `dxGridDisplay`, `fFollowMargins` (45).
- Dates and counts for fields: `dttmCreated`, `dttmRevised`, `dttmLastPrint`, `nRevision`, `tmEdited`, `cWords`, `cCh`, `cPg`, `cParas`, `cLines` and their versions with subdocuments (58).
- Review and protection: `fRevMarking`, `fAcetateShowMarkup`, `fAcetateShowAtn`, `fAcetateShowInsDel`, `fAcetateShowProps`, `fAcetateShowInkAtn`, `fRMTrackFormatting`, `fRMTrackMoves`, `fFilterPrivacy`, `fFilterDttm`, `iDocProtCur`, `fEnforceDocProt`, `fFormNoFields`, `fPrintFormData` (60, 61).
- Pictures and charts: `iImageDPI`, `fDiscardImageData` (52), `fChartTrackingRefBased` (67).
- Equations: `mthbrk`, `mthbrkSub`, `mthbpjc`, `fMathSmallFrac`, `fMathIntLimUndOvr`, `fMathNaryLimUndOvr`, `fMathWrapAlignLeft`, `fMathUseDispDefaults`, `ftcMath`, `dxaLeftMargin`, `dxaRightMargin`, `dxaIndentWrapped` (66).
- Compatibility options (3), same meaning as the .docx ones unless measured otherwise: `fNoTabForInd`, `fNoSpaceRaiseLower`, `fSuppressSpBfAfterPgBrk`, `fWrapTrailSpaces`, `fMapPrintTextColor`, `fNoColumnBalance`, `fConvMailMergeEsc`, `fSuppressTopSpacing`, `fOrigWordTableRules`, `fShowBreaksInFrames`, `fSwapBordersFacingPgs`, `fLeaveBackslashAlone`, `fExpShRtn`, `fDntULTrlSpc`, `fDntBlnSbDbWid`; `fSuppressTopSpacingMac5`, `fTruncDxaExpand`, `fPrintBodyBeforeHdr`, `fNoExtLeading`, `fDontMakeSpaceForUL`, `fMWSmallCaps`, `f2ptExtLeadingOnly`, `fTruncFontHeight`, `fSubOnSize`, `fLineWrapLikeWord6`, `fWW6BorderRules`, `fExactOnTop`, `fExtraAfter`, `fWPSpace`, `fWPJust`, `fPrintMet`; `fSpLayoutLikeWW8`, `fFtnLayoutLikeWW8`, `fDontUseHTMLParagraphAutoSpacing`, `fDontAdjustLineHeightInTable`, `fForgetLastTabAlign`, `fUseAutospaceForFullWidthAlpha`, `fAlignTablesRowByRow`, `fLayoutRawTableWidth`, `fLayoutTableRowsApart`, `fUseWord97LineBreakingRules`, `fDontBreakWrappedTables`, `fDontSnapToGridInCell`, `fDontAllowFieldEndSelect`, `fApplyBreakingRules`, `fDontWrapTextWithPunct`, `fDontUseAsianBreakRules`, `fUseWord2002TableStyleRules`, `fGrowAutoFit`, `fUseNormalStyleForList`, `fDontUseIndentAsNumberingTabStop`, `fFELineBreak11`, `fAllowSpaceOfSameStyleInTable`, `fWW11IndentRules`, `fDontAutofitConstrainedTables`, `fAutofitLikeWW11`, `fUnderlineTabInNumList`, `fHangulWidthLikeWW11`, `fSplitPgBreakAndParaMark`, `fDontVertAlignCellWithSp`, `fDontBreakConstrainedForcedTables`, `fDontVertAlignInTxbx`, `fWord11KerningPairs`, `fCachedColBalance`. Also `verCompat`, `verCompatPre10`, `fWord97Doc`, `fWordCompat`.
- To check whether they ever show on paper: `fHtmlDoc`, `fLabelDoc`, `fPagResults`, `fPagHidden`, `dxaPageLock`, `dyaPageLock`, `pctFontLock`, `pctWwdSaved`.

**Other structures**
- **Lists**: LSTF, LVLF with number text and properties, overrides (LFO); `fLegal`, `fNoRestart`, `fIndentSav`, `fConverted`, `fTentative`, `fSimpleList`, `fHybrid`; numbering from before Word 97 (26, 27).
- **Pictures in text**: PICF with PICMID (`dxaGoal`, `dyaGoal`, `mx`, `my`, four borders), `mfpf` shape or shape file, then Office drawing records; scale in tenths of a percent (48, 52).
- **Floating objects**: anchors Spa (`lid`, rectangle `rca`, `bx`, `by` measured from, `wr`, `wrk` wrapping, `fBelowText`, `fAnchorLock`) for body and headers, drawings in Office records (MS-ODRAW) (49 to 54).
- **Text boxes**: their text is a story of its own, chained boxes by order (55).
- **Fields**: PlcFld with type numbers 01 to 5F, `fLocked`, `fResultDirty`, nesting; form fields in FFData (`iType`, `iRes`, `fProt`, `iSize`, `iTypeTxt`, `fRecalc`, `fHasListBox`, `cch`, `hps`, default, format, list) (58, 60).
- **Notes, comments, headers**: references and text by parallel tables; custom marks; six header stories per section after six for separators (41, 47, 61).
- **Bookmarks**, also for moves, permissions, custom XML, factoids (59, 61). **Fonts** FFN with substitute, family, panose, pitch, character set (5). **Styles** STD with up to 4 property sets (25). **Tables saved widths** PlcfTch. **Embedded objects** in `ObjectPool` with a picture (69).
- **Versions before Word 97** (`nFib` below 00C1: Word 2, 6, 95) have another layout and aren't in Microsoft's paper.
- A file named .doc may really be RTF, a web page, plain text, or .docx.

**Imported parts and web-page remains** (.docx)
- **Imported file**, `w:altChunk` `r:id`, `w:altChunkPr` `w:matchSrc` on, off (keep the source's look): Word, template, macro, RTF, web page, text, XML. **Subdocument**, `w:subDoc`. Shared type `w:CT_Rel/` `r:id`.
- **Blocks of a web page**, `w:webSettings`, `w:divs`, `w:divsChild`, `w:div` `w:id` (not 0), pointed at by `w:divId` in paragraphs and rows: `w:marLeft`, `w:marRight`, `w:marTop`, `w:marBottom`, `w:divBdr` with `w:top`, `w:left`, `w:bottom`, `w:right` (borders as in [32](32-table-borders.md)), `w:blockQuote`, `w:bodyDiv` on, off.
- **Frames of a web page**, `w:frameset`, `w:frame`: `w:sz`, `w:frameLayout` `rows`, `cols`, `none`, `w:framesetSplitbar` (`w:w`, `w:color`, `w:noBorder`, `w:flatBorders`), `w:sourceFileName`, `w:src`, `w:marW`, `w:marH` in pixels, `w:scrollbar` `on`, `off`, `auto`, `w:noResizeAllowed`, `w:linkedToFile`; `w:pixelsPerInch` 0 to 1023 turns their pixels into inches.

## Not in the file
- Compatibility mode: a .doc opens in old mode ("Compatibility Mode"); which number equals which version, and whether it lays out exactly as a .docx with that mode.
- Defaults that differ: missing options here mean old behaviour; character set by font and language; default style sheet.
- Which of two forms of a property counts, for old and new readers.
- Saved tables widths and line data are hints; whether Word trusts them.
- Word's own conversion when it saves .doc as .docx is a source to compare with, not proof that both print the same.

## Where it can be set
Properties on characters, paragraphs, rows (through the row-end mark), sections, pictures; in styles, lists, table styles; in pieces; in the document properties.

## Works together with
- Every area; most with 2, 3, 20, 21, [28](28-table-widths.md), [30](30-cell-margins.md), [32](32-table-borders.md), [36](36-nested-tables.md), [37](37-floating-tables.md), 24, 26, 27, [47](47-notes.md), 48 to 55, [58](58-page-numbers-dates-fields.md), [60](60-forms-content-controls.md), 5, 62.
- 52, 55, 57, 69: old shapes, text boxes and OLE pictures (WMF, EMF, PICT, DIB).
- Also 64, as their entries say.

## Extremes
- Quick-saved files; text in 8-bit pieces with odd characters; encrypted with no password; template; glossary; damaged tables; empty file; 32 MB of text; story lengths that disagree.
- Row with 63 cells; nested rows by depth numbers; `sprmPHugePapx`, `sprmPTableProps` with properties in `Data`; unknown sprm codes of each length; operands shorter than they should be.
- Files by other programs that fill only the old or the new form, or both with different values.
- Files of Word 97, 2000, 2002, 2003, 2007 and later, Mac versions, Word 6 and 95; web page, RTF and text named .doc.
- `w:altChunk` in a cell, in a header, missing, nested; divs around lists and tables, with negative margins.

## Questions for step 2
1. Which mode and option set does Word use for each `nFib`, and does it match a .docx of that mode line by line?
2. For every property with an old and a new form, which counts when they differ?
3. Do indents, widths and borders of old tables (`sprmTDxaLeft`, `sprmTDxaGapHalf`, `sprmTDefTable`, `sprmTWidthIndent`, `sprmTInsert`, `sprmTDelete`, `sprmTDxaCol`) give the same edges as their .docx twins?
4. Does Word work out widths of autofit tables again, or trust the stored column edges?
5. Which defaults hold when the document properties are shorter than expected?
6. How is 8-bit text read by font, character set and language, and what of symbol fonts?
7. How are picture size, cropping, scale and the four borders combined?
8. Does each old option do the same as its .docx twin, also the ones that say the opposite (`fDntBlnSbDbWid`, `fLeaveBackslashAlone`, `fExpShRtn`, `fDntULTrlSpc`)?
9. Do `sprmPDcs`, `sprmPWr`, `sprmPPc` and the frame properties match .docx frames and drop caps?
10. How do Word 6 and 95 files open today, and are they worth supporting?
11. Do old number formats and list tabs place text like modern ones?
12. How do form fields and their default text print with no stored result?
13. Are embedded objects printed from `ObjectPool`, from `Data`, or from the drawing?
14. Which special characters print something when they stand without their property?
15. Does a converted .docx print exactly like its .doc, with and without "Maintain compatibility"? Which settings are changed or lost?
16. In .docx, when an `w:altChunk` or `w:subDoc` is present, what does Word print: the imported text, with which styles, sections and headers?
17. → [22](22-paragraph-borders.md), question 12.
18. What prints for a document with a frameset?
19. Does a .doc saved by Word 2007 or later keep a theme of fonts and colours, and does Word use it? Microsoft's paper calls the places for it undefined.
