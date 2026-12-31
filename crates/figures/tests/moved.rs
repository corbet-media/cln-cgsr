//! What asks for a reason from one month to the next.

#![forbid(unsafe_code)]

use cgsr_figures::{At, Decimal, Figure, Place, Rules, moved, read};

/// No line of a list, to compare with.
const NONE: [&str; 0] = [];

/// Alder's and Birch's takings ask above 5 percent, their returns above 2 points, the
/// loaves above either, and the visitors never.
const RULES: &str = r#"
dimensions = { shop = "open", month = "open" }
figure.takings = { label = "Takings", unit = "EUR", digits = 0, by = ["shop", "month"], why_relative = 5 }
figure.returns = { label = "Returns", unit = "%", digits = 0, by = ["shop", "month"], why_by = 2 }
figure.loaves = { label = "Loaves sold", unit = "loaves", digits = 0, by = ["shop", "month"], why_relative = 10, why_by = 50 }
figure.visitors = { label = "Visitors", unit = "persons", digits = 0, by = ["shop", "month"] }
"#;

fn rules() -> Rules {
    toml::from_str(RULES).unwrap()
}

fn unit_of(name: &str) -> &'static str {
    match name {
        "takings" => "EUR",
        "returns" => "%",
        "loaves" => "loaves",
        _ => "persons",
    }
}

/// One line of a file; an empty shop or month holds for all of them.
fn figure(name: &str, shop: &str, month: &str, value: &str) -> Figure {
    let place = [("shop", shop), ("month", month)]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .collect();
    Figure {
        name: name.into(),
        place,
        value: Decimal::from_str_exact(value).unwrap(),
        unit: unit_of(name).into(),
        source: "log".into(),
        line: 2,
    }
}

fn before(name: &str, value: &str) -> Figure {
    figure(name, "alder", "2031-04", value)
}

fn now(name: &str, value: &str) -> Figure {
    figure(name, "alder", "2031-05", value)
}

fn asks(name: &str, was: &str, is: &str) -> bool {
    let moved = moved(&rules(), "month", &[before(name, was)], &[now(name, is)]).unwrap();
    assert_eq!(moved.new, Vec::new());
    !moved.asks.is_empty()
}

/// Each asked figure as `name place before -> now`.
fn said(before: &[Figure], now: &[Figure]) -> Vec<String> {
    moved(&rules(), "month", before, now)
        .unwrap()
        .asks
        .iter()
        .map(|c| format!("{} {} {} -> {}", c.at.name, c.at.place, c.before, c.now))
        .collect()
}

fn new(before: &[Figure], now: &[Figure]) -> Vec<String> {
    moved(&rules(), "month", before, now)
        .unwrap()
        .new
        .iter()
        .map(|At { name, place }| format!("{name} {place}"))
        .collect()
}

#[test]
fn an_asked_figure_is_given_with_its_name_its_place_without_the_month_and_both_values() {
    assert_eq!(
        said(&[before("takings", "3900.0")], &[now("takings", "4312.7")]),
        ["takings {shop=alder} 3900.0 -> 4312.7"]
    );
}

#[test]
fn more_than_why_by_asks_and_exactly_why_by_does_not() {
    assert!(asks("returns", "6.2", "4.1"));
    assert!(!asks("returns", "6.2", "4.2"));
    assert!(!asks("returns", "4.2", "6.2"));
    assert!(asks("returns", "4.2", "6.2001"));
}

#[test]
fn more_than_why_relative_percent_of_the_value_before_asks_and_exactly_that_does_not() {
    assert!(!asks("takings", "4000", "4200"));
    assert!(asks("takings", "4000", "4200.001"));
    assert!(!asks("takings", "4000", "3800"));
    assert!(asks("takings", "4000", "3799.999"));
}

#[test]
fn the_percentage_is_of_the_value_before_not_of_the_value_now() {
    // 5 of 100 is exactly the limit, 5 of 95 would be more than it.
    assert!(!asks("takings", "100", "95"));
    // 5 of 95 is more than it, 5 of 100 would not be.
    assert!(asks("takings", "95", "100"));
}

#[test]
fn a_negative_value_before_counts_with_its_size() {
    assert!(!asks("takings", "-4000", "-4200"));
    assert!(asks("takings", "-4000", "-4201"));
}

#[test]
fn from_zero_to_anything_else_asks_whatever_the_percentage_says() {
    assert!(asks("takings", "0", "0.001"));
    assert!(asks("takings", "0", "-1"));
    assert!(!asks("takings", "0", "0.00"));
}

#[test]
fn either_limit_is_enough() {
    // 40 of 100 is above 10 percent, below 50.
    assert!(asks("loaves", "100", "140"));
    // 60 of 1000 is below 10 percent, above 50.
    assert!(asks("loaves", "1000", "1060"));
    assert!(!asks("loaves", "1000", "1050"));
}

#[test]
fn a_figure_without_a_limit_never_asks() {
    assert!(!asks("visitors", "0", "100000"));
}

#[test]
fn the_values_are_compared_as_handed_in_not_as_shown() {
    // Shown with no digits: 6 and 4, apart by exactly 2.
    assert!(asks("returns", "6.4", "3.6"));
    // Exactly 2 apart as handed in.
    assert!(!asks("returns", "6.5", "4.5"));
}

#[test]
fn without_a_value_before_nothing_is_asked_and_the_figure_is_listed_as_new() {
    let first = [now("takings", "4312.7"), now("returns", "0")];
    assert_eq!(said(&[], &first), NONE);
    assert_eq!(
        new(&[], &first),
        ["returns {shop=alder}", "takings {shop=alder}"]
    );
    let birch = [
        now("takings", "4000"),
        figure("takings", "birch", "2031-05", "3988"),
    ];
    assert_eq!(said(&[before("takings", "4000")], &birch), NONE);
    assert_eq!(
        new(&[before("takings", "4000")], &birch),
        ["takings {shop=birch}"]
    );
}

#[test]
fn a_value_that_held_for_all_shops_is_compared_with_each_shop_now() {
    let was = [figure("returns", "", "2031-04", "7")];
    let is = [
        now("returns", "6"),
        figure("returns", "birch", "2031-05", "1"),
    ];
    assert_eq!(said(&was, &is), ["returns {shop=birch} 7 -> 1"]);
    assert_eq!(new(&was, &is), NONE);
}

#[test]
fn a_value_that_now_holds_for_all_shops_is_compared_with_each_shop_before() {
    let was = [
        before("returns", "6"),
        figure("returns", "birch", "2031-04", "1"),
    ];
    let is = [figure("returns", "", "2031-05", "7")];
    assert_eq!(said(&was, &is), ["returns {shop=birch} 1 -> 7"]);
    assert_eq!(new(&was, &is), NONE);
}

#[test]
fn a_value_before_in_another_unit_is_not_compared() {
    let mut was = before("takings", "4");
    was.unit = "kEUR".into();
    let is = [now("takings", "4000")];
    assert_eq!(said(std::slice::from_ref(&was), &is), NONE);
    assert_eq!(new(&[was], &is), ["takings {shop=alder}"]);
}

#[test]
fn the_list_is_in_the_same_order_however_the_lines_stand() {
    let was = [
        before("takings", "1"),
        before("returns", "1"),
        figure("takings", "birch", "2031-04", "1"),
    ];
    let is = [
        figure("takings", "birch", "2031-05", "9"),
        now("takings", "9"),
        now("returns", "9"),
    ];
    assert_eq!(
        said(&was, &is),
        [
            "returns {shop=alder} 1 -> 9",
            "takings {shop=alder} 1 -> 9",
            "takings {shop=birch} 1 -> 9",
        ]
    );
}

#[test]
fn files_that_were_read_compare_the_same_way() {
    let places = |month: &str| [Place::from_iter([("shop", "alder"), ("month", month)])];
    let rules = toml::from_str::<Rules>(
        r#"
        dimensions = { shop = "open", month = "open" }
        figure.takings = { label = "Takings", unit = "EUR", digits = 0, by = ["shop", "month"], why_relative = "2.5" }
        "#,
    )
    .unwrap();
    let run = |month: &str, value: &str| {
        let file =
            format!("name,shop,month,value,unit,source\ntakings,alder,{month},{value},EUR,till\n");
        read(&rules, &places(month), file.as_bytes()).unwrap()
    };
    let found = moved(
        &rules,
        "month",
        run("2031-04", "4000").all(),
        run("2031-05", "4101").all(),
    )
    .unwrap();
    assert_eq!(found.asks.len(), 1);
    assert_eq!(found.new, Vec::new());
}

#[test]
fn a_dimension_the_report_does_not_have_is_a_fault() {
    let fault = moved(&rules(), "week", &[], &[]).unwrap_err();
    assert_eq!(
        fault.to_string(),
        "`week` is no dimension of the report: it has month, shop"
    );
}

#[test]
fn a_figure_without_a_rule_is_a_fault() {
    let fault = moved(
        &Rules {
            figure: std::collections::BTreeMap::new(),
            ..rules()
        },
        "month",
        &[],
        &[now("takings", "1")],
    )
    .unwrap_err();
    assert_eq!(fault.to_string(), "no rule for figure `takings`");
}

#[test]
fn two_months_at_one_place_in_the_run_before_are_a_fault_that_names_both() {
    let fault = |was: &[Figure]| {
        moved(&rules(), "month", was, &[now("takings", "1")])
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        fault(&[before("takings", "1"), now("takings", "9")]),
        "the run before holds takings at {shop=alder} for 2031-04 and for 2031-05: hand in one"
    );
    // A line for every month, or for every shop, meets it as well.
    assert_eq!(
        fault(&[before("takings", "1"), figure("takings", "alder", "", "9")]),
        "the run before holds takings at {shop=alder} for 2031-04 and for every month: hand in one"
    );
    assert_eq!(
        fault(&[
            before("takings", "1"),
            figure("takings", "", "2031-05", "9")
        ]),
        "the run before holds takings at {shop=alder} for 2031-04 and for 2031-05: hand in one"
    );
}

#[test]
fn two_months_at_one_place_in_the_run_now_are_a_fault() {
    let fault = moved(
        &rules(),
        "month",
        &[before("takings", "1")],
        &[
            now("takings", "2"),
            figure("takings", "alder", "2031-06", "9"),
        ],
    )
    .unwrap_err();
    assert_eq!(
        fault.to_string(),
        "the run now holds takings at {shop=alder} for 2031-05 and for 2031-06: hand in one"
    );
}

#[test]
fn lines_that_never_meet_may_name_a_month_or_leave_it_empty() {
    let run = [
        now("takings", "1"),
        figure("takings", "birch", "", "1"),
        figure("returns", "alder", "", "1"),
    ];
    assert_eq!(said(&run, &run), NONE);
}
