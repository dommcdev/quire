//! How the instances of one list definition count together (labels measured in Word).

use quire_model::numbering::*;
use quire_model::*;

/// Labels of paragraphs `instance.level`, for a definition `1.` `1.a.` `1.a.i.` with these instances:
/// 1 plain, 3 starting its first level at 5, 4 its second at 4, 6 all at 7, 7 redefining the first
/// as `(1)` from 3, 8 the same with a start override of 9.
fn labels(items: &str) -> String {
    let level = |i: u8, text: &str, start| {
        let mut l = Level::new(i, [NumFormat::Decimal, NumFormat::LowerLetter, NumFormat::LowerRoman][i as usize].clone(), text, 720, 720);
        l.start = start;
        l
    };
    let mut n = Numbering::default();
    let plain = n.add_list(ListKind::Numbered);
    let a = n.num(plain).unwrap().abstract_id;
    n.abstracts.iter_mut().find(|x| x.id == a).unwrap().levels = vec![level(0, "%1.", 1), level(1, "%1.%2.", 1), level(2, "%1.%2.%3.", 1)];
    let start = |ilvl, s| LevelOverride { ilvl, start: Some(s), level: None };
    let own = |s| vec![LevelOverride { ilvl: 0, start: s, level: Some(level(0, "(%1)", 3)) }];
    n.nums = [(1, vec![]), (3, vec![start(0, 5)]), (4, vec![start(1, 4)]), (6, (0..3).map(|i| start(i, 7)).collect()), (7, own(None)), (8, own(Some(9)))]
        .into_iter()
        .map(|(id, overrides)| Num { id, abstract_id: a, overrides })
        .collect();
    let mut c = Counter::default();
    items
        .split(' ')
        .map(|i| {
            let (id, l) = i.split_once('.').unwrap();
            c.next(&n, NumRef { num_id: id.parse().unwrap(), level: l.parse().unwrap() }).unwrap()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn instances_share_a_count_and_restart_it_once() {
    assert_eq!(labels("1.0 1.0 3.0 3.0 1.0 3.0 1.1"), "1. 2. 5. 6. 7. 8. 8.a.");
    assert_eq!(labels("1.0 1.1 1.1 4.1 4.1 1.1 1.0 4.1 4.0 4.1"), "1. 1.a. 1.b. 1.d. 1.e. 1.f. 2. 2.a. 3. 3.d.");
    // One use of any of its overrides is all an instance gets...
    assert_eq!(labels("1.0 6.1 1.0 1.1 1.2 6.2 6.0 6.1"), "1. 1.g. 2. 2.a. 2.a.i. 2.a.ii. 3. 3.g.");
    // ...but a level without one doesn't use it up.
    assert_eq!(labels("3.1 3.0 3.0"), "1.a. 5. 6.");
    // Levels skipped show the start they had, and go on from the instance's.
    assert_eq!(labels("6.2 6.1 6.0"), "1.a.vii. 1.h. 8.");
    assert_eq!(labels("6.0 1.2 1.1"), "7. 7.g.vii. 7.b.");
}

#[test]
fn a_redefined_level_restarts_only_with_a_start_override() {
    assert_eq!(labels("1.0 7.0 7.0 1.0 8.0 8.0 1.0"), "1. (2) (3) 4. (3) (4) 5.");
}
