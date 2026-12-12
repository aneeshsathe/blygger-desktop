//! blyg-web's `enc` (the one the paths the page sends are built with)
//! gives what the shared table says (`oracles/enc-vectors.json`). The web
//! oracles' JS model of `enc` is checked against the same table, and so is
//! blyg-core's copy, so a change to any of the three shows.

#[derive(serde::Deserialize)]
struct Table {
    vectors: Vec<(String, String)>,
}

#[test]
fn enc_gives_what_the_shared_table_says() {
    let t: Table = serde_json::from_str(include_str!("../oracles/enc-vectors.json")).unwrap();
    assert!(t.vectors.len() > 20, "the table has its rows");
    for (id, want) in &t.vectors {
        assert_eq!(&blyg_web::api::enc(id), want, "enc({id:?})");
    }
}
