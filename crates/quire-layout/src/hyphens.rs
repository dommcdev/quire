//! Where Word hyphenates English words differently from the TeX patterns, as patterns of the same
//! kind on top of them: `reasona-ble` and `serv-ers`, but not `informa-tion` or `name-space`.
//! Measured in Word with some 7000 words, each in columns of every width.
use std::collections::HashMap;
use std::sync::LazyLock;

/// Letters (`.` is a word's end) with a level at the places they decide on: the highest level of
/// all patterns in a word counts, odd ones allow a hyphen and even ones don't.
const PATTERNS: &str = ".add7ing. .al6thou .alt7houg .an3y .ar3c .ar7abic .be7love .co7vers .col3 .cop6ylef .cov6ers. \
    .det7rime .dom7inic .ech3 .ed7ited .ed7itin .es7topp .ff4 .fu6elin .ge7neri .gra7tis. .im5a \
    .in3it .law7yer. .leg7acy. .lev3 .lib2 .lo4g .low6erro .mac7ros. .me7dium .mem6ory. .men5 \
    .met7amor .mi6das. .on6line .ori6gin. .pa5te .par7ser. .pig7sty. .pol7icie .pro6vidi .pro7curi \
    .pro7spec .prom3i .ra7ther .re2comp .re5po .re7titl .rec7ord. .rec7ords .ret7roac .rev6date \
    .saf7est. .sim6ply. .st6able .std6out. .ta6bleb .ta7les. .tel5e .tex6tboo .un5a .un7ions \
    .val7uabl .var6iety .we2 .web7kit. 2blo 2dard 2data 2def. 2itio 2mult 2tant 2utio 3ble. 3dec \
    3dire 3gat 3gre 3lon 3ogie 3renth 3see 3star 3zat 4bb 4bc 4blis 4edge. 4gri 4m5atu 4mix 4ode \
    4pag 4peg 4ployq 4pus 4rof 4tool 4tran. 5a5char4 5apta 5cinc 5cl 5cordi 5dato 5depo 5er5an \
    5finin 5gal 5gex 5gram 5gui 5idl 5lent 5matio 5nan 5nog 5spon 5taba 5tile 5ton 5try 5versa a2s3u \
    a2tic a2ver a3b a3no a4bo a4lon a4m5et a5num a5to a5va a5vo ack4o acko7verf af5f ag5ers ain4te \
    al5is all2 all5er am5l aphi2 ar3r ar5ag at5ut avor7ite. axim3 b3ute b5g b5lig2 b5v bav2 bel5e \
    bile2 bool3 brar7ies. bsid5 bso5 bthe2 buff3e but2i c2k c4a c4d c5ad c5ers c5ipe c5it ca5v cat3e \
    ccep6tanc ccor6danc chni6cal. ciden2 ck4en ck4r clar7ator clas7ses. cop3 copy6left cord7ance \
    cpu4 crea6ting cuss7ing. d3ar d5s de3let di5a dith5 do4mi domi7nic. dri2 driv7ers. e2sam2 e2spa \
    e3pen2 e3ry e4fini e4out e4v5oc e5fers e5mod e5om e5us eaf5 eap5 eb4c ec3rem econ6dari ef5era \
    ei5ni4 el5i5nu en2d3an en5al enda4m endi6anne eo2ra eor3d ep5ara ep5lic epend3 erse7bloc et2s \
    etro7acti eu5r evre6mark ew5l ex3 ey4c f2b f5icate fi4ce fill6ing. folk6tale fron6tend g2c g3uo \
    ga4n5 ge2t hant7abil heti6cal. hib3 hich7ever hw2 i2bo i2cod i3as i3ba i3er i4cas i4i i4su i5at \
    i5pl i5so ib5er icro5 im5er ime4s imen6tal. inva7lid. io2n ip4to ip5s ipe3 ir5t2 irec6tive is5ua \
    iter6albl k4si l4h le5bl lede6vice li3en li4bl lin3en ll3ing lor3 lt5ant ltera5 lu4g m3ic \
    mage7magi mcde6vitt meas6ures milli5 ml2 mo2n mobi7lede mon3o mon5i mput6ing. n3ien n4tativ n5so \
    na5w ne3o nform5an ng5es non3 ns5c nsis2 nteg7rity nti3ali nu5i nve2 o3ce o3s2ite o5rea o5vid \
    oad4a4 ocess2 od3er ode4s ol3y omep7age. ompu7ting on3ar on4de onfor4 oog3 or3iz ork5 orma2tio \
    ort5e ov3en over7view ower6alph ox5 pad5 para6tus. pend6entl phil7osop ppli7cabl prec7eden \
    prie7tary prop6erly pt4a pt4s py5t qm2 qt2 quit6able r2ia r4op rans6port rans7luce raph6ics. \
    re2siz re3w rea3ti rec5r reli7ance ric4tio rka5 rm5w rol5ler rows7ers. rpho7ses. rran7ties \
    rtun7ist. run4t rv5er sar4 sb4 se4d se4tu sent7ativ sim5 soft6floa st4d stom3 stop7page sub5 \
    t3able t3m t3t t4cu tall6ing. tand6alon tart6dir. tas4 tc2 te4c tego7ries tho2 tion6body to3d \
    to3po togra4 torm7ier. tr2 trib6tion trib7utin ttri4 ttrib5 type6defs u4plo u4til. u5nit u5rab \
    u5rie uali6zati ubli6cly. ue5ri ug2i ull5 un3in un5ter unda7ries ursu7ant. user2 van2 var3 \
    vnum6ber. vs4 ws4c xi2mi xis2 xist3 xtra6vaga y3a z2ab";

/// The longest pattern's letters.
const LONGEST: usize = 8;

/// Each pattern's letters with its (place, level)s.
static LEVELS: LazyLock<HashMap<String, Vec<(usize, u8)>>> = LazyLock::new(|| {
    let pattern = |p: &str| {
        let (mut letters, mut levels) = (String::new(), vec![]);
        for c in p.chars() {
            match c.to_digit(10) {
                Some(n) => levels.push((letters.len(), n as u8)),
                None => letters.push(c),
            }
        }
        (letters, levels)
    };
    PATTERNS.split_ascii_whitespace().map(pattern).collect()
});

/// The places where Word hyphenates the English `word`, given those of the TeX patterns.
pub fn english(word: &str, tex: &[usize]) -> Vec<usize> {
    if !word.is_ascii() {
        return tex.to_vec();
    }
    let dotted = format!(".{}.", word.to_ascii_lowercase());
    let mut levels = vec![0u8; dotted.len() + 1];
    tex.iter().for_each(|&i| levels[i + 1] = 1);
    for from in 0..dotted.len() {
        for to in from + 1..=dotted.len().min(from + LONGEST) {
            for &(at, level) in LEVELS.get(&dotted[from..to]).into_iter().flatten() {
                levels[from + at] = levels[from + at].max(level);
            }
        }
    }
    // At least two letters stay before a hyphen and three go after it.
    (2..word.len().saturating_sub(2)).filter(|&i| levels[i + 1] % 2 == 1).collect()
}
