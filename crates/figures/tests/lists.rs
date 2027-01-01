//! The lists of what exists, on an invented bakery: its shops and its owners.

#![forbid(unsafe_code)]

use cgsr_figures::{Lists, Place};

const BAKERY: &str = r#"
shop = [{ id = "alder", name = "Alder" }, { id = "birch", name = "Birch" }]
owner = [{ id = "quince", name = "Quince Example", shop = ["alder", "birch"] },
         { id = "medlar", name = "Medlar Example", shop = ["birch"] }]
"#;

fn read(source: &str) -> Result<Lists, Vec<String>> {
    let table: toml::Table = source.parse().unwrap();
    Lists::read(&table, &["owner", "shop"])
        .map_err(|faults| faults.iter().map(ToString::to_string).collect())
}

fn faults_of(old: &str, new: &str) -> Vec<String> {
    assert!(BAKERY.contains(old), "no {old}");
    read(&BAKERY.replacen(old, new, 1)).expect_err("no fault")
}

fn places(source: &str) -> Vec<String> {
    let lists = read(source).unwrap();
    lists.places().iter().map(Place::to_string).collect()
}

#[test]
fn a_place_is_each_entry_and_each_that_it_names_of_another() {
    assert_eq!(
        places(BAKERY),
        [
            "{shop=alder}",
            "{shop=birch}",
            "{owner=quince, shop=alder}",
            "{owner=quince, shop=birch}",
            "{owner=medlar, shop=birch}",
        ]
    );
}

#[test]
fn an_entry_that_has_none_of_the_others_still_exists() {
    let places = places(&BAKERY.replace("shop = [\"birch\"]", "shop = []"));
    assert!(places.contains(&"{owner=medlar}".to_owned()), "{places:?}");
}

#[test]
fn the_entries_are_given_with_their_names_in_the_order_of_their_list() {
    let lists = read(BAKERY).unwrap();
    let names: Vec<(&str, &str)> = lists
        .entries("owner")
        .iter()
        .map(|entry| (entry.id.as_str(), entry.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [("quince", "Quince Example"), ("medlar", "Medlar Example")]
    );
    assert_eq!(lists.entries("month"), []);
    let all: Vec<&str> = lists.iter().map(|(dimension, _)| dimension).collect();
    assert_eq!(all, ["owner", "owner", "shop", "shop"]);
}

#[test]
fn keys_that_are_no_dimension_are_the_callers() {
    read(&format!("blueprint = \"monthly@1\"\n{BAKERY}")).unwrap();
}

#[test]
fn every_dimension_has_a_list_and_it_may_be_empty() {
    assert_eq!(
        read("shop = []").expect_err("no fault"),
        ["owner: write the list: owner = [{ id = \"..\", name = \"..\" }]"]
    );
    let lists = read("shop = []\nowner = []").unwrap();
    assert_eq!(lists.places(), []);
    assert_eq!(lists.entries("shop"), []);
}

#[test]
fn an_entry_has_an_id_of_its_own_and_a_name_and_no_key_it_does_not_take() {
    for (new, said) in [
        ("\"Birch\"", "shop 2: write { id = \"..\", name = \"..\" }"),
        ("{ name = \"Birch\" }", "shop 2: write its id = \"..\""),
        ("{ id = \"birch\" }", "shop 2: write its name = \"..\""),
        (
            "{ id = \"a birch\", name = \"Birch\" }",
            "shop 2: \"a birch\" is no id: letters, digits, `-`, `_`",
        ),
        (
            "{ id = \"alder\", name = \"Birch\" }",
            "shop 2: `alder` stands twice: give each its own",
        ),
        (
            "{ id = \"birch\", name = \"Birch\", ownr = [] }",
            "shop 2.ownr: unknown field; an entry takes id, name, owner",
        ),
    ] {
        let faults = faults_of("{ id = \"birch\", name = \"Birch\" }", new);
        assert!(faults.iter().any(|f| f == said), "no {said} in {faults:?}");
    }
}

#[test]
fn every_entry_of_a_list_says_which_of_another_it_has() {
    assert_eq!(
        faults_of(", shop = [\"birch\"]", ""),
        ["owner medlar.shop: write shop = [\"..\"]; an empty list says there is none"]
    );
}

#[test]
fn an_entry_names_only_what_is_listed() {
    assert_eq!(
        faults_of("shop = [\"birch\"]", "shop = [\"beech\"]"),
        ["owner medlar.shop: \"beech\" is no shop of this file"]
    );
}

#[test]
fn a_list_that_is_named_names_none_itself() {
    let faults = faults_of(
        "name = \"Alder\" }",
        "name = \"Alder\", owner = [\"quince\"] }",
    );
    assert!(
        faults.contains(
            &"owner: names `shop`, whose entries name `owner` themselves: write which goes with which in one list only"
                .to_owned()
        ),
        "{faults:?}"
    );
}

#[test]
fn a_dimension_cannot_be_called_like_a_key_of_every_entry() {
    let table: toml::Table = "id = []".parse().unwrap();
    let faults = Lists::read(&table, &["id"]).expect_err("no fault");
    assert_eq!(faults[0].at, "id");
}
