//! --- title marks --- A title's struck, raised, lowered and highlighted
//! words as styles (studio 0.80: "views render posts as written", entry
//! titles "keep a heading's formatting"), by markdown-it's rules: `~~a~~`
//! strike, `==a==` mark, `^a^` and `~a~` only without spaces inside
//! (markdown-it-sup/-sub). What a post is written with (`plain_title`)
//! keeps the marks as typed.

use super::{plain_title, plain_title_read, title_parses, title_spans, title_spans_read};
use blyg_render::Span;

/// Spans written back compactly: `S[struck]`, `^[sup]`, `_[sub]`,
/// `=[mark]`, plain text as is.
fn show(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|s| {
            let mut t = s.text.clone();
            for (on, tag) in [(s.mark, '='), (s.sub, '_'), (s.sup, '^'), (s.strike, 'S')] {
                if on {
                    t = format!("{tag}[{t}]");
                }
            }
            t
        })
        .collect()
}

fn read(md: &str) -> String {
    show(&title_spans_read(md).unwrap_or_default())
}

#[test]
fn a_titles_marks_are_styles() {
    assert_eq!(read("Low ~~tide~~ water"), "Low S[tide] water");
    assert_eq!(read("x^2^ grows"), "x^[2] grows");
    assert_eq!(read("H~2~O at sea"), "H_[2]O at sea");
    assert_eq!(read("Bells at ==noon=="), "Bells at =[noon]");
    assert_eq!(read("# ==Big== news\n\nbody"), "=[Big] news");
    // Nested: struck words with a highlight inside.
    assert_eq!(read("~~old ==news==~~ now"), "S[old ]S[=[news]] now");
    // The first own line, as plain_title picks it.
    assert_eq!(
        read("![[0a1b2c3d4e5f6g7h8j9k0m1n2p]]\n> theirs ~~x~~\n\nMine ~~struck~~"),
        "Mine S[struck]"
    );
}

#[test]
fn marks_follow_markdown_its_rules() {
    // Raised and lowered text takes no spaces inside.
    assert_eq!(read("a ^b c^ d"), "a ^b c^ d");
    assert_eq!(read("a ~b c~ d"), "a ~b c~ d");
    // A strike or mark opens only before a word and closes only after one.
    assert_eq!(read("a ~~ b~~ c"), "a ~~ b~~ c");
    assert_eq!(read("x == y"), "x == y");
    assert_eq!(read("x == y == z"), "x == y == z");
    // No closer: the marks are text.
    assert_eq!(read("~~open only"), "~~open only");
    assert_eq!(read("2^10"), "2^10");
    // Whitespace inside a strike collapses as the rest of a title does.
    assert_eq!(read("~~a   b~~"), "S[a b]");
}

#[test]
fn code_keeps_its_marks_as_text() {
    assert_eq!(read("`~~x~~` and ~~y~~"), "~~x~~ and S[y]");
    assert_eq!(read("``a ^b^ c`` d"), "a ^b^ c d");
}

#[test]
fn formulas_stay_as_they_were() {
    // Read: the formula as the text it says, its `^` not a mark.
    assert_eq!(
        read("Euler $e^{i\\pi}$ and ~~old~~"),
        format!(
            "Euler {} and S[old]",
            plain_title_read("$e^{i\\pi}$").unwrap()
        )
    );
    // Written: the formula as its TeX.
    assert_eq!(
        show(&title_spans("Let $x^2$ be ~~it~~").unwrap()),
        "Let x^2 be S[it]"
    );
}

#[test]
fn nothing_of_ones_own_is_no_title() {
    assert_eq!(title_spans_read("> quoted ~~line~~"), None);
    assert_eq!(title_spans_read(""), None);
}

/// What is written into a post (a quote's label), and what the web's
/// `title_html` matches against, keeps the marks as typed.
#[test]
fn written_titles_keep_the_marks_as_typed() {
    assert_eq!(
        plain_title("Low ~~tide~~ water, H~2~O at ==noon==, x^2^").as_deref(),
        Some("Low ~~tide~~ water, H~2~O at ==noon==, x^2^")
    );
    assert_eq!(
        plain_title_read("Low ~~tide~~ water").as_deref(),
        Some("Low ~~tide~~ water")
    );
}

/// The parse is counted where it is done, so a cache in front of it can
/// be shown to save it.
#[test]
fn each_parse_is_counted() {
    let before = title_parses();
    let _ = title_spans_read("One ~~two~~");
    let _ = title_spans("Three");
    assert_eq!(title_parses() - before, 2);
}
