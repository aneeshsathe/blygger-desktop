//! Sample HTML is what a blyg would serve. A blyg bakes its directives
//! (`[[id]]`, `![[id]]`, `[[+ …]]`) into links and quotes before it
//! publishes, so served `content_html` never shows one outside code. Sample
//! rows that did (a burst thread's raw `![[…]]` in `fake/background_seed.rs`,
//! fixed in 6d7ad13) made the Reader show what no studio ever sends.

use super::*;

/// `html` with every `<code>…</code>` and `<pre>…</pre>` span removed: a
/// directive inside code is text, and stays.
fn outside_code(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    loop {
        let next = ["<code", "<pre"]
            .iter()
            .filter_map(|open| rest.find(open).map(|at| (at, *open)))
            .min();
        let Some((at, open)) = next else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..at]);
        let close = if open == "<code" { "</code>" } else { "</pre>" };
        match rest[at..].find(close) {
            Some(end) => rest = &rest[at + end + close.len()..],
            None => return out,
        }
    }
}

/// Every served `content_html` the sample blyg holds, named for the message:
/// the reading list, the Background lens, and each row's pinned versions.
fn served_html(b: &FakeBackend) -> Vec<(String, String)> {
    let mut rows = b.reading();
    rows.extend(b.background_reading());
    let mut html = Vec::new();
    for r in &rows {
        html.push((format!("reading {}", &*r.remote_id), r.content_html.clone()));
        for v in b
            .remote_versions(&r.subscription_id, &r.remote_id)
            .unwrap_or_default()
            .into_iter()
            .filter(|v| v.pinned)
        {
            if let Ok(p) = b.remote_pinned(&r.subscription_id, &r.remote_id, v.version) {
                html.push((
                    format!("pinned v{} of {}", v.version, &*r.remote_id),
                    p.content_html,
                ));
            }
        }
    }
    html
}

#[test]
fn sample_html_has_no_raw_brackets() {
    let b = FakeBackend::with_timing(Timing::instant());
    b.set_read_extensions(true);
    let html = served_html(&b);
    assert!(
        html.iter().any(|(_, h)| !h.is_empty()),
        "the walk found no sample HTML"
    );
    let raw: Vec<String> = html
        .iter()
        .filter(|(_, h)| outside_code(h).contains("[["))
        .map(|(what, h)| format!("{what}:\n{h}"))
        .collect();
    assert!(
        raw.is_empty(),
        "sample HTML a blyg would have baked still shows a raw `[[`, `![[` or `[[+` \
         outside code; render it through blyg-render (`bake_quotes` in the reading \
         seed) as a blyg does:\n\n{}",
        raw.join("\n\n")
    );
}

#[test]
fn outside_code_keeps_text_and_drops_code() {
    assert_eq!(
        outside_code("<p>a <code>[[x]]</code> b</p><pre>![[y]]</pre>c"),
        "<p>a  b</p>c"
    );
    assert!(outside_code("<p>![[01k211n0burst]]</p>").contains("[["));
}
