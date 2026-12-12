//! A hopper's order, judged by a model of the studio's own query
//! (`reading-data.ts` `identitySql` with a hopper, other repo:
//! blygger-studio): `hi.added_at AS at` ordered `at DESC, source ASC, sub
//! ASC, id ASC`, where the studio's `added_at` is whole seconds and own
//! posts have `sub = ''`. The model builds that key from the generated
//! instant itself (it never parses what `cmp` parses), sorts by it, and the
//! laws compare.
//!
//! - H1: the order is a permutation of the hopper's members.
//! - H2: it is the studio's order: newest second first, then imported
//!   before own, then sub, then id; members with no time last.
//!
//! Limits: times are generated within 2001–2033 and spelled as the studio
//! and Burrow spell them (`Z` or `+00:00`, with or without milliseconds,
//! or another offset); a time that doesn't parse is modelled as unknown.

use proptest::prelude::*;

use super::*;

/// A generated member: its time (seconds, milliseconds, spelling), or none.
#[derive(Debug, Clone)]
struct Gen {
    at: Option<(i64, u32, u8)>,
    sub: String,
    id: String,
}

/// `secs` (unix, UTC) as `YYYY-MM-DDTHH:MM:SS`, by the civil-from-days
/// algorithm (H. Hinnant's), written here apart from the code under test.
fn civil(secs: i64) -> String {
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

fn spell(secs: i64, ms: u32, how: u8) -> String {
    match how % 4 {
        0 => format!("{}Z", civil(secs)),
        1 => format!("{}.{ms:03}Z", civil(secs)),
        2 => format!("{}.{ms:03}+00:00", civil(secs)),
        // The same instant at +02:00: it's an instant, not a string.
        _ => format!("{}.{ms:03}+02:00", civil(secs + 7200)),
    }
}

fn members() -> impl Strategy<Value = Vec<Gen>> {
    // Few distinct seconds, so ties are common.
    let at = proptest::option::weighted(
        0.9,
        (
            prop_oneof![
                Just(1_000_000_000i64),
                Just(1_000_000_001),
                Just(1_500_000_000),
                978_307_200i64..2_000_000_000
            ],
            0u32..1000,
            0u8..4,
        ),
    );
    let sub = prop_oneof![
        Just(OWN_SUBSCRIPTION.to_string()),
        Just("a".to_string()),
        Just("b9".to_string()),
        Just("Zz".to_string())
    ];
    let id = prop_oneof![
        Just("01".to_string()),
        Just("02".to_string()),
        Just("x".to_string()),
        "[a-z0-9]{1,4}"
    ];
    proptest::collection::vec((at, sub, id), 0..24).prop_map(|v| {
        let mut seen = std::collections::HashSet::new();
        v.into_iter()
            .filter(|(_, s, i)| seen.insert((s.clone(), i.clone())))
            .map(|(at, sub, id)| Gen { at, sub, id })
            .collect()
    })
}

/// The studio's sort key, from the generated instant.
fn studio_key(
    g: &Gen,
) -> (
    bool,
    std::cmp::Reverse<String>,
    &'static str,
    String,
    String,
) {
    let at = g.at.map(|(s, _, _)| civil(s));
    let own = g.sub == OWN_SUBSCRIPTION;
    (
        at.is_none(),
        std::cmp::Reverse(at.unwrap_or_default()),
        if own { "own" } else { "imported" },
        if own { String::new() } else { g.sub.clone() },
        g.id.clone(),
    )
}

fn run(gens: &[Gen]) -> Vec<(String, String)> {
    let spelled: Vec<(Option<String>, &Gen)> = gens
        .iter()
        .map(|g| (g.at.map(|(s, ms, h)| spell(s, ms, h)), g))
        .collect();
    let mut items: Vec<&(Option<String>, &Gen)> = spelled.iter().collect();
    sort(&mut items, |(at, g)| Member {
        added_at: at.as_deref(),
        sub: &g.sub,
        remote_id: &g.id,
    });
    items
        .iter()
        .map(|(_, g)| (g.sub.clone(), g.id.clone()))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    #[test]
    fn h1_the_order_is_a_permutation_of_the_members(gens in members()) {
        let mut got = run(&gens);
        let mut want: Vec<(String, String)> = gens.iter().map(|g| (g.sub.clone(), g.id.clone())).collect();
        got.sort();
        want.sort();
        prop_assert_eq!(got, want);
    }

    #[test]
    fn h2_the_order_is_the_studios(gens in members()) {
        let mut model: Vec<&Gen> = gens.iter().collect();
        model.sort_by_key(|g| studio_key(g));
        let want: Vec<(String, String)> = model.iter().map(|g| (g.sub.clone(), g.id.clone())).collect();
        prop_assert_eq!(run(&gens), want);
    }
}

#[test]
fn a_post_put_in_last_goes_on_top_whatever_its_own_date() {
    // Three members put in oldest, newest, middle (the 0.33 audit's
    // scenario): the hopper lists them by when they went in.
    let gens = vec![
        Gen {
            at: Some((1_700_000_100, 0, 1)),
            sub: "s".into(),
            id: "oldest-post".into(),
        },
        Gen {
            at: Some((1_700_000_300, 0, 1)),
            sub: "s".into(),
            id: "newest-post".into(),
        },
        Gen {
            at: Some((1_700_000_200, 0, 1)),
            sub: "s".into(),
            id: "middle-post".into(),
        },
    ];
    let ids: Vec<String> = run(&gens).into_iter().map(|(_, i)| i).collect();
    assert_eq!(ids, ["newest-post", "middle-post", "oldest-post"]);
}

#[test]
fn ties_within_a_second_put_imported_first_then_sub_then_id() {
    let at = |ms| Some((1_700_000_000, ms, 1));
    let gens = vec![
        Gen {
            at: at(900),
            sub: OWN_SUBSCRIPTION.into(),
            id: "a".into(),
        },
        Gen {
            at: at(100),
            sub: "s2".into(),
            id: "b".into(),
        },
        Gen {
            at: at(500),
            sub: "s1".into(),
            id: "z".into(),
        },
        Gen {
            at: at(0),
            sub: "s1".into(),
            id: "c".into(),
        },
    ];
    assert_eq!(
        run(&gens),
        [
            ("s1".into(), "c".into()),
            ("s1".into(), "z".into()),
            ("s2".into(), "b".into()),
            (OWN_SUBSCRIPTION.to_string(), "a".to_string())
        ]
    );
}
