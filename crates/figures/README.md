# `cgsr_figures`: the figures of a report

A report holds every number once: a name, a place, an exact decimal, a unit and a source. This
crate reads them from a file, checks them and shows them as finished text. It takes nothing from
the rest of `cgsr`, so a program that writes such a file and a program that labels charts from it
can use it alone.

```sh
d=crates/figures/examples/data
cargo run -p cgsr_figures --example show -- $d/report.toml $d/places.toml $d/2031-05.csv en ' ' 5
```

## The file

Comma separated, a header, then one line for each figure. Columns, in any order: `name`, one for
each dimension of the report, `value`, `unit`, `source`. A dimension that no figure is counted by needs
no column, and `take` writes none.

- An empty cell of a dimension: the figure holds for all its values.
- A value is a plain decimal: `4312.7`, `-0.5`. No thousands mark, no decimal comma, no exponent.
- A name is a letter, then letters, digits, `.`, `_` or `-` (letters and digits of ASCII).
- An empty value with a source says that there is no number, and why: `the kitchen has not sent
  it`. Such a line needs no unit. A total over a part without a number has none either, with a
  line of its own or without one; a number given for it all the same is a fault. These are listed
  in `Figures::without_number`, are among no figures, and are not open: a report may go out with
  them. A line that is not there at all is missing.

## The rules

The `dimensions`, `figure` and `sum` keys of a report's `report.toml`; other keys are passed over.

```toml
dimensions = { shop = "open", owner = "locked" }
figure.takings = { label = "Takings", unit = "EUR", digits = 0, by = ["shop"] }
figure.takings-total = { label = "All your shops", unit = "EUR", digits = 0, by = ["owner"] }
sum = { takings-total = "takings" }
```

- `by`: what the figure is counted by. It is needed once at every combination that exists, and a
  line may name no other dimension.
- `sum`: the total has to equal its parts, added over every place under the total's place,
  exactly and before rounding.
- `why_relative` and `why_by`: how far a figure may move from one run to the next before a
  reason is owed. A decimal goes in quotes (`"2.5"`): without them it is a binary float before
  anyone here sees it.

The caller also hands in the places that exist, such as owner `quince` with shop `alder`: see
below.

A figure of one month never fills a gap in another: counted by `month`, it is missing until
the file has it for that month. Whoever puts the figures on pages keeps it so and declares the
month as a dimension whose values hold only where they are written. With one whose values hold
until the next, last month's figure would stand in the gap and nothing would say so.

## From an office's export

An office mostly has one row for each shop with a column for each figure. `take` makes the file
above of it; it writes the file and does not replace it. Which column is what is said once:

```toml
[columns]
shop = "Branch"
takings = "Takings"
returns = "Returned (%)"
ignore = ["Month"]
```

- The header is the first line; `;`, `,` or tab between the cells is told from it.
- Numbers are plain decimals, unless `[columns]` shows once how the export writes one thousand two
  hundred and thirty-four, with or without decimals: `numbers = "1'234.56"`, `"1.234,56"`,
  `"1 234,5"`, `"1234,56"`, `"1'234"`. Nothing is guessed from the numbers themselves. Thousands
  stand in groups of three or not apart; `'` and `’`, the space and the no-break spaces are the
  same. The figures file gets plain decimals. Without `numbers`, a cell such as `3.655` (one to
  three digits, a point, three digits) is a fault too, since it may mean 3655.
- Every column is named or ignored, and every named one is there; else the fault shows what to
  write.
- An entry is found by its `id` or its `name`; one that is in no list is a fault with the line for
  the list.
- A last row of totals is named by the word in its entry column: `total_row = "Total"`. A cell of
  it is the total of its figure for everything together, where `sum` has one, and is held against
  the parts; elsewhere it is passed over. One such row, no subtotals.
- Each cell becomes a line, its unit from the rules, the export's name its source. An empty cell
  becomes none, so that figure stays open.
- A total of `sum` that the export has no column for is added up where every part is there.
  Nothing else is calculated.

`by_hand` holds a figures file against what the last `take` wrote and names the lines somebody
wrote or changed since, so that a caller does not write over them.

## What may be open

`read` refuses a file with anything wrong in it. `read_open` is for a draft: a figure that no
line gives, and a total that is not the sum of its parts, are listed in `Figures::open` and do not
refuse the file. A total over an open part is open too, and so is every total above it. An open
total is not among the figures, so it is shown, drawn and compared nowhere. Everything else that
is wrong stays a fault.

`read_earlier` reads the file of a period before against today's rules and places. Nobody
corrects such a file by hand:

- What it never speaks of was not there yet. A place with a value no line names, such as a shop
  opened since, is none of its places, and a figure no line gives is not missing. A shop that has
  changed its owner since is reported as missing at the new one, and the message says so.
- What today knows nothing of, such as a shop closed since or a figure dropped since, is not among
  the figures and is listed in `Figures::left_out`. A closed shop's lines still count in the
  file's totals; where they do not say whose total (totals by owner), those totals are taken as
  the file says them.

## The dimensions

What a figure can be counted by is the report's to name; no name is known here. What exists along
each dimension is written as a list, each entry with an `id` and a `name`:

```toml
shop = [{ id = "alder", name = "Alder" }, { id = "birch", name = "Birch" }]
owner = [{ id = "quince", name = "Quince Example", shop = ["alder", "birch"] },
         { id = "medlar", name = "Medlar Example", shop = ["birch"] }]
```

An entry may name entries of another list, under that dimension's name: here each owner names
its shops. Every entry of such a list names them (`shop = []` for none), and the list that is
named names none itself. A figure is needed once at every place that exists: counted by shop, for
each shop; counted by owner and shop, for each shop of each owner.

A list may be empty (`remark = []`): nothing is there along it this time, no figure counted by
it is needed, and a total over such figures is 0. It still has to be written. When every list is
empty no place comes of them, and the caller hands in one without a dimension.

`Lists::read` takes such a table and the dimensions that are to be listed, and gives the places
and each entry's id and name, or every fault at once. A dimension along which the program itself
says what exists, such as the month of a run, is not listed: it is added to each place.

## What moved

`moved(rules, "month", before, now)` holds the figures of a run against those of the run
before and returns two lists: the figures that ask for a reason, with both values, and the
figures that have no value before. A figure asks when it differs by more than `why_by`, or by
more than `why_relative` percent of the value before; exactly the limit does not ask. A move
away from 0 is more than any percentage of it. The values are compared as handed in, so two
figures that look alike when rounded can still ask.

## Shown

Rounded once, half away from zero, to the digits of the rule, trailing zeros kept, always with the
unit. The language of the marks, what stands between number and unit, and the number of digits
from which a number is grouped (`4000` at five, `4'000` at four) have no default. The marks come
from [`cnumber`](https://crates.io/crates/cnumber); they are those of running data, and Swiss
official text, with its decimal comma, is not offered.

Which value a page shows where is not decided here; whoever fills the page decides that. A file is
only refused when two of its lines would hold at one place.
