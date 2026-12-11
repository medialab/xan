use std::borrow::Cow;
use std::fs;
use std::io;

use simd_csv::{ByteRecord, SelectedColumn, Selection, Selector, Writer, ZeroCopyReader};

use crate::CliResult;
use crate::config::{Config, Delimiter};
use crate::moonblade::SelectionProgram;
use crate::utils;

static USAGE: &str = "
Select columns from CSV data using a shorthand notation or by evaluating an expression
on each row (using the -e/--evaluate or -f/--evaluate-file flag).

This command lets you manipulate columns of CSV data. You can re-order
them, duplicate them, transform them or even drop them in the process.

# Shorthand notation

Columns can be referenced using a zero-based index, or a negative index starting
from the end, or a name (if the file has headers) or a name and nth, so you
can easily select columns with duplicate names.

You can also select columns by prefix or suffix using `*` in the column name.

Finally, it is also possible to select ranges of columns using the `:`
character. Note that column ranges are always inclusive.

Examples:

  Select the first and fourth columns:
    $ xan select 0,3

  Select the last column using negative indexing (notice the `--`
  to avoid shell issues with arguments starting with hyphens):
    $ xan select -- -1

  Select first and next to last:
    $ xan select 0,-2

  Select the first 4 columns (by index or by name):
    $ xan select 0:3
    $ xan select Header1:Header4

  Ignore the first 2 columns (by range and by omission):
    $ xan select 2:
    $ xan select '!0:1' (use single quotes to avoid shell issues!)

  Select using negative indices in range:
    $ xan select 3:-2 (fourth to next to last)
    $ xan select -- -3: (last three columns)
    $ xan select :-3 (up to the third from last)

  Select the third column named 'Foo' (this also works in ranges):
    $ xan select 'Foo[2]'
    $ xan select ':Foo[2]'

  Select the last column named 'Foo':
    $ xan select 'Foo[-1]'

  Select column names containing spaces:
    $ xan select \"Revenues in millions\"
    $ xan select Revenues\\ in\\ millions
    $ xan select 1,\"Revenues in millions\",year

  Re-order and duplicate columns arbitrarily:
    $ xan select 3:1,Header3:Header1,Header1,Foo[2],Header1

  Quote column names that conflict with selector syntax,
  (mind the double quoting, problematic characters being `*`, `:`, `!`, `[` and `]`):
    $ xan select '\"Start:datetime\",\"Count:int\"'

  Select all the columns which is useful to add some copies of columns
  (notice the simple quotes to avoid shell globbing):
    $ xan select '*'
    $ xan select '*,name'
    $ xan select '*,1'
    $ xan select '0:'
    $ xan select ':0'

  Wildcard selection using the \"*\" character (can only appear once in pattern):

  Select all columns starting by \"dim_\"
  (notice the simple quotes again):
    $ xan select 'dim_*'

  Select all columns ending by \"_count\":
    $ xan select '*_count'

  Select all columns starting with \"vec_\" and ending with \"_count\":
    $ xan select 'vec_*_count'

  Select all second occurrences of duplicated column names:
    $ xan select '*[1]'
    $ xan select 'vec_*[1]'
    $ xan select '*_dim[1]'
    $ xan select 'vec_*_count[1]'

  Select columns, adding empty ones for names that do not exist in the file
  (only works for plain column names, not indices, ranges or wildcards):
    $ xan select --add-missing id,first_name,last_name

  To fill missing columns with something else than an empty value, use an
  expression with \"unsure\" identifiers instead:
    $ xan select -e 'id, first_name? || \"unknown\" as first_name'

# Evaluating a expression

Using a SQLish syntax that is the same as for the `map`, `agg`, `filter` etc.
commands, you can wrangle the rows and perform a custom selection.

  $ xan select -e 'id, name as surname, count1 + count2 as total'

Expression clauses can also return more than one item at once to avoid repeating
computations, for instance:

Splitting a full name:

  $ xan select -e 'full_name.split(\" \") as (first_name, last_name)' file.csv > result.csv

Extracting data from a JSON cell:

  $ xan select -e 'data.parse_json() | [_.name, _.meta[2].age] as (name, age)' file.csv > result.csv

If your expression becomes too complicated, you can write it in a file and
use the -f/--evaluate-file flag instead:

  $ xan select -f selection.moonblade

For a quick review of the capabilities of the expression language,
check out the `xan help cheatsheet` command.

For a list of available functions, use `xan help functions`.

Usage:
    xan select [options] [--] <selection> [<input>]
    xan select --help

select options:
    -e, --evaluate       Toggle expression evaluation rather than using the
                         shorthand selection notation.
    -f, --evaluate-file  Read evaluation expression from a file instead.
    -M, --add-missing    Add an empty column for each plain column name of
                         the selection that does not exist in the file,
                         instead of raising an error. Cannot be used when
                         evaluating an expression nor with --no-headers.
    --raw                Forego output standardization to force the fast path
                         forwarding projected CSV data as-is. Does not work
                         with -e, -f nor -M.

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
    -n, --no-headers       When set, the first row will not be interpreted
                           as headers. (i.e., They are not searched, analyzed,
                           sliced, etc.)
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character.
";

#[derive(Deserialize)]
struct Args {
    arg_input: Option<String>,
    arg_selection: String,
    flag_output: Option<String>,
    flag_no_headers: bool,
    flag_delimiter: Option<Delimiter>,
    flag_evaluate: bool,
    flag_evaluate_file: bool,
    flag_add_missing: bool,
    flag_raw: bool,
}

impl Args {
    fn resolve(&mut self) -> CliResult<()> {
        if self.flag_evaluate && self.flag_evaluate_file {
            Err("cannot use both -e/--evaluate & -f/--evaluate-file!")?;
        }

        if self.flag_add_missing && (self.flag_evaluate || self.flag_evaluate_file) {
            Err("-M/--add-missing cannot be used with -e/--evaluate or -f/--evaluate-file!")?;
        }

        if self.flag_add_missing && self.flag_no_headers {
            Err("-M/--add-missing cannot be used with -n/--no-headers!")?;
        }

        if self.flag_raw && (self.flag_evaluate || self.flag_evaluate_file || self.flag_add_missing)
        {
            Err("--raw does not work with -e, -f nor -M!")?;
        }

        if self.flag_evaluate_file {
            self.arg_selection = fs::read_to_string(&self.arg_selection)?;
        }

        Ok(())
    }
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let mut args: Args = utils::get_args(USAGE, argv)?;
    args.resolve()?;

    let rconfig = Config::new(&args.arg_input)
        .delimiter(args.flag_delimiter)
        .no_headers(args.flag_no_headers);

    if args.flag_evaluate || args.flag_evaluate_file {
        let mut rdr = rconfig.simd_reader()?;
        let mut wtr = Config::new(&args.flag_output).simd_writer()?;
        let mut record = ByteRecord::new();

        let headers = rdr.byte_headers()?.clone();

        let program = SelectionProgram::parse(&args.arg_selection, &headers, rconfig.no_headers)?;

        if !rconfig.no_headers {
            wtr.write_record(program.headers())?;
        }

        let index: usize = 0;
        let mut output_record = ByteRecord::new();

        while rdr.read_byte_record(&mut record)? {
            output_record.clear();
            program.extend_into(index, &record, &mut output_record)?;

            wtr.write_byte_record(&output_record)?;
        }

        Ok(wtr.flush()?)
    } else {
        let mut rdr = rconfig.simd_zero_copy_reader()?;
        let mut wconfig = Config::new(&args.flag_output);

        if args.flag_raw {
            wconfig.delimiter = rconfig.delimiter;
        }

        let mut wtr = wconfig.simd_writer()?;

        let headers = rdr.byte_headers()?.clone();

        // A completly empty file is valid if --no-headers was passed, so we
        // don't need to yell.
        if rconfig.no_headers && headers.is_empty() {
            return Ok(());
        }

        let selected_columns: Selector = args.arg_selection.as_str().parse()?;

        let sel = if args.flag_add_missing {
            let columns = selected_columns.selection_with_missing(&headers)?;

            match Selection::from_selected_columns(&columns, headers.len()) {
                // Nothing is actually missing, we can use the typical path
                Some(sel) => sel,
                None => {
                    return write_with_missing_columns(rdr, wtr, &rconfig, &wconfig, &columns);
                }
            }
        } else {
            rdr.select(&selected_columns)?
        };

        if !rconfig.no_headers {
            let headers_to_write = sel.select(&headers);

            wtr.write_record(headers_to_write)?;
        }

        while let Some(record) = rdr.read_byte_record()? {
            wtr.write_zero_copy_byte_record_indices(rconfig.delimiter, &record, sel.as_slice())?;
        }

        Ok(wtr.flush()?)
    }
}

fn write_with_missing_columns<R: io::Read, W: io::Write>(
    mut rdr: ZeroCopyReader<R>,
    mut wtr: Writer<W>,
    rconfig: &Config,
    wconfig: &Config,
    columns: &[SelectedColumn],
) -> CliResult<()> {
    let headers = rdr.byte_headers()?;

    wtr.write_record(columns.iter().map(|col| match col {
        SelectedColumn::Existing(i) => &headers[*i],
        SelectedColumn::Missing(name) => name.as_bytes(),
    }))?;

    // NOTE: same as `write_zero_copy_byte_record_indices`, when input and
    // output share the same delimiter & quote, raw cells can be written as-is,
    // without needing to unescape then escape them again. Missing cells are
    // empty and never need quoting.
    let can_write_raw = rconfig.delimiter == wconfig.delimiter && rconfig.quote == wconfig.quote;

    while let Some(record) = rdr.read_byte_record()? {
        let cells = columns.iter().map(|col| match col {
            SelectedColumn::Existing(i) if can_write_raw => Cow::Borrowed(&record[*i]),
            SelectedColumn::Existing(i) => record.unescape(*i).unwrap(),
            SelectedColumn::Missing(_) => Cow::Borrowed(&b""[..]),
        });

        if can_write_raw {
            wtr.write_record_no_quoting(cells)?;
        } else {
            wtr.write_record(cells)?;
        }
    }

    Ok(wtr.flush()?)
}
