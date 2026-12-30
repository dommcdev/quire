use quire_layout::print::Rule;
use quire_model::Rgb;
use quire_place::pdf::Page;

#[test]
fn single_borders_on_letter() {
    // Word 16.0.20729, mode 15, 600 dpi. Two 2400-twip columns, 1440-twip
    // margins, sz=4, 300-twip lines. PDF `re` operands in drawing order.
    let page = Page::new(12240.0, 15840.0);
    let mut rects = Vec::new();
    let mut draw = |rule: Rule, x, w, h| {
        rule.bars(x, 72.0, w, h, Rgb::BLACK, |bar| {
            rects.push(page.bar_f32(bar.edges))
        });
    };
    draw(
        Rule::Join {
            offset: 0.25,
            corner: true,
        },
        72.0,
        0.5,
        0.5,
    );
    draw(
        Rule::Across {
            offset: 0.25,
            left: 0.5,
            right: 0.5,
            bottom: false,
        },
        72.25,
        120.0,
        0.5,
    );
    draw(
        Rule::Join {
            offset: 120.25,
            corner: false,
        },
        192.0,
        0.5,
        0.5,
    );
    draw(
        Rule::Down {
            offset: 0.25,
            top: 0.5,
            bottom: 0.0,
            corner: true,
        },
        72.0,
        0.5,
        15.5,
    );
    assert_eq!(
        rects,
        [
            [72.024, 719.52, 0.48, 0.48],
            [72.024, 719.52, 0.48, 0.48],
            [72.504, 719.52, 119.54, 0.48],
            [192.05, 719.52, 0.48, 0.48],
            [72.024, 704.5, 0.48, 15.024],
        ]
    );
}
