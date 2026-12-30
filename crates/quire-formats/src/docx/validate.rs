//! OOXML package & ECMA-376 structural validator + unhandled-feature telemetry.
//!
//! Designed to catch the exact issues that trigger Microsoft Word's
//! *"We found a problem with some content"* repair dialog (dangling relationships,
//! missing `[Content_Types].xml` entries, invalid `xs:sequence` child element ordering,
//! duplicate `wp:docPr/@id`, table cells missing a trailing `w:p`) and to audit real-world
//! `.docx` corpora for unhandled OOXML elements and package parts.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::docx::{Package, REL_DOCUMENT};
use crate::xml::El;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    pub severity: Severity,
    pub part: String,
    pub kind: &'static str,
    pub message: String,
}

impl std::fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sev = match self.severity {
            Severity::Error => "ERROR",
            Severity::Warning => "WARN",
        };
        write!(f, "[{sev}] {} ({}): {}", self.part, self.kind, self.message)
    }
}

/// Validates a `.docx` archive against OPC packaging rules and ECMA-376 WordprocessingML
/// structural constraints.
pub fn validate(bytes: &[u8]) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let parts = match crate::lazy_zip_parts(bytes) {
        Ok(p) => p,
        Err(e) => {
            issues.push(ValidationIssue {
                severity: Severity::Error,
                part: "<archive>".into(),
                kind: "zip",
                message: e.to_string(),
            });
            return issues;
        }
    };

    // Check duplicate ZIP entry names and build case-sensitive + case-insensitive part maps.
    let mut part_set: HashSet<String> = HashSet::new();
    let mut part_lower: HashMap<String, String> = HashMap::new();
    for (name, _) in &parts {
        let clean = name.trim_start_matches('/').to_owned();
        if !part_set.insert(clean.clone()) {
            issues.push(ValidationIssue {
                severity: Severity::Error,
                part: clean.clone(),
                kind: "dup-zip-entry",
                message: "duplicate ZIP entry path".into(),
            });
        }
        part_lower.insert(clean.to_ascii_lowercase(), clean);
    }

    let pkg = Package::new(parts);

    // 1. [Content_Types].xml
    let mut ct_defaults: HashSet<String> = HashSet::new();
    let mut ct_overrides: HashSet<String> = HashSet::new();
    match pkg.raw("[Content_Types].xml") {
        None => issues.push(ValidationIssue {
            severity: Severity::Error,
            part: "[Content_Types].xml".into(),
            kind: "content-type",
            message: "missing required [Content_Types].xml".into(),
        }),
        Some(raw) => match crate::xml::parse(raw) {
            Err(e) => issues.push(ValidationIssue {
                severity: Severity::Error,
                part: "[Content_Types].xml".into(),
                kind: "xml",
                message: format!("malformed XML: {e}"),
            }),
            Ok(root) => {
                for el in root.elements() {
                    match el.local() {
                        "Default" => {
                            if let Some(ext) = el.attr("Extension") {
                                ct_defaults.insert(ext.to_ascii_lowercase());
                            }
                        }
                        "Override" => {
                            if let Some(pn) = el.attr("PartName") {
                                let clean = pn.trim_start_matches('/').to_owned();
                                if !part_set.contains(&clean) && !part_lower.contains_key(&clean.to_ascii_lowercase()) {
                                    issues.push(ValidationIssue {
                                        severity: Severity::Warning,
                                        part: "[Content_Types].xml".into(),
                                        kind: "dangling-override",
                                        message: format!("Override targets missing part '{pn}'"),
                                    });
                                }
                                ct_overrides.insert(clean.to_ascii_lowercase());
                            }
                        }
                        _ => {}
                    }
                }
                for p in &part_set {
                    if p == "[Content_Types].xml" {
                        continue;
                    }
                    let ext = p.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                    if !ct_overrides.contains(&p.to_ascii_lowercase()) && !ct_defaults.contains(&ext) {
                        issues.push(ValidationIssue {
                            severity: Severity::Error,
                            part: p.clone(),
                            kind: "content-type",
                            message: format!("part has no Override or Default content type for '.{ext}'"),
                        });
                    }
                }
            }
        },
    }

    // 2. Relationships (.rels)
    if pkg.raw("_rels/.rels").is_none() {
        issues.push(ValidationIssue {
            severity: Severity::Error,
            part: "_rels/.rels".into(),
            kind: "rels",
            message: "missing package root _rels/.rels".into(),
        });
    }

    let mut rels_by_owner: HashMap<String, HashSet<String>> = HashMap::new();
    for (name, data) in &pkg.parts {
        let clean = name.trim_start_matches('/');
        if !clean.ends_with(".rels") {
            continue;
        }
        let owner = owner_of_rels(clean);
        match crate::xml::parse(data) {
            Err(e) => issues.push(ValidationIssue {
                severity: Severity::Error,
                part: clean.into(),
                kind: "xml",
                message: format!("malformed .rels XML: {e}"),
            }),
            Ok(root) => {
                let ids = rels_by_owner.entry(owner.clone()).or_default();
                for el in root.elements() {
                    if el.local() != "Relationship" {
                        continue;
                    }
                    let Some(id) = el.attr("Id") else {
                        issues.push(ValidationIssue {
                            severity: Severity::Error,
                            part: clean.into(),
                            kind: "rels",
                            message: "Relationship missing Id attribute".into(),
                        });
                        continue;
                    };
                    if !ids.insert(id.to_owned()) {
                        issues.push(ValidationIssue {
                            severity: Severity::Error,
                            part: clean.into(),
                            kind: "dup-rel-id",
                            message: format!("duplicate relationship Id '{id}'"),
                        });
                    }
                    let external = el.attr("TargetMode") == Some("External");
                    if !external
                        && let Some(target) = el.attr("Target")
                        && !target.is_empty()
                        && !target.starts_with('#')
                        && !target.starts_with("http://")
                        && !target.starts_with("https://")
                        && !target.starts_with("mailto:")
                    {
                        let target_path = target.split('#').next().unwrap_or(target);
                        if target_path.is_empty() || target_path.eq_ignore_ascii_case("NULL") {
                            continue;
                        }
                        let resolved = pkg.resolve(&owner, target_path);
                        let decoded = percent_decode(&resolved);
                        if !part_set.contains(&resolved)
                            && !part_set.contains(&decoded)
                            && !part_lower.contains_key(&resolved.to_ascii_lowercase())
                            && !part_lower.contains_key(&decoded.to_ascii_lowercase())
                        {
                            issues.push(ValidationIssue {
                                severity: Severity::Error,
                                part: clean.into(),
                                kind: "dangling-rel",
                                message: format!("relationship '{id}' points to missing target '{target}' (resolved '{resolved}')"),
                            });
                        }
                    }
                }
            }
        }
    }

    // Main document reachability
    let root_rels = pkg.rels_of("");
    if !root_rels.iter().any(|r| r.ty == REL_DOCUMENT) && pkg.raw("word/document.xml").is_none() {
        issues.push(ValidationIssue {
            severity: Severity::Error,
            part: "_rels/.rels".into(),
            kind: "main-doc",
            message: "no officeDocument relationship found".into(),
        });
    }

    // 3. XML parts: well-formedness, r:id resolution, ECMA-376 child ordering, docPr/@id uniqueness, w:tc trailing w:p
    for (name, data) in &pkg.parts {
        let clean = name.trim_start_matches('/');
        if !clean.ends_with(".xml") || clean == "[Content_Types].xml" {
            continue;
        }
        let root = match crate::xml::parse(data) {
            Ok(r) => r,
            Err(e) => {
                issues.push(ValidationIssue {
                    severity: Severity::Error,
                    part: clean.into(),
                    kind: "xml",
                    message: format!("malformed XML: {e}"),
                });
                continue;
            }
        };
        let valid_rels = rels_by_owner.get(clean);
        let is_wml_story = matches!(
            root.name.as_str(),
            "w:document" | "w:hdr" | "w:ftr" | "w:footnotes" | "w:endnotes" | "w:comments"
        );
        let mut docpr_ids: HashSet<String> = HashSet::new();
        validate_el(&root, None, clean, valid_rels, is_wml_story, &mut docpr_ids, &mut issues);
    }

    issues
}

fn owner_of_rels(rels_path: &str) -> String {
    if rels_path == "_rels/.rels" {
        return String::new();
    }
    let without_suffix = rels_path.strip_suffix(".rels").unwrap_or(rels_path);
    if let Some((dir, file)) = without_suffix.rsplit_once("/_rels/") {
        format!("{dir}/{file}")
    } else if let Some(file) = without_suffix.strip_prefix("_rels/") {
        file.to_owned()
    } else {
        without_suffix.to_owned()
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn validate_el(
    el: &El,
    parent_name: Option<&str>,
    part: &str,
    valid_rels: Option<&HashSet<String>>,
    is_wml_story: bool,
    docpr_ids: &mut HashSet<String>,
    issues: &mut Vec<ValidationIssue>,
) {
    // Check relationship attribute references in this part.
    for (k, v) in &el.attrs {
        if matches!(k.as_str(), "r:id" | "r:embed" | "r:link" | "r:dm" | "r:lo" | "r:qs" | "r:cs") {
            if v.is_empty() {
                issues.push(ValidationIssue {
                    severity: Severity::Error,
                    part: part.into(),
                    kind: "missing-rel-ref",
                    message: format!("empty {k} attribute on <{}>", el.name),
                });
            } else if !valid_rels.is_some_and(|set| set.contains(v)) {
                issues.push(ValidationIssue {
                    severity: Severity::Error,
                    part: part.into(),
                    kind: "missing-rel-ref",
                    message: format!("<{}> references {k}=\"{v}\" not found in part .rels", el.name),
                });
            }
        }
    }

    // Unique wp:docPr/@id per story (Word can flag duplicates as corrupted).
    if is_wml_story && el.name == "wp:docPr" {
        if let Some(id) = el.attr("id")
            && !docpr_ids.insert(id.to_owned())
        {
            issues.push(ValidationIssue {
                severity: Severity::Warning,
                part: part.into(),
                kind: "dup-docpr-id",
                message: format!("duplicate wp:docPr id=\"{id}\""),
            });
        }
    }

    // Strict ECMA-376 child ordering for WordprocessingML containers.
    match el.name.as_str() {
        "w:pPr" => check_order(el, part, ppr_rank, issues),
        "w:rPr" => {
            if parent_name == Some("w:pPr") {
                check_order(el, part, para_rpr_rank, issues);
            } else {
                check_order(el, part, rpr_rank, issues);
            }
        }
        "w:tblPr" => check_order(el, part, tblpr_rank, issues),
        "w:trPr" => check_order(el, part, trpr_rank, issues),
        "w:tcPr" => check_order(el, part, tcpr_rank, issues),
        "w:sectPr" => check_order(el, part, sectpr_rank, issues),
        "w:styles" => check_order(el, part, styles_rank, issues),
        "w:numbering" => check_order(el, part, numbering_rank, issues),
        "w:lvl" => check_order(el, part, lvl_rank, issues),
        "w:settings" => check_order(el, part, settings_rank, issues),
        "w:body" => {
            let mut seen_sectpr = false;
            for c in el.elements() {
                if seen_sectpr && !matches!(c.name.as_str(), "w:bookmarkStart" | "w:bookmarkEnd" | "w:commentRangeStart" | "w:commentRangeEnd") {
                    issues.push(ValidationIssue {
                        severity: Severity::Error,
                        part: part.into(),
                        kind: "body-sectpr",
                        message: format!("<{}> appears after trailing <w:sectPr> in <w:body>", c.name),
                    });
                }
                if c.name == "w:sectPr" {
                    seen_sectpr = true;
                }
            }
        }
        "w:tc" => {
            let mut has_para = false;
            let mut last_block: Option<&str> = None;
            for c in el.elements() {
                match c.name.as_str() {
                    "w:p" => {
                        has_para = true;
                        last_block = Some("w:p");
                    }
                    "w:tbl" => last_block = Some("w:tbl"),
                    "w:sdt" | "w:customXml" | "w:ins" | "w:del" | "w:moveFrom" | "w:moveTo" => {
                        if c.find("w:p").is_some() {
                            has_para = true;
                            last_block = Some("w:p");
                        }
                    }
                    _ => {}
                }
            }
            if !has_para || last_block == Some("w:tbl") {
                issues.push(ValidationIssue {
                    severity: Severity::Error,
                    part: part.into(),
                    kind: "tc-missing-para",
                    message: "<w:tc> must end with a <w:p> element".into(),
                });
            }
        }
        _ => {}
    }

    // Do not treat mc:AlternateContent branches as sharing docPr IDs across Choice/Fallback.
    if el.name == "mc:AlternateContent" {
        for c in el.elements() {
            let mut branch_ids = docpr_ids.clone();
            validate_el(c, Some(&el.name), part, valid_rels, is_wml_story, &mut branch_ids, issues);
        }
        return;
    }

    for c in el.elements() {
        validate_el(c, Some(&el.name), part, valid_rels, is_wml_story, docpr_ids, issues);
    }
}

fn check_order(el: &El, part: &str, rank_fn: fn(&str) -> Option<usize>, issues: &mut Vec<ValidationIssue>) {
    let mut prev_rank: Option<(usize, &str)> = None;
    for c in el.elements() {
        let Some(r) = rank_fn(&c.name) else { continue };
        if let Some((pr, pname)) = prev_rank
            && r < pr
        {
            issues.push(ValidationIssue {
                severity: Severity::Error,
                part: part.into(),
                kind: "element-order",
                message: format!("<{}> out of ECMA-376 order after <{pname}> inside <{}>", c.name, el.name),
            });
        }
        prev_rank = Some((r, &c.name));
    }
}

fn ppr_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:pStyle" => 1,
        "w:keepNext" => 2,
        "w:keepLines" => 3,
        "w:pageBreakBefore" => 4,
        "w:framePr" => 5,
        "w:widowControl" => 6,
        "w:numPr" => 7,
        "w:suppressLineNumbers" => 8,
        "w:pBdr" => 9,
        "w:shd" => 10,
        "w:tabs" => 11,
        "w:suppressAutoHyphens" => 12,
        "w:kinsoku" => 13,
        "w:wordWrap" => 14,
        "w:overflowPunct" => 15,
        "w:topLinePunct" => 16,
        "w:autoSpaceDE" => 17,
        "w:autoSpaceDN" => 18,
        "w:bidi" => 19,
        "w:adjustRightInd" => 20,
        "w:snapToGrid" => 21,
        "w:spacing" => 22,
        "w:ind" => 23,
        "w:contextualSpacing" => 24,
        "w:mirrorIndents" => 25,
        "w:suppressOverlap" => 26,
        "w:jc" => 27,
        "w:textDirection" => 28,
        "w:textAlignment" => 29,
        "w:textboxTightWrap" => 30,
        "w:outlineLvl" => 31,
        "w:divId" => 32,
        "w:cnfStyle" => 33,
        "w:rPr" => 34,
        "w:sectPr" => 35,
        "w:pPrChange" => 36,
        _ => return None,
    })
}

pub(super) fn rpr_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:rStyle" => 10,
        "w:rFonts" => 11,
        "w:b" => 12,
        "w:bCs" => 13,
        "w:i" => 14,
        "w:iCs" => 15,
        "w:caps" => 16,
        "w:smallCaps" => 17,
        "w:strike" => 18,
        "w:dstrike" => 19,
        "w:outline" => 20,
        "w:shadow" => 21,
        "w:emboss" => 22,
        "w:imprint" => 23,
        "w:noProof" => 24,
        "w:snapToGrid" => 25,
        "w:vanish" => 26,
        "w:webHidden" => 27,
        "w:color" => 28,
        "w:spacing" => 29,
        "w:w" => 30,
        "w:kern" => 31,
        "w:position" => 32,
        "w:sz" => 33,
        "w:szCs" => 34,
        "w:highlight" => 35,
        "w:u" => 36,
        "w:effect" => 37,
        "w:bdr" => 38,
        "w:shd" => 39,
        "w:fitText" => 40,
        "w:vertAlign" => 41,
        "w:rtl" => 42,
        "w:cs" => 43,
        "w:em" => 44,
        "w:lang" => 45,
        "w:eastAsianLayout" => 46,
        "w:specVanish" => 47,
        "w:oMath" => 48,
        // [MS-DOCX] w14 text effects follow oMath and precede rPrChange
        n if n.starts_with("w14:") => 49,
        "w:rPrChange" => 50,
        _ => return None,
    })
}

fn para_rpr_rank(name: &str) -> Option<usize> {
    match name {
        "w:ins" => Some(1),
        "w:del" => Some(2),
        "w:moveFrom" => Some(3),
        "w:moveTo" => Some(4),
        _ => rpr_rank(name),
    }
}

fn tblpr_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:tblStyle" => 1,
        "w:tblpPr" => 2,
        "w:tblOverlap" => 3,
        "w:bidiVisual" => 4,
        "w:tblStyleRowBandSize" => 5,
        "w:tblStyleColBandSize" => 6,
        "w:tblW" => 7,
        "w:jc" => 8,
        "w:tblCellSpacing" => 9,
        "w:tblInd" => 10,
        "w:tblBorders" => 11,
        "w:shd" => 12,
        "w:tblLayout" => 13,
        "w:tblCellMar" => 14,
        "w:tblLook" => 15,
        "w:tblCaption" => 16,
        "w:tblDescription" => 17,
        "w:tblPrChange" => 18,
        _ => return None,
    })
}

fn trpr_rank(name: &str) -> Option<usize> {
    // ECMA-376 CT_TrPrBase is an unbounded choice, followed by ins, del, trPrChange.
    Some(match name {
        "w:cnfStyle" | "w:divId" | "w:gridBefore" | "w:gridAfter" | "w:wBefore" | "w:wAfter"
        | "w:cantSplit" | "w:trHeight" | "w:tblHeader" | "w:tblCellSpacing" | "w:jc"
        | "w:hidden" => 1,
        "w:ins" => 2,
        "w:del" => 3,
        "w:trPrChange" => 4,
        _ => return None,
    })
}

fn tcpr_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:cnfStyle" => 1,
        "w:tcW" => 2,
        "w:gridSpan" => 3,
        "w:hMerge" => 4,
        "w:vMerge" => 5,
        "w:tcBorders" => 6,
        "w:shd" => 7,
        "w:noWrap" => 8,
        "w:tcMar" => 9,
        "w:textDirection" => 10,
        "w:tcFitText" => 11,
        "w:vAlign" => 12,
        "w:hideMark" => 13,
        "w:headers" => 14,
        "w:cellIns" => 15,
        "w:cellDel" => 16,
        "w:cellMerge" => 17,
        "w:tcPrChange" => 18,
        _ => return None,
    })
}

fn sectpr_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:headerReference" | "w:footerReference" => 1,
        "w:footnotePr" => 2,
        "w:endnotePr" => 3,
        "w:type" => 4,
        "w:pgSz" => 5,
        "w:pgMar" => 6,
        "w:paperSrc" => 7,
        "w:pgBorders" => 8,
        "w:lnNumType" => 9,
        "w:pgNumType" => 10,
        "w:cols" => 11,
        "w:formProt" => 12,
        "w:vAlign" => 13,
        "w:noEndnote" => 14,
        "w:titlePg" => 15,
        "w:textDirection" => 16,
        "w:bidi" => 17,
        "w:rtlGutter" => 18,
        "w:docGrid" => 19,
        "w:printerSettings" => 20,
        "w:footnoteColumns" => 21,
        "w:sectPrChange" => 22,
        _ => return None,
    })
}

fn styles_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:docDefaults" => 1,
        "w:latentStyles" => 2,
        "w:style" => 3,
        _ => return None,
    })
}

fn numbering_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:numPicBullet" => 1,
        "w:abstractNum" => 2,
        "w:num" => 3,
        "w:numIdMacAtCleanup" => 4,
        _ => return None,
    })
}

fn lvl_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:start" => 1,
        "w:numFmt" => 2,
        "w:lvlRestart" => 3,
        "w:pStyle" => 4,
        "w:isLgl" => 5,
        "w:suff" => 6,
        "w:lvlText" => 7,
        "w:lvlPicBulletId" => 8,
        "w:legacy" => 9,
        "w:lvlJc" => 10,
        "w:pPr" => 11,
        "w:rPr" => 12,
        _ => return None,
    })
}

fn settings_rank(name: &str) -> Option<usize> {
    Some(match name {
        "w:writeProtection" => 1,
        "w:view" => 2,
        "w:zoom" => 3,
        "w:removePersonalInformation" => 4,
        "w:removeDateAndTime" => 5,
        "w:doNotDisplayPageBoundaries" => 6,
        "w:displayBackgroundShape" => 7,
        "w:printPostScriptOverText" => 8,
        "w:printFractionalCharacterWidth" => 9,
        "w:printFormsData" => 10,
        "w:embedTrueTypeFonts" => 11,
        "w:embedSystemFonts" => 12,
        "w:saveSubsetFonts" => 13,
        "w:saveFormsData" => 14,
        "w:mirrorMargins" => 15,
        "w:alignBordersAndEdges" => 16,
        "w:bordersDoNotSurroundHeader" => 17,
        "w:bordersDoNotSurroundFooter" => 18,
        "w:gutterAtTop" => 19,
        "w:hideSpellingErrors" => 20,
        "w:hideGrammaticalErrors" => 21,
        "w:activeWritingStyle" => 22,
        "w:proofState" => 23,
        "w:formsDesign" => 24,
        "w:attachedTemplate" => 25,
        "w:linkStyles" => 26,
        "w:stylePaneFormatFilter" => 27,
        "w:stylePaneSortMethod" => 28,
        "w:documentType" => 29,
        "w:mailMerge" => 30,
        "w:revisionView" => 31,
        "w:trackRevisions" => 32,
        "w:doNotTrackMoves" => 33,
        "w:doNotTrackFormatting" => 34,
        "w:documentProtection" => 35,
        "w:autoFormatOverride" => 36,
        "w:styleLockTheme" => 37,
        "w:styleLockQFSet" => 38,
        "w:defaultTabStop" => 39,
        "w:autoHyphenation" => 40,
        "w:consecutiveHyphenLimit" => 41,
        "w:hyphenationZone" => 42,
        "w:doNotHyphenateCaps" => 43,
        "w:showEnvelope" => 44,
        "w:summaryLength" => 45,
        "w:clickAndTypeStyle" => 46,
        "w:defaultTableStyle" => 47,
        "w:evenAndOddHeaders" => 48,
        "w:bookFoldRevPrinting" => 49,
        "w:bookFoldPrinting" => 50,
        "w:bookFoldPrintingSheets" => 51,
        "w:drawingGridHorizontalSpacing" => 52,
        "w:drawingGridVerticalSpacing" => 53,
        "w:displayHorizontalDrawingGridEvery" => 54,
        "w:displayVerticalDrawingGridEvery" => 55,
        "w:doNotUseMarginsForDrawingGridOrigin" => 56,
        "w:drawingGridHorizontalOrigin" => 57,
        "w:drawingGridVerticalOrigin" => 58,
        "w:doNotShadeFormData" => 59,
        "w:noPunctuationKerning" => 60,
        "w:characterSpacingControl" => 61,
        "w:printTwoOnOne" => 62,
        "w:strictFirstAndLastChars" => 63,
        "w:noLineBreaksAfter" => 64,
        "w:noLineBreaksBefore" => 65,
        "w:savePreviewPicture" => 66,
        "w:doNotValidateAgainstSchema" => 67,
        "w:saveInvalidXml" => 68,
        "w:ignoreMixedContent" => 69,
        "w:alwaysShowPlaceholderText" => 70,
        "w:doNotDemarcateInvalidXml" => 71,
        "w:saveXmlDataOnly" => 72,
        "w:useXSLTWhenSaving" => 73,
        "w:saveThroughXslt" => 74,
        "w:showXMLTags" => 75,
        "w:alwaysMergeEmptyNamespace" => 76,
        "w:updateFields" => 77,
        "w:hdrShapeDefaults" => 78,
        "w:footnotePr" => 79,
        "w:endnotePr" => 80,
        "w:compat" => 81,
        "w:docVars" => 82,
        "w:rsids" => 83,
        "m:mathPr" => 84,
        "w:attachedSchema" => 85,
        "w:themeFontLang" => 86,
        "w:clrSchemeMapping" => 87,
        "w:doNotIncludeSubdocsInStats" => 88,
        "w:doNotAutoCompressPictures" => 89,
        "w:forceUpgrade" => 90,
        "w:captions" => 91,
        "w:readModeInkLockDown" => 92,
        "w:smartTagType" => 93,
        "w:schemaLibrary" => 94,
        "w:shapeDefaults" => 95,
        "w:doNotEmbedSmartTags" => 96,
        "w:decimalSymbol" => 97,
        "w:listSeparator" => 98,
        _ => return None,
    })
}

// ---- OOXML Corpus Telemetry --------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PackageAudit {
    pub part_categories: BTreeMap<String, usize>,
    pub unhandled_tags: BTreeMap<String, usize>,
    pub handled_tags: usize,
    pub total_tags: usize,
}

/// Scans a `.docx` package and classifies every WordprocessingML / DrawingML / Math element
/// into handled vs unhandled (keyed as `"parent/child"`).
pub fn audit_package(bytes: &[u8]) -> Result<PackageAudit, crate::Error> {
    let parts = crate::lazy_zip_parts(bytes)?;
    let mut out = PackageAudit::default();
    for (name, data) in &parts {
        let clean = name.trim_start_matches('/');
        if let Some(cat) = classify_part(clean) {
            *out.part_categories.entry(cat.to_owned()).or_insert(0) += 1;
        }
        if !clean.ends_with(".xml") || clean == "[Content_Types].xml" {
            continue;
        }
        if !clean.starts_with("word/") {
            continue;
        }
        // Focus element-level telemetry on WML content & settings/styles/numbering parts.
        if clean.starts_with("word/theme/")
            || clean.starts_with("word/charts/")
            || clean.starts_with("word/diagrams/")
            || clean == "word/fontTable.xml"
            || clean == "word/webSettings.xml"
        {
            continue;
        }
        let Ok(root) = crate::xml::parse(data) else { continue };
        walk_audit(&root, None, &mut out);
    }
    Ok(out)
}

fn classify_part(path: &str) -> Option<&'static str> {
    if path.starts_with("word/diagrams/") {
        Some("diagrams (SmartArt)")
    } else if path.starts_with("word/embeddings/") {
        Some("embeddings (OLE)")
    } else if path.starts_with("word/charts/") {
        Some("charts")
    } else if path.starts_with("word/fonts/") {
        Some("embedded-fonts")
    } else if path.starts_with("word/activeX/") {
        Some("activeX")
    } else if path.starts_with("word/glossary/") {
        Some("glossary")
    } else if path.starts_with("customXml/") {
        Some("customXml")
    } else if path.contains("vbaProject") {
        Some("vba-macros")
    } else if path == "word/commentsExtended.xml" {
        Some("commentsExtended")
    } else if path == "word/commentsIds.xml" {
        Some("commentsIds")
    } else if path == "word/commentsExtensible.xml" {
        Some("commentsExtensible")
    } else if path == "word/footnotes.xml" {
        Some("footnotes")
    } else if path == "word/endnotes.xml" {
        Some("endnotes")
    } else if path.starts_with("word/header") || path.starts_with("word/footer") {
        Some("headers/footers")
    } else if path.starts_with("word/media/") {
        Some("media")
    } else {
        None
    }
}

fn walk_audit(el: &El, parent: Option<&str>, out: &mut PackageAudit) {
    out.total_tags += 1;
    if is_handled_tag(parent, &el.name) {
        out.handled_tags += 1;
    } else {
        let key = match parent {
            Some(p) => format!("{p}/{}", el.name),
            None => el.name.clone(),
        };
        *out.unhandled_tags.entry(key).or_insert(0) += 1;
    }
    // Skip recursing into opaque/deep DrawingML & OMML subtrees once their root is counted,
    // so the report focuses on actionable WordprocessingML/container gaps.
    if matches!(
        el.name.as_str(),
        "m:oMath" | "m:oMathPara" | "w:drawing" | "w:pict" | "w:rsids" | "w:latentStyles"
    ) {
        return;
    }
    for c in el.elements() {
        walk_audit(c, Some(&el.name), out);
    }
}

/// Elements that `quire-formats::docx::read` currently parses and models (or explicitly ignores as
/// non-visual authoring noise like `w:proofErr` / `w:bookmark*` / `w:lastRenderedPageBreak`).
fn is_handled_tag(parent: Option<&str>, name: &str) -> bool {
    // Root containers & structural wrappers
    if matches!(
        name,
        "w:document"
            | "w:body"
            | "w:background"
            | "w:hdr"
            | "w:ftr"
            | "w:footnotes"
            | "w:footnote"
            | "w:endnotes"
            | "w:endnote"
            | "w:comments"
            | "w:comment"
            | "w:styles"
            | "w:docDefaults"
            | "w:rPrDefault"
            | "w:pPrDefault"
            | "w:latentStyles"
            | "w:style"
            | "w:name"
            | "w:basedOn"
            | "w:next"
            | "w:link"
            | "w:semiHidden"
            | "w:hidden"
            | "w:unhideWhenUsed"
            | "w:uiPriority"
            | "w:qFormat"
            | "w:rsid"
            | "w:tblStylePr"
            | "w:numbering"
            | "w:abstractNum"
            | "w:num"
            | "w:abstractNumId"
            | "w:multiLevelType"
            | "w:lvl"
            | "w:lvlOverride"
            | "w:startOverride"
            | "w:start"
            | "w:numFmt"
            | "w:lvlText"
            | "w:lvlJc"
            | "w:suff"
            | "w:lvlRestart"
            | "w:isLgl"
            | "w:styleLink"
            | "w:numStyleLink"
            | "w:numIdMacAtCleanup"
            | "w:numPicBullet"
            | "w:nsid"
            | "w:tmpl"
            | "w:settings"
            | "w:p"
            | "w:pPr"
            | "w:r"
            | "w:rPr"
            | "w:t"
            | "w:delText"
            | "w:br"
            | "w:cr"
            | "w:tab"
            | "w:sym"
            | "w:noBreakHyphen"
            | "w:softHyphen"
            | "w:footnoteReference"
            | "w:endnoteReference"
            | "w:footnoteRef"
            | "w:endnoteRef"
            | "w:commentReference"
            | "w:commentRangeStart"
            | "w:commentRangeEnd"
            | "w:bookmarkStart"
            | "w:bookmarkEnd"
            | "w:hyperlink"
            | "w:fldSimple"
            | "w:fldChar"
            | "w:instrText"
            | "w:delInstrText"
            | "w:drawing"
            | "w:pict"
            | "w:object"
            | "mc:AlternateContent"
            | "mc:Choice"
            | "mc:Fallback"
            | "m:oMath"
            | "m:oMathPara"
            | "w:ins"
            | "w:del"
            | "w:moveFrom"
            | "w:moveTo"
            | "w:sdt"
            | "w:sdtPr"
            | "w:sdtEndPr"
            | "w:sdtContent"
            | "w:customXml"
            | "w:smartTag"
            | "w:dir"
            | "w:bdo"
            | "w:tbl"
            | "w:tblPr"
            | "w:tblGrid"
            | "w:gridCol"
            | "w:tr"
            | "w:trPr"
            | "w:tc"
            | "w:tcPr"
            | "w:sectPr"
            | "w:proofErr"
            | "w:lastRenderedPageBreak"
            | "w:separator"
            | "w:continuationSeparator"
            | "w:rsids"
            | "w15:commentsEx"
            | "w15:commentEx"
    ) {
        return true;
    }

    match parent {
        Some("w:pPr") => matches!(
            name,
            "w:pStyle"
                | "w:jc"
                | "w:ind"
                | "w:spacing"
                | "w:contextualSpacing"
                | "w:keepNext"
                | "w:keepLines"
                | "w:pageBreakBefore"
                | "w:widowControl"
                | "w:suppressLineNumbers"
                | "w:numPr"
                | "w:tabs"
                | "w:pBdr"
                | "w:shd"
                | "w:outlineLvl"
                | "w:bidi"
                | "w:framePr"
                | "w:pPrChange"
        ),
        Some("w:lvl") => name == "w:pStyle",
        Some("w:numPr") => matches!(name, "w:ilvl" | "w:numId"),
        Some("w:tabs") => name == "w:tab",
        Some("w:pBdr" | "w:tblBorders" | "w:tcBorders" | "w:pgBorders") => matches!(
            name,
            "w:top" | "w:left" | "w:start" | "w:bottom" | "w:right" | "w:end" | "w:between" | "w:insideH" | "w:insideV" | "w:tl2br" | "w:tr2bl"
        ),
        Some("w:rPr") => matches!(
            name,
            "w:rStyle"
                | "w:rFonts"
                | "w:b"
                | "w:bCs"
                | "w:i"
                | "w:iCs"
                | "w:u"
                | "w:strike"
                | "w:dstrike"
                | "w:caps"
                | "w:smallCaps"
                | "w:vanish"
                | "w:outline"
                | "w:shadow"
                | "w:rtl"
                | "w:vertAlign"
                | "w:color"
                | "w:highlight"
                | "w:shd"
                | "w:spacing"
                | "w:w"
                | "w:kern"
                | "w:position"
                | "w:sz"
                | "w:szCs"
                | "w:lang"
                | "w:noProof"
                | "w:rPrChange"
                | "w14:textOutline"
                | "w14:shadow"
        ),
        Some("w:tblPr") => matches!(
            name,
            "w:tblStyle"
                | "w:tblW"
                | "w:jc"
                | "w:tblInd"
                | "w:tblBorders"
                | "w:tblCellMar"
                | "w:tblLayout"
                | "w:shd"
                | "w:tblLook"
                | "w:tblStyleRowBandSize"
                | "w:tblStyleColBandSize"
                | "w:tblpPr"
        ),
        Some("w:tblCellMar" | "w:tcMar") => {
            matches!(name, "w:top" | "w:left" | "w:start" | "w:bottom" | "w:right" | "w:end")
        }
        Some("w:trPr") => matches!(
            name,
            "w:trHeight" | "w:tblHeader" | "w:cantSplit" | "w:cnfStyle" | "w:gridBefore" | "w:gridAfter"
        ),
        Some("w:tcPr") => matches!(
            name,
            "w:tcW"
                | "w:gridSpan"
                | "w:vMerge"
                | "w:tcBorders"
                | "w:shd"
                | "w:vAlign"
                | "w:textDirection"
                | "w:tcMar"
                | "w:cnfStyle"
        ),
        Some("w:sectPr") => matches!(
            name,
            "w:pgSz"
                | "w:pgMar"
                | "w:type"
                | "w:headerReference"
                | "w:footerReference"
                | "w:titlePg"
                | "w:pgNumType"
                | "w:cols"
                | "w:pgBorders"
                | "w:lnNumType"
                | "w:footnotePr"
                | "w:endnotePr"
        ),
        Some("w:cols") => name == "w:col",
        Some("w:settings") => matches!(
            name,
            "w:defaultTabStop"
                | "w:evenAndOddHeaders"
                | "w:mirrorMargins"
                | "w:gutterAtTop"
                | "w:footnotePr"
                | "w:endnotePr"
                | "w:compat"
                | "w:zoom"
                | "w:view"
                | "w:proofState"
                | "w:themeFontLang"
                | "w:clrSchemeMapping"
                | "w:decimalSymbol"
                | "w:listSeparator"
                | "w:trackRevisions"
                | "w:displayBackgroundShape"
        ),
        Some("w:footnotePr" | "w:endnotePr") => {
            matches!(name, "w:pos" | "w:numFmt" | "w:numStart" | "w:numRestart" | "w:footnote" | "w:endnote")
        }
        Some("w:compat") => matches!(
            name,
            "w:suppressTopSpacing" | "w:suppressTopSpacingWP" | "w:doNotExpandShiftReturn" | "w:compatSetting"
        ),
        _ => false,
    }
}
