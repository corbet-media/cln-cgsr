//! The rules of a figures file, each with the text it is refused with.

#![forbid(unsafe_code)]

use std::fmt::Write;

use cgsr_figures::{Decimal, Figures, Place, Rules, Style, read, shown};

const RULES: &str = include_str!("../examples/data/report.toml");
const FILE: &str = include_str!("../examples/data/2031-05.csv");

fn rules(toml: &str) -> Rules {
    toml::from_str(toml).unwrap()
}

/// Quince has Alder and Birch, Medlar has Birch, all in one month.
fn places() -> Vec<Place> {
    [
        ("quince", "alder"),
        ("quince", "birch"),
        ("medlar", "birch"),
    ]
    .into_iter()
    .map(|(owner, shop)| Place::from_iter([("owner", owner), ("shop", shop), ("month", "2031-05")]))
    .collect()
}

fn good() -> Figures {
    read(&rules(RULES), &places(), FILE.as_bytes()).unwrap()
}

fn faults_of(rules: &Rules, places: &[Place], file: &[u8]) -> Vec<String> {
    match read(rules, places, file) {
        Ok(_) => Vec::new(),
        Err(faults) => faults.iter().map(ToString::to_string).collect(),
    }
}

fn faults(file: &str) -> Vec<String> {
    faults_of(&rules(RULES), &places(), file.as_bytes())
}

/// The good file with one line, counted from 1 as the faults count, written anew.
fn with_line(number: usize, new: &str) -> String {
    let mut lines: Vec<&str> = FILE.lines().collect();
    lines[number - 1] = new;
    lines.join("\n")
}

fn with_more(line: &str) -> String {
    format!("{FILE}{line}\n")
}

fn without_line(number: usize) -> String {
    let mut lines: Vec<&str> = FILE.lines().collect();
    lines.remove(number - 1);
    lines.join("\n")
}

fn style(language: &str) -> Style {
    Style {
        language: language.into(),
        between: " ".into(),
        group_from: 5,
    }
}

#[test]
fn a_figure_keeps_its_name_place_exact_value_unit_source_and_line() {
    let figures = good();
    let first = &figures.all()[0];
    assert_eq!(first.name, "takings");
    assert_eq!(
        first.place,
        Place::from_iter([("shop", "alder"), ("month", "2031-05")])
    );
    assert_eq!(first.value.to_string(), "4312.7");
    assert_eq!(first.unit, "EUR");
    assert_eq!(first.source, "till export of 2 June");
    assert_eq!(first.line, 2);
    assert_eq!(figures.all().len(), 6);
}

#[test]
fn a_figure_is_shown_with_the_digits_of_its_rule_and_its_unit() {
    let figures = good();
    let text: Vec<String> = figures
        .all()
        .iter()
        .map(|f| figures.show(f, &style("en")).unwrap())
        .collect();
    assert_eq!(
        text,
        [
            "4313 EUR", "3988 EUR", "7.4 %", "1.1 %", "8301 EUR", "3988 EUR"
        ]
    );
}

#[test]
fn columns_stand_in_any_order_and_a_byte_order_mark_is_passed_over() {
    let turned: String = FILE
        .lines()
        .map(|line| {
            let mut cells: Vec<&str> = line.split(',').collect();
            cells.reverse();
            cells.join(",") + "\n"
        })
        .collect();
    let file = format!("\u{feff}{turned}");
    let figures = read(&rules(RULES), &places(), file.as_bytes()).unwrap();
    assert_eq!(figures.all(), good().all());
}

#[test]
fn a_column_too_many_missing_or_twice_stops_at_the_header() {
    let file = "name,shop,month,owner,value,value,source,cent\n";
    assert_eq!(
        faults(file),
        [
            "line 1: column `value` stands twice: keep one",
            "line 1: column `cent` is not one of this file's: name, month, owner, shop, value, unit, source",
            "line 1: column `unit` is missing: name, month, owner, shop, value, unit, source",
        ]
    );
}

#[test]
fn a_line_with_another_number_of_cells_is_refused() {
    assert_eq!(
        faults(&with_more("takings,alder,2031-05")),
        ["line 8: 3 cells where the header has 7 columns"]
    );
}

#[test]
fn a_value_is_a_plain_decimal() {
    for value in [
        "4'312.7", "4,312.7", "4312,7", "1e3", "+1", ".5", "5.", "1.2.3", "--1", "",
    ] {
        // In quotes, so that a comma stays inside the cell.
        let line = format!("takings,alder,2031-05,,\"{value}\",EUR,till");
        assert_eq!(
            faults(&with_line(2, &line)),
            [format!(
                "line 2: value \"{value}\" is no plain decimal: write 4312.7 for 4'312.7"
            )],
            "{value}"
        );
    }
}

#[test]
fn a_value_that_would_have_to_be_rounded_to_be_held_is_refused() {
    let long = "1.00000000000000000000000000001";
    assert_eq!(
        faults(&with_line(
            2,
            &format!("takings,alder,2031-05,,{long},EUR,till")
        )),
        [format!(
            "line 2: value \"{long}\" has more digits than can be held exactly: hand in at most 28"
        )]
    );
}

#[test]
fn a_name_has_to_be_able_to_be_a_fields_name() {
    assert_eq!(
        faults(&with_more("9 lives,alder,2031-05,,1,EUR,till")),
        [
            "line 8: \"9 lives\" cannot be a field's name: a letter, then letters, digits, `.`, `_` or `-`"
        ]
    );
}

#[test]
fn a_figure_without_a_rule_is_refused() {
    assert_eq!(
        faults(&with_more("takngs,alder,2031-05,,1,EUR,till")),
        ["line 8: no rule for figure `takngs`: the rules have returns, takings, takings-total"]
    );
}

#[test]
fn a_unit_and_a_source_are_never_empty() {
    assert_eq!(
        faults(&with_line(2, "takings,alder,2031-05,,4312.7,,")),
        [
            "line 2: no unit: write it",
            "line 2: no source: say where the number comes from",
        ]
    );
}

#[test]
fn a_unit_other_than_the_rules_is_refused_and_never_converted() {
    // And no sum is made of it, which would only report the same mistake twice.
    assert_eq!(
        faults(&with_line(2, "takings,alder,2031-05,,431270,cent,till")),
        [
            "line 2: takings is in EUR by its rule, this line says cent: nothing is converted, hand it in in EUR"
        ]
    );
}

#[test]
fn a_line_names_only_the_dimensions_its_figure_is_counted_by() {
    assert_eq!(
        faults(&with_line(
            2,
            "takings,alder,2031-05,quince,4312.7,EUR,till"
        )),
        ["line 2: takings is counted by shop, month: leave `owner` empty"]
    );
}

#[test]
fn a_place_that_does_not_exist_is_refused() {
    // Medlar does not have Alder.
    let rules = rules(
        r#"
        dimensions = { shop = "open", owner = "locked" }
        figure.fee = { label = "Fee", unit = "EUR", digits = 0, by = ["owner", "shop"] }
        "#,
    );
    let places = [
        Place::from_iter([("owner", "quince"), ("shop", "alder")]),
        Place::from_iter([("owner", "medlar"), ("shop", "birch")]),
    ];
    let file = "name,shop,owner,value,unit,source\n\
                fee,alder,quince,1,EUR,contract\n\
                fee,birch,medlar,1,EUR,contract\n\
                fee,alder,medlar,1,EUR,contract\n";
    assert_eq!(
        faults_of(&rules, &places, file.as_bytes()),
        ["line 4: no place {owner=medlar, shop=alder} exists: check these cells"]
    );
}

#[test]
fn the_same_figure_twice_at_one_place_names_both_lines() {
    assert_eq!(
        faults(&with_more("takings,alder,2031-05,,1,EUR,another till")),
        ["lines 2 and 8: takings at {month=2031-05, shop=alder} is handed in twice: keep one"]
    );
}

#[test]
fn an_empty_cell_beside_a_filled_one_would_hold_twice_and_is_refused() {
    assert_eq!(
        faults(&with_more("takings,alder,,,1,EUR,another till")),
        [
            "lines 2 and 8: both hold for takings at {month=2031-05, shop=alder}: keep one, or fill the empty cell"
        ]
    );
}

#[test]
fn an_empty_cell_holds_for_every_value_of_its_dimension() {
    let file = with_line(2, "takings,alder,,,4312.7,EUR,till");
    let mut places = places();
    places.push(Place::from_iter([
        ("owner", "quince"),
        ("shop", "alder"),
        ("month", "2031-06"),
    ]));
    // Alder's one line is enough for both months; everything else is missing in the new one.
    assert_eq!(
        faults_of(&rules(RULES), &places, file.as_bytes()),
        [
            "returns is missing at {month=2031-06, shop=alder}: add a line",
            "takings-total is missing at {month=2031-06, owner=quince}: add a line",
        ]
    );
}

#[test]
fn a_figure_is_needed_at_every_place_it_is_counted_by() {
    assert_eq!(
        faults(&without_line(5)),
        ["returns is missing at {month=2031-05, shop=birch}: add a line"]
    );
    // A rule with no line at all is missing everywhere, not quietly empty.
    assert_eq!(
        faults(&without_line(5).replace("returns,alder,2031-05,,7.42,%,counter log May\n", "")),
        [
            "returns is missing at {month=2031-05, shop=alder}: add a line",
            "returns is missing at {month=2031-05, shop=birch}: add a line",
        ]
    );
}

#[test]
fn a_total_that_does_not_agree_with_its_parts_shows_both_numbers() {
    assert_eq!(
        faults(&with_line(
            6,
            "takings-total,,2031-05,quince,8300.8,EUR,bookkeeping"
        )),
        [
            "line 6: takings-total at {month=2031-05, owner=quince} says 8300.8, takings adds up to 8300.7 there: one of them is wrong"
        ]
    );
}

#[test]
fn ten_times_a_tenth_adds_up_to_one() {
    let rules = rules(
        r#"
        dimensions = { part = "open" }
        figure.share = { label = "Share", unit = "EUR", digits = 1, by = ["part"] }
        figure.whole = { label = "Whole", unit = "EUR", digits = 1, by = [] }
        sum = { whole = "share" }
        "#,
    );
    let places: Vec<Place> = (0..10)
        .map(|i| Place::from_iter([("part", i.to_string())]))
        .collect();
    let mut file = String::from("name,part,value,unit,source\nwhole,,1,EUR,ledger\n");
    for i in 0..10 {
        writeln!(file, "share,{i},0.1,EUR,ledger").unwrap();
    }
    assert_eq!(faults_of(&rules, &places, file.as_bytes()), [""; 0]);
}

#[test]
fn every_fault_is_said_at_once_in_the_order_of_the_lines() {
    let file = with_line(2, "takings,alder,2031-05,,4'312.7,EUR,till")
        .replace("1.08,%,counter log May", "1.08,%,")
        + "\ntakngs,alder,2031-05,,1,EUR,till\n";
    assert_eq!(
        faults(&file),
        [
            "line 2: value \"4'312.7\" is no plain decimal: write 4312.7 for 4'312.7",
            "line 5: no source: say where the number comes from",
            "line 8: no rule for figure `takngs`: the rules have returns, takings, takings-total",
        ]
    );
}

#[test]
fn a_file_that_is_not_utf_8_is_refused() {
    let mut file = FILE.as_bytes().to_vec();
    let at = FILE.find("till").unwrap();
    file[at] = 0xff;
    assert_eq!(
        faults_of(&rules(RULES), &places(), &file),
        ["line 2: not UTF-8 text: save the file as UTF-8"]
    );
}

#[test]
fn wrong_rules_are_said_before_the_file_is_read() {
    let wrong = rules(
        r#"
        dimensions = { value = "open", shop = "open" }
        figure."a b" = { label = "A", unit = "", digits = 29, by = ["shop", "shop", "month"] }
        figure.x = { label = "X", unit = "m", digits = 0, by = ["shop"] }
        figure.y = { label = "Y", unit = "h", digits = 0, by = ["shop"] }
        figure.z = { label = "Z", unit = "h", digits = 0, by = ["shop"] }
        sum = { x = "y", y = "gone", z = "z" }
        "#,
    );
    let places = [Place::from_iter([("shop", "alder"), ("shp", "alder")])];
    assert_eq!(
        faults_of(&wrong, &places, b""),
        [
            "a dimension is called `value`, which is taken: give it another name",
            "the rule `a b` cannot be a field's name: a letter, then letters, digits, `.`, `_` or `-`",
            "the rule of a b has no unit: write one",
            "the rule of a b asks for 29 digits: at most 28 can be held",
            "a b is counted by `shop` twice: name it once",
            "a b is counted by `month`, which is no dimension of the report",
            "x is in m, its parts y in h: a sum needs one unit",
            "the sum of y names gone, which has no rule",
            "z cannot be the sum of itself: name the figure of its parts",
            "the places name `shp`, which is no dimension of the report",
            "a b is counted by shop, shop, month, and no place that exists names all of it",
        ]
    );
}

#[test]
fn a_figure_counted_by_something_no_place_names_would_be_needed_nowhere() {
    let places = [Place::from_iter([("owner", "quince"), ("shop", "alder")])];
    assert_eq!(
        faults_of(&rules(RULES), &places, FILE.as_bytes()),
        [
            "returns is counted by shop, month, and no place that exists names all of it",
            "takings is counted by shop, month, and no place that exists names all of it",
            "takings-total is counted by owner, month, and no place that exists names all of it",
        ]
    );
    assert_eq!(
        faults_of(&rules(RULES), &[], FILE.as_bytes()),
        ["no place exists: hand in the places the report is made for"]
    );
}

#[test]
fn rules_are_read_from_a_blueprint_and_the_why_rules_are_kept() {
    let blueprint = r#"
        version = 1
        page = [{ file = "cover", repeat = "owner" }]
        dimensions = { shop = "open" }
        figure.takings = { label = "Takings", unit = "EUR", digits = 0, by = ["shop"], why_relative = 5, why_by = "2.5" }
        chart.takings = { figure = "takings" }
    "#;
    let takings = &rules(blueprint).figure["takings"];
    assert_eq!(takings.why_relative, Some(Decimal::from(5)));
    assert_eq!(takings.why_by, Some(Decimal::new(25, 1)));
}

#[test]
fn a_bare_decimal_in_the_rules_is_refused_because_it_is_already_a_float() {
    let error = toml::from_str::<Rules>(
        "dimensions = {}\nfigure.a = { label = \"A\", unit = \"h\", digits = 0, by = [], why_by = 2.5 }\n",
    )
    .unwrap_err();
    assert!(
        error.message().contains("write \"2.5\" in quotes"),
        "{error}"
    );
}

#[test]
fn a_misspelled_key_of_a_rule_is_refused() {
    let error = toml::from_str::<Rules>(
        "dimensions = {}\nfigure.a = { label = \"A\", unit = \"h\", digits = 0, by = [], why_bye = 2 }\n",
    )
    .unwrap_err();
    assert!(
        error.message().contains("unknown field `why_bye`"),
        "{error}"
    );
}

#[test]
fn rules_can_be_checked_before_there_is_a_file() {
    assert_eq!(rules(RULES).faults(), []);
    let wrong =
        rules("dimensions = {}\nfigure.a = { label = \"A\", unit = \"\", digits = 0, by = [] }\n");
    assert_eq!(wrong.faults().len(), 1);
}

#[test]
fn a_limit_below_zero_is_refused() {
    let below = rules(
        "dimensions = {}\nfigure.a = { label = \"A\", unit = \"h\", digits = 0, by = [], why_by = -1, why_relative = \"-0.5\" }\n",
    );
    assert_eq!(
        faults_of(&below, &[Place::default()], b"name,value,unit,source\n"),
        [
            "the rule of a has a why_relative below 0: write 0 or more",
            "the rule of a has a why_by below 0: write 0 or more",
        ]
    );
}

fn show(value: &str, digits: u32, language: &str) -> String {
    let value = Decimal::from_str_exact(value).unwrap();
    shown(value, digits, "h", &style(language)).unwrap()
}

#[test]
fn rounding_is_half_away_from_zero_and_keeps_trailing_zeros() {
    assert_eq!(show("0.5", 0, "en"), "1 h");
    assert_eq!(show("1.5", 0, "en"), "2 h");
    assert_eq!(show("2.5", 0, "en"), "3 h");
    assert_eq!(show("-0.5", 0, "en"), "-1 h");
    assert_eq!(show("2.675", 2, "en"), "2.68 h");
    assert_eq!(show("97.10", 1, "en"), "97.1 h");
    assert_eq!(show("5", 2, "en"), "5.00 h");
    assert_eq!(show("-0.4", 0, "en"), "0 h");
}

#[test]
fn a_number_of_25_digits_loses_none() {
    assert_eq!(
        show("1234567890123456789012.345", 3, "en"),
        "1,234,567,890,123,456,789,012.345 h"
    );
}

#[test]
fn a_number_too_long_for_its_digits_is_refused_and_not_cut() {
    let value = Decimal::from_str_exact("1234567890123456789012345").unwrap();
    assert_eq!(
        shown(value, 10, "h", &style("en")).unwrap_err().to_string(),
        "1234567890123456789012345 is too long to show with 10 digits"
    );
}

#[test]
fn digits_are_grouped_from_the_number_of_digits_the_style_says() {
    let at = |group_from, value: i64, language| {
        let style = Style {
            group_from,
            ..style(language)
        };
        shown(Decimal::from(value), 0, "h", &style).unwrap()
    };
    assert_eq!(at(5, 4000, "de-CH"), "4000 h");
    assert_eq!(at(5, 40000, "de-CH"), "40'000 h");
    assert_eq!(at(5, 40000, "fr"), "40\u{202f}000 h");
    assert_eq!(at(4, 4000, "de-CH"), "4'000 h");
}

#[test]
fn the_marks_are_the_languages() {
    assert_eq!(show("4312.5", 1, "en"), "4312.5 h");
    assert_eq!(show("12345.5", 1, "en"), "12,345.5 h");
    assert_eq!(show("12345.5", 1, "de"), "12.345,5 h");
    assert_eq!(show("12345.5", 1, "de-CH"), "12'345.5 h");
}

#[test]
fn a_language_without_number_marks_is_refused_and_not_read_as_english() {
    let error = shown(Decimal::ONE, 0, "h", &style("xx"))
        .unwrap_err()
        .to_string();
    assert!(
        error.starts_with("no number marks for the language `xx`: use one of de, "),
        "{error}"
    );
}
