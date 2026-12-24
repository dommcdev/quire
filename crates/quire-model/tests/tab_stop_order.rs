//! Tab stops out of order keep it, and a style's are merged with a paragraph's as if both were
//! sorted. Each case is where Word put the text after each tab.
use quire_model::*;

fn merged(style: &[i32], own: &[(i32, TabAlign)]) -> Vec<i32> {
    let stop = |pos, align| TabStop { pos, align, leader: TabLeader::None };
    let base: Vec<_> = style.iter().map(|&p| stop(p, TabAlign::Left)).collect();
    let over: Vec<_> = own.iter().map(|&(p, a)| stop(p, a)).collect();
    let stops = merge_tabs(&base, &over);
    // Where tabs go, one after the other.
    let mut at = 0;
    std::iter::from_fn(|| {
        at = stops.iter().map(|t| t.pos).find(|&p| p > at)?;
        Some(at)
    })
    .collect()
}

#[test]
fn tabs_go_to_the_first_stop_past_them_in_the_files_order() {
    let own = |own: &[i32]| own.iter().map(|&p| (p, TabAlign::Left)).collect::<Vec<_>>();
    assert_eq!(merged(&[], &own(&[2000, 5000, 7000])), [2000, 5000, 7000]);
    assert_eq!(merged(&[], &own(&[5000, 2000, 7000])), [5000, 7000]);
    assert_eq!(merged(&[], &own(&[7000, 5000, 2000])), [7000]);
    assert_eq!(merged(&[], &own(&[2000, 7000, 5000])), [2000, 7000]);
    let style = [5000, 2000, 7000];
    assert_eq!(merged(&style, &[]), [5000, 7000]);
    assert_eq!(merged(&style, &own(&[1000])), [1000, 5000, 7000]);
    assert_eq!(merged(&style, &own(&[6000])), [5000, 6000, 7000]);
    assert_eq!(merged(&style, &own(&[3000])), [3000, 5000, 7000]);
    assert_eq!(merged(&style, &own(&[8000, 3000])), [5000, 7000, 8000]);
    assert_eq!(merged(&style, &own(&[3000, 1000, 6000])), [3000, 5000, 6000, 7000]);
    assert_eq!(merged(&style, &own(&[2000])), [2000, 5000, 7000]);
    assert_eq!(merged(&style, &[(5000, TabAlign::Clear)]), [2000, 7000]);
}
