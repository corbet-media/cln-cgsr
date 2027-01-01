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
each dimension of the report, `value`, `unit`, `source`.

- An empty cell of a dimension: the figure holds for all its values.
- A value is a plain decimal: `4312.7`, `-0.5`. No thousands mark, no decimal comma, no exponent.
- A name is a letter, then letters, digits, `.`, `_` or `-` (letters and digits of ASCII).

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
