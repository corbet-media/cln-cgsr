//! An office's export becomes a figures file.

use cgsr_figures::{Columns, Fault, Lists, Place, Rules, by_hand, read_open, take};

const RULES: &str = r#"
dimensions = { kitchen = "open" }
figure.meals = { label = "Meals served", unit = "meals", digits = 0, by = ["kitchen"] }
figure.thrown = { label = "Thrown away", unit = "meals", digits = 0, by = ["kitchen"] }
figure.cost = { label = "Cost of food", unit = "CHF", digits = 0, by = ["kitchen"] }
figure.meals-all = { label = "All meals", unit = "meals", digits = 0, by = [] }
figure.thrown-all = { label = "All thrown away", unit = "meals", digits = 0, by = [] }
sum = { meals-all = "meals", thrown-all = "thrown" }

[columns]
kitchen = "Kitchen"
meals = "Meals served"
thrown = "Meals thrown away"
cost = "Cost of food (CHF)"
ignore = ["Month"]

[lists]
kitchen = [
  { id = "hillside", name = "Hillside" },
  { id = "lakeside", name = "Lakeside" },
  { id = "old-town", name = "Old Town" },
  { id = "riverbank", name = "Riverbank" },
]
"#;

/// As the office sends it: one kitchen has not counted what it threw away.
const EXPORT: &str = "Kitchen;Month;Meals served;Meals thrown away;Cost of food (CHF)
Hillside;Nov 2026;8412;506;23554
Lakeside;Nov 2026;6230;249;18067
Old Town;Nov 2026;3105;342;9936
Riverbank;Nov 2026;7018;;20352
";

/// The rules, the columns and the lists of a text such as [`RULES`].
fn report(text: &str) -> (Rules, Columns, Lists) {
    let rules: Rules = toml::from_str(text).unwrap();
    let table: toml::Table = text.parse().unwrap();
    let columns = Columns::read(&table, &rules).unwrap();
    let dimensions: Vec<&str> = rules.dimensions.keys().map(String::as_str).collect();
    let lists = table.get("lists").and_then(toml::Value::as_table);
    let lists = Lists::read(lists.unwrap_or(&table), &dimensions).unwrap();
    (rules, columns, lists)
}

fn taken(report_text: &str, export: &str) -> Result<String, Vec<String>> {
    let (rules, columns, lists) = report(report_text);
    let none = Place::default();
    let file = take(
        &rules,
        &columns,
        &lists,
        &none,
        export.as_bytes(),
        "kitchens.csv",
    );
    file.map(|file| String::from_utf8(file).unwrap())
        .map_err(|faults| faults.iter().map(ToString::to_string).collect())
}

fn faults(report_text: &str, export: &str) -> Vec<String> {
    taken(report_text, export).expect_err("a fault")
}

#[test]
fn each_cell_becomes_a_line_and_a_total_is_added_up_only_from_all_its_parts() {
    let file = taken(RULES, EXPORT).unwrap();
    assert_eq!(
        file,
        "name,kitchen,value,unit,source
meals,hillside,8412,meals,kitchens.csv
meals,lakeside,6230,meals,kitchens.csv
meals,old-town,3105,meals,kitchens.csv
meals,riverbank,7018,meals,kitchens.csv
thrown,hillside,506,meals,kitchens.csv
thrown,lakeside,249,meals,kitchens.csv
thrown,old-town,342,meals,kitchens.csv
cost,hillside,23554,CHF,kitchens.csv
cost,lakeside,18067,CHF,kitchens.csv
cost,old-town,9936,CHF,kitchens.csv
cost,riverbank,20352,CHF,kitchens.csv
meals-all,,24765,meals,added up from kitchens.csv
"
    );
    // The empty cell is open, and with it the total over it; nothing else is.
    let (rules, _, lists) = report(RULES);
    let read = read_open(&rules, lists.places(), file.as_bytes()).unwrap();
    let open: Vec<&str> = read.open().iter().map(|open| open.name.as_str()).collect();
    assert_eq!(open, ["thrown", "thrown-all"]);
}

#[test]
fn what_stands_between_the_cells_is_told_from_the_header() {
    let same = taken(RULES, EXPORT).unwrap();
    for between in [",", "\t"] {
        assert_eq!(taken(RULES, &EXPORT.replace(';', between)).unwrap(), same);
    }
    // Also with a mark before the first header, and a comma in a header between semicolons.
    let marked = format!("\u{FEFF}{EXPORT}").replace("(CHF)", "(CHF, net)");
    let rules = RULES.replace("(CHF)\"", "(CHF, net)\"");
    assert_eq!(taken(&rules, &marked).unwrap(), same);
}

#[test]
fn a_column_nobody_named_is_said_with_the_line_to_write() {
    let rules = RULES.replace("cost = \"Cost of food (CHF)\"\n", "");
    assert_eq!(
        faults(&rules, EXPORT),
        [
            "line 1: column \"Cost of food (CHF)\" is not named: write under [columns] what it is, such as cost = \"Cost of food (CHF)\" (free: cost, meals-all, thrown-all), or ignore = [\"Month\", \"Cost of food (CHF)\"]"
        ]
    );
    // With no [columns] at all, every column is said.
    let none = RULES.split("[columns]").next().unwrap().to_owned()
        + &RULES[RULES.find("[lists]").unwrap()..];
    assert_eq!(faults(&none, EXPORT).len(), 5);
}

#[test]
fn a_named_column_that_the_export_does_not_have_is_a_fault() {
    let export = EXPORT.replace("Meals served", "Meals");
    let said = faults(RULES, &export);
    assert!(
        said.contains(&"line 1: there is no column \"Meals served\", which [columns] names as meals: the export has \"Kitchen\", \"Month\", \"Meals\", \"Meals thrown away\", \"Cost of food (CHF)\"".to_owned()),
        "{said:?}"
    );
}

/// [`RULES`] with the word of the export's row of totals.
fn with_total_row() -> String {
    RULES.replace(
        "ignore = [\"Month\"]",
        "ignore = [\"Month\"]\ntotal_row = \"Total\"",
    )
}

#[test]
fn the_row_of_totals_is_the_total_for_everything_and_is_held_against_the_parts() {
    let export = format!("{EXPORT}Total;;24765;1097;71909\n");
    let file = taken(&with_total_row(), &export).unwrap();
    // The meals and what was thrown away have a total of everything; the cost has none.
    assert!(
        file.ends_with(
            "meals-all,,24765,meals,kitchens.csv\nthrown-all,,1097,meals,kitchens.csv\n"
        ),
        "{file}"
    );
    assert!(!file.contains("71909"), "{file}");
    // A total that does not agree is open, as any total that is handed in.
    let wrong = taken(&with_total_row(), &export.replace("24765", "24000")).unwrap();
    assert!(
        wrong.contains("meals-all,,24000,meals,kitchens.csv\n"),
        "{wrong}"
    );
    let (rules, _, lists) = report(RULES);
    let read = read_open(&rules, lists.places(), wrong.as_bytes()).unwrap();
    let open: Vec<&str> = read.open().iter().map(|open| open.name.as_str()).collect();
    assert!(open.contains(&"meals-all"), "{open:?}");
    // An empty cell of that row hands in nothing, and the total is added up.
    let empty = taken(&with_total_row(), &export.replace(";24765;", ";;")).unwrap();
    assert!(
        empty.contains("meals-all,,24765,meals,added up from kitchens.csv\n"),
        "{empty}"
    );
}

#[test]
fn there_is_one_row_of_totals_for_all_together_and_no_subtotals() {
    let twice = format!("{EXPORT}Total;;1;;\nTotal;;2;;\n");
    assert_eq!(
        faults(&with_total_row(), &twice),
        ["lines 6 and 7: two rows say \"Total\": only one, for all together"]
    );
    let text = with_total_row()
        .replace(
            "kitchen = \"open\" }",
            "kitchen = \"open\", town = \"open\" }",
        )
        .replace("by = [\"kitchen\"]", "by = [\"town\", \"kitchen\"]")
        .replace(
            "kitchen = \"Kitchen\"",
            "kitchen = \"Kitchen\"\ntown = \"Town\"",
        )
        .replace(
            "[lists]",
            "[lists]\ntown = [{ id = \"north\", name = \"North\" }]",
        );
    let export = "Town;Kitchen;Month;Meals served;Meals thrown away;Cost of food (CHF)
North;Hillside;Nov;1;1;1
North;Total;Nov;1;1;1
Total;;Nov;1;1;1
";
    assert_eq!(
        faults(&text, export),
        [
            "line 3: \"Total\" and \"North\" in one row: only the row for all together is a row of totals, take subtotals out of the export"
        ]
    );
}

#[test]
fn an_unknown_name_in_the_last_row_may_be_the_row_of_totals() {
    let export = format!("{EXPORT}Total;;24765;;\n");
    assert_eq!(
        faults(RULES, &export),
        [
            "line 6: \"Total\" is in no list: if this is the row of totals, say so under [columns]: total_row = \"Total\"; if it is a new kitchen, add { id = \"total\", name = \"Total\" } to the list `kitchen`"
        ]
    );
}

#[test]
fn a_title_above_the_header_is_said_in_one_sentence() {
    for title in ["Kitchens, November 2026\n", "Kitchens\n\n", ";;;;\n"] {
        assert_eq!(
            faults(RULES, &format!("{title}{EXPORT}")),
            [
                "line 1 has none of the headers named under [columns]: the header has to be the first line, take out what stands above it"
            ],
            "{title:?}"
        );
    }
    // Without [columns] every column is still said, with the line to write.
    let none = RULES.split("[columns]").next().unwrap().to_owned()
        + &RULES[RULES.find("[lists]").unwrap()..];
    let titled = format!("Kitchens\n{EXPORT}");
    assert!(!faults(&none, &titled)[0].contains("line 1 has none"));
}

#[test]
fn an_entry_is_found_by_its_id_or_name_and_a_new_one_is_said_with_its_line() {
    let by_id = EXPORT.replace("Old Town", "old-town");
    assert_eq!(taken(RULES, &by_id).unwrap(), taken(RULES, EXPORT).unwrap());
    // A new kitchen in the first row; that of the last row may be a total, see below.
    let more = EXPORT.replacen('\n', "\nBel Év Nord;Nov 2026;1204;96;3973\n", 1);
    assert_eq!(
        faults(RULES, &more),
        [
            "line 2: \"Bel Év Nord\" is in no list: if it is a new kitchen, add { id = \"bel-ev-nord\", name = \"Bel Év Nord\" } to the list `kitchen`"
        ]
    );
}

#[test]
fn a_number_is_as_strict_as_in_the_figures_file_and_a_row_stands_once() {
    assert_eq!(
        faults(RULES, &EXPORT.replace("8412", "8'412")),
        [
            "line 2: \"Meals served\": \"8'412\" is no plain decimal: if the export writes its numbers like this, say so under [columns]: numbers = \"1'234.5\""
        ]
    );
    let twice = format!("{EXPORT}Hillside;Nov 2026;1;;\n");
    assert_eq!(
        faults(RULES, &twice),
        ["lines 2 and 6: meals at {kitchen=hillside} comes twice: one row for each"]
    );
}

#[test]
fn a_figure_needs_a_column_for_all_it_is_counted_by() {
    let rules = RULES
        .replace("kitchen = \"Kitchen\"\n", "")
        .replace("ignore = [\"Month\"]", "ignore = [\"Month\", \"Kitchen\"]");
    let said = faults(&rules, EXPORT);
    assert_eq!(
        said[0],
        "meals is counted by kitchen, and [columns] names no column for it: write kitchen = \"..\""
    );
}

#[test]
fn what_is_the_same_for_every_line_is_handed_in_and_comes_from_no_column() {
    let text = RULES
        .replace(
            "kitchen = \"open\" }",
            "kitchen = \"open\", month = \"open\" }",
        )
        .replace("by = [\"kitchen\"]", "by = [\"kitchen\", \"month\"]")
        .replace("by = []", "by = [\"month\"]");
    let rules: Rules = toml::from_str(&text).unwrap();
    let table: toml::Table = text.parse().unwrap();
    let columns = Columns::read(&table, &rules).unwrap();
    let lists = Lists::read(table["lists"].as_table().unwrap(), &["kitchen"]).unwrap();
    let month = Place::from_iter([("month", "2026-11")]);
    let file = take(&rules, &columns, &lists, &month, EXPORT.as_bytes(), "k.csv").unwrap();
    let file = String::from_utf8(file).unwrap();
    assert!(file.starts_with("name,kitchen,month,value,unit,source\nmeals,hillside,2026-11,8412,"));
    assert!(file.contains("\nmeals-all,,2026-11,24765,meals,added up from k.csv\n"));
}

#[test]
fn a_dimension_no_figure_is_counted_by_gets_no_column() {
    // A list that only says what else there is, such as remarks about the kitchens.
    let text = RULES
        .replace(
            "kitchen = \"open\" }",
            "kitchen = \"open\", remark = \"open\" }",
        )
        .replace("[lists]", "[lists]\nremark = []");
    let file = taken(&text, EXPORT).unwrap();
    assert!(
        file.starts_with("name,kitchen,value,unit,source\n"),
        "{file}"
    );
    assert_eq!(file, taken(RULES, EXPORT).unwrap());
    // A file written when every dimension had its column is the same file.
    let old = file.replace("name,kitchen,", "name,kitchen,remark,");
    let old: String = old
        .lines()
        .enumerate()
        .map(|(i, line)| {
            if i == 0 {
                format!("{line}\n")
            } else {
                let (start, rest) = line.split_at(line.match_indices(',').nth(1).unwrap().0);
                format!("{start},{rest}\n")
            }
        })
        .collect();
    assert_eq!(by_hand(old.as_bytes(), file.as_bytes()), []);
    assert_eq!(by_hand(file.as_bytes(), old.as_bytes()), []);
}

#[test]
fn a_total_the_export_has_a_column_for_or_says_nothing_of_is_not_added_up() {
    // No column for what is thrown away: nothing is made up for its total.
    let rules = RULES
        .replace("thrown = \"Meals thrown away\"\n", "")
        .replace(
            "ignore = [\"Month\"]",
            "ignore = [\"Month\", \"Meals thrown away\"]",
        );
    let file = taken(&rules, EXPORT).unwrap();
    assert!(!file.contains("thrown"), "{file}");
}

#[test]
fn columns_names_only_what_the_report_has() {
    let rules: Rules = toml::from_str(RULES).unwrap();
    let table: toml::Table =
        "[columns]\nmeal = \"A\"\nmeals = \"B\"\nthrown = \"B\"\ncost = 3\nignore = [\"B\"]"
            .parse()
            .unwrap();
    let faults = Columns::read(&table, &rules).expect_err("faults");
    let mut said: Vec<String> = faults.iter().map(ToString::to_string).collect();
    // The order of a table's keys is that of the file or of the alphabet, as the program that
    // holds this crate builds its TOML reader.
    said.sort();
    assert_eq!(
        said,
        [
            "columns.cost: write the column's header in quotes",
            "columns.ignore: \"B\" is named and ignored: one of the two",
            "columns.meal: there is no figure and no dimension `meal`",
            "columns.thrown: \"B\" is named twice",
        ]
    );
}

#[test]
fn a_line_written_or_changed_by_hand_is_named_and_a_taken_one_is_not() {
    let file = taken(RULES, EXPORT).unwrap();
    let said = |now: &str, then: &str| -> Vec<String> {
        let faults: Vec<Fault> = by_hand(now.as_bytes(), then.as_bytes());
        faults.iter().map(ToString::to_string).collect()
    };
    assert_eq!(said(&file, &file), [""; 0]);
    // Saved again by another program, and a line taken out: nothing would be lost.
    let saved = file
        .replace("meals,hillside,8412", "meals,\"hillside\",8412")
        .replace("cost,riverbank,20352,CHF,kitchens.csv\n", "");
    assert_eq!(said(&saved, &file), [""; 0]);
    let changed = file.replace("thrown,hillside,506", "thrown,hillside,516")
        + "thrown,riverbank,,,Riverbank has not sent it\n";
    assert_eq!(
        said(&changed, &file),
        [
            "line 6: the line of thrown was written or changed by hand, and would be lost",
            "line 14: the line of thrown was written or changed by hand, and would be lost",
        ]
    );
    // Without a record of a take, every line is somebody's.
    assert_eq!(said(&file, "").len(), 12);
}

/// The halls of an office that writes its numbers as is usual in Switzerland.
const HALLS: &str = r#"
dimensions = { hall = "open" }
figure.entries = { label = "Entries", unit = "Stk", digits = 0, by = ["hall"] }
figure.sales = { label = "Sales", unit = "CHF", digits = 2, by = ["hall"] }
figure.sales-all = { label = "Both halls", unit = "CHF", digits = 2, by = [] }
sum = { sales-all = "sales" }

[columns]
hall = "Standort"
entries = "Eintritte"
sales = "Umsatz"
ignore = ["Periode"]
numbers = "1'234.56"

[lists]
hall = [{ id = "nord", name = "Halle Nord" }, { id = "sued", name = "Halle Süd" }]
"#;

const COUNTED: &str = "Standort;Periode;Eintritte;Umsatz
Halle Nord;Nov 2026;3'655;57'910.00
Halle Süd;Nov 2026;2’190;40'060.00
";

#[test]
fn numbers_are_read_as_the_one_example_shows_and_written_plain() {
    let file = taken(HALLS, COUNTED).unwrap();
    assert_eq!(
        file,
        "name,hall,value,unit,source
entries,nord,3655,Stk,kitchens.csv
entries,sued,2190,Stk,kitchens.csv
sales,nord,57910.00,CHF,kitchens.csv
sales,sued,40060.00,CHF,kitchens.csv
sales-all,,97970.00,CHF,added up from kitchens.csv
"
    );
    // Each way to write them, and the signs a person takes for the same.
    for (example, three, many) in [
        ("1.234,56", "3.655", "57.910,00"),
        ("1 234,5", "3\u{a0}655", "57\u{202f}910,00"),
        ("1,234", "3,655", "\"57,910.00\""),
        ("1234,56", "3655", "57910,00"),
        ("1’234", "3'655", "57'910.00"),
    ] {
        let rules = HALLS.replace("\"1'234.56\"", &format!("\"{example}\""));
        let export = COUNTED
            .replace("3'655", three)
            .replace("57'910.00", many)
            .replace("2’190", "2190")
            .replace("40'060.00", "40060");
        let file = taken(&rules, &export).unwrap_or_else(|faults| panic!("{example}: {faults:?}"));
        assert!(file.contains("entries,nord,3655,"), "{example}: {file}");
        assert!(file.contains("sales,nord,57910.00,"), "{example}: {file}");
    }
}

#[test]
fn a_number_not_written_as_the_example_shows_is_a_fault() {
    for wrong in [
        "36'55",
        "3'6555",
        "3655'000",
        "3'655.0'0",
        "3,655",
        "'655",
        "3'655.",
    ] {
        assert_eq!(
            faults(HALLS, &COUNTED.replace("3'655", wrong)),
            [format!(
                "line 2: \"Eintritte\": \"{wrong}\" is not written like numbers = \"1'234.56\" under [columns]"
            )],
            "{wrong}"
        );
    }
}

#[test]
fn without_an_example_the_fault_names_the_line_to_write_and_both_where_it_could_be_two() {
    let plain = HALLS.replace("numbers = \"1'234.56\"\n", "");
    let export = COUNTED
        .replace("3'655", "\"3,655\"")
        .replace("57'910.00", "57.910,00")
        .replace("2’190", "many")
        .replace("40'060.00", "40 060,5");
    let said = faults(&plain, &export);
    assert_eq!(
        said,
        [
            "line 2: \"Eintritte\": \"3,655\" is no plain decimal: say under [columns] how the export writes numbers, numbers = \"1,234.5\" if it means 3655, or numbers = \"1234,5\" if it means 3.655",
            "line 3: \"Eintritte\": \"many\" is no number",
            "line 2: \"Umsatz\": \"57.910,00\" is no plain decimal: if the export writes its numbers like this, say so under [columns]: numbers = \"1.234,5\"",
            "line 3: \"Umsatz\": \"40 060,5\" is no plain decimal: if the export writes its numbers like this, say so under [columns]: numbers = \"1 234,5\"",
        ]
    );
}

#[test]
fn a_point_before_three_digits_is_asked_about_and_not_read() {
    let plain = HALLS.replace("numbers = \"1'234.56\"\n", "");
    let export = |cell: &str| {
        let export = COUNTED.replace("3'655", cell).replace("2’190", "2190");
        export
            .replace("57'910.00", "57910")
            .replace("40'060.00", "40060")
    };
    assert_eq!(
        faults(&plain, &export("3.655")),
        [
            "line 2: \"Eintritte\": \"3.655\" reads two ways: say under [columns] how the export writes numbers, numbers = \"1.234\" if it means 3655, or numbers = \"1234.567\" if it means 3.655"
        ]
    );
    // Either line settles it.
    for (example, read) in [("1.234", "3655"), ("1234.567", "3.655")] {
        let said = plain.replace(
            "ignore = [\"Periode\"]",
            &format!("ignore = [\"Periode\"]\nnumbers = \"{example}\""),
        );
        let file = taken(&said, &export("3.655")).unwrap_or_else(|faults| panic!("{faults:?}"));
        assert!(file.contains(&format!("entries,nord,{read},")), "{file}");
    }
    // Only this shape could be thousands.
    for cell in ["3.65", "3.6555", "3655.000", "0.125"] {
        let file = taken(&plain, &export(cell)).unwrap_or_else(|faults| panic!("{faults:?}"));
        assert!(file.contains(&format!("entries,nord,{cell},")), "{file}");
    }
    // And `0,125` has one reading to offer, not two.
    let said = faults(&plain, &export("\"0,125\""));
    assert_eq!(
        said,
        [
            "line 2: \"Eintritte\": \"0,125\" is no plain decimal: if the export writes its numbers like this, say so under [columns]: numbers = \"1234,5\""
        ]
    );
}

#[test]
fn an_example_that_does_not_read_as_1234_is_a_fault() {
    let rules: Rules = toml::from_str(HALLS).unwrap();
    for wrong in [
        "\"1.234.5\"",
        "\"1,234,56\"",
        "\"12'34\"",
        "\"5'678.9\"",
        "\"1'234.\"",
        "1234",
    ] {
        let table: toml::Table = format!("[columns]\nnumbers = {wrong}").parse().unwrap();
        let said = Columns::read(&table, &rules).expect_err(wrong);
        assert!(
            said[0]
                .to_string()
                .starts_with(&format!("columns.numbers: {wrong} does not read as 1234")),
            "{said:?}"
        );
    }
}
