//! Pages end where `quire_place::pages` says, which has every page break of the random documents
//! Word printed for it (`docs/research/word-text.md`).

use std::sync::Arc;

use quire_layout::*;
use quire_model::*;
use quire_place::LineBox;
use quire_place::pages::{self, paginate};

struct Random(u32);

impl Random {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

#[test]
fn pages_end_where_the_measured_rules_say() {
    let mut r = Random(2026);
    let mut breaks = 0;
    let mut engine = Engine::new();
    for case in 0..400 {
        let mode = [11, 12, 14, 15][case % 4];
        let mut d = Document::default();
        Arc::make_mut(&mut d.settings).compat_mode = mode;
        let area = 2400 + r.below(3000) as i32;
        let sect = Arc::make_mut(&mut d.final_section);
        sect.margin_bottom = sect.page_h - sect.margin_top - area;
        let next = 1 + r.below(4);
        let props: Vec<ParaProps> = (0..20 + r.below(20))
            .map(|_| ParaProps {
                line: Some(LineSpacing::Exact(200 + r.below(150) as i32)),
                space_before: Some(r.below(300) as i32),
                space_after: Some(r.below(300) as i32),
                keep_next: Some(r.one_in(next)),
                keep_lines: Some(r.one_in(3)),
                widow_control: Some(r.one_in(2)),
                page_break_before: Some(r.one_in(15)),
                ..Default::default()
            })
            .collect();
        d.body = props
            .iter()
            .map(|props| {
                let mut p = Paragraph::new(&"\n".repeat(r.below(9) as usize), Arc::default());
                p.props = props.clone();
                Block::para(p)
            })
            .collect();
        d.styles_changed();
        let layout = engine.layout(&d);
        let mut got = Vec::new();
        let mut lines: Vec<Vec<LineBox>> = vec![Vec::new(); props.len()];
        for (page, p) in layout.pages.iter().enumerate() {
            for it in &p.items {
                let Item::Para(pp) = it else { continue };
                for li in pp.lines.clone() {
                    got.push((page, pp.path[0], li));
                    lines[pp.path[0] as usize].push(pp.layout.lines[li as usize].parts);
                }
            }
        }
        let dots = |twips: Option<i32>| f64::from(twips.unwrap()) / 2.4;
        let paragraphs: Vec<pages::Paragraph> = props
            .iter()
            .zip(&lines)
            .map(|(p, lines)| pages::Paragraph {
                lines,
                before: dots(p.space_before),
                after: dots(p.space_after),
                widow_control: p.widow_control.unwrap(),
                keep_lines: p.keep_lines.unwrap(),
                keep_next: p.keep_next.unwrap(),
                page_break: p.page_break_before.unwrap(),
            })
            .collect();
        let rows = lines.iter().enumerate().flat_map(|(i, l)| (0..l.len()).map(move |li| (i as u32, li as u32)));
        let want: Vec<_> = paginate(&paragraphs, f64::from(area) / 2.4, mode == 15).iter().zip(rows).map(|(l, (i, li))| (l.page, i, li)).collect();
        breaks += layout.pages.len() - 1;
        assert_eq!(got, want, "case {case}, mode {mode}");
    }
    assert!(breaks > 1500, "{breaks}");
}
