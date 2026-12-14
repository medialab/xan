use simd_csv::Selector;

use crate::CliResult;
use crate::config::{Config, Delimiter};
use crate::utils;

static USAGE: &str = "
Drop columns of a CSV file using the same DSL as \"xan select\".

Basically a shorthand for the negative selection of \"xan select\".

Usage:
    xan drop [options] [--] <selection> [<input>]
    xan drop --help

drop options:
    --raw  Forego output standardization to force the fast path
           forwarding projected CSV data as-is.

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
    arg_selection: Selector,
    flag_raw: bool,
    flag_output: Option<String>,
    flag_no_headers: bool,
    flag_delimiter: Option<Delimiter>,
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let mut args: Args = utils::get_args(USAGE, argv)?;

    args.arg_selection.invert();

    let rconfig = Config::new(&args.arg_input)
        .delimiter(args.flag_delimiter)
        .no_headers(args.flag_no_headers);
    let mut wconfig = Config::new(&args.flag_output);

    if args.flag_raw {
        wconfig.delimiter = rconfig.delimiter;
    }

    let mut rdr = rconfig.simd_zero_copy_reader()?;
    let mut wtr = wconfig.simd_writer()?;

    let sel = rdr.select(&args.arg_selection)?;
    let headers = rdr.byte_headers()?;

    if sel.is_empty() {
        Err("cannot drop all the columns!")?;
    }

    if !rconfig.no_headers {
        wtr.write_record(sel.select(headers))?;
    }

    while let Some(record) = rdr.read_byte_record()? {
        wtr.write_zero_copy_byte_record_indices(rconfig.delimiter, &record, sel.as_slice())?;
    }

    Ok(wtr.flush()?)
}
