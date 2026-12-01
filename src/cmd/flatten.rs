use std::fmt::Write;
use std::io::{self, Write as _};
use std::num::NonZeroUsize;

use ansi_width::ansi_width;
use colored::Colorize;
use regex::{Captures, RegexBuilder, escape};
use simd_csv::{ByteRecord, Selector, StringRecord};
use unicode_width::UnicodeWidthStr;

use crate::CliResult;
use crate::config::{Config, Delimiter};
use crate::utils::{self, ColorMode};

static USAGE: &str = "
Prints flattened records such that fields are labeled separated by a new line.
This mode is particularly useful for viewing one record at a time.

There is also a condensed view (-c or --condense) that will shorten the
contents of each field to provide a summary view.

Pipe into \"less -r\" if you need to page the result, and use --color=always
not to lose the colors:

    $ xan flatten --color=always file.csv | less -Sr

Usage:
    xan flatten [options] [<input>]
    xan f [options] [<input>]

flatten options:
    -s, --select <arg>           Select the columns to visualize. See 'xan select -h'
                                 for the full syntax.
    -l, --limit <n>              Maximum number of rows to read. Defaults to read the whole
                                 file.
    -c, --condense               Don't wrap cell values on new lines but truncate them
                                 with ellipsis instead.
    -w, --wrap                   Wrap cell values all while minding the header's indent.
    -F, --flatter                Even flatter representation alternating column name and content
                                 on different lines in the output. Useful to display cells containing
                                 large chunks of text.
    -W, --row-sep <sep>          Separate rows in the output with the given string, instead of
                                 displaying a header with row index. If an empty string is
                                 given, e.g. --row-separator '', will not separate rows at all.
    --csv                        Write the result as a CSV file with the row,field,value columns
                                 instead. Can be seen as unpivoting the whole file.
    --cols <num>                 Width of the graph in terminal columns, i.e. characters.
                                 Defaults to using all your terminal's width or 80 if
                                 terminal's size cannot be found (i.e. when piping to file).
                                 Can also be given as a ratio or percentage of the terminal's width
                                 e.g. \"45%\" or \"0.5\".
    -R, --rainbow                Alternating colors for cells, rather than color by value type.
    --color <when>               When to color the output using ANSI escape codes.
                                 Use `auto` for automatic detection, `never` to
                                 disable colors completely and `always` to force
                                 colors, even when the output could not handle them.
                                 [default: auto]
    -S, --split <cols>           Split columns containing multiple values separated by --sep
                                 to be displayed as a list.
    --sep <sep>                  Delimiter separating multiple values in cells split
                                 by -S/--split. [default: |]
    -r, --highlight-regex <pat>  Highlight parts of cells matching given regex pattern.
                                 Will not work with -R/--rainbow.
    -H, --highlight              Highlight text wrapped in some xml tag (`<em>`, by default).
                                 See --highlight-tag to customize highlighted xml tag name.
                                 Will not work with -R/--rainbow.
    --highlight-tag <name>       Change the xml tag name used for -H/--highlight. Ignored if -H not given.
                                 [default: em]
    -i, --ignore-case            If given, pattern given to -r/--highlight-regex will be case-insensitive.
    -N, --non-empty              For each row, only show non-empty values. This can be useful
                                 when the data is sparse.
    --hide-headers               Don't print header names before cell values.
    -G, --grid-cols <n>          Number of rows to print side by side. Implies -c/--condense.

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout. Only used
                           when --csv is set.
    -n, --no-headers       When set, the first row will not be interpreted
                           as headers. When set, the name of each field
                           will be its index.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character.
";

#[derive(Deserialize)]
struct Args {
    arg_input: Option<String>,
    flag_select: Selector,
    flag_limit: Option<NonZeroUsize>,
    flag_condense: bool,
    flag_wrap: bool,
    flag_flatter: bool,
    flag_row_sep: Option<String>,
    flag_cols: Option<String>,
    flag_rainbow: bool,
    flag_csv: bool,
    flag_color: ColorMode,
    flag_split: Option<Selector>,
    flag_sep: String,
    flag_highlight_regex: Option<String>,
    flag_highlight: bool,
    flag_highlight_tag: String,
    flag_ignore_case: bool,
    flag_no_headers: bool,
    flag_non_empty: bool,
    flag_hide_headers: bool,
    flag_grid_cols: Option<NonZeroUsize>,
    flag_delimiter: Option<Delimiter>,
    flag_output: Option<String>,
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let mut args: Args = utils::get_args(USAGE, argv)?;
    args.flag_color.apply();

    if args.flag_highlight {
        args.flag_ignore_case = true;
    }

    if args.flag_highlight && args.flag_highlight_regex.is_some() {
        Err("-r/--highlight-regex does not work with -H/--highlight!")?;
    }

    if args.flag_rainbow && args.flag_highlight_regex.is_some() {
        Err("-R/--rainbow does not work with -r/--highlight-regex!")?;
    }

    if args.flag_rainbow && args.flag_highlight {
        Err("-R/--rainbow does not work with -H/--highlight!")?;
    }

    if args.flag_grid_cols.is_some() {
        args.flag_condense = true;
    }

    let modalities = args.flag_wrap as u8 + args.flag_condense as u8 + args.flag_flatter as u8;

    if modalities > 1 {
        Err("must choose only one of -w/--wrap, -c/--condense or -F/--flatter!")?;
    }

    let rconfig = Config::new(&args.arg_input)
        .delimiter(args.flag_delimiter)
        .no_headers(args.flag_no_headers);

    let mut record_index: usize = 0;

    if args.flag_csv {
        let mut rdr = rconfig.simd_reader()?;
        let byte_headers = rdr.byte_headers()?.clone();
        let sel = rdr.select(&args.flag_select)?;

        let mut wtr = Config::new(&args.flag_output).simd_writer()?;

        let mut output_record = ByteRecord::new();
        output_record.push_field(b"row");
        output_record.push_field(b"field");
        output_record.push_field(b"value");

        wtr.write_byte_record(&output_record)?;

        let mut record = ByteRecord::new();

        while rdr.read_byte_record(&mut record)? {
            for (h, cell) in sel.select(&byte_headers).zip(sel.select(&record)) {
                output_record.clear();
                output_record.push_field(record_index.to_string().as_bytes());
                output_record.push_field(h);
                output_record.push_field(cell);

                wtr.write_byte_record(&output_record)?;
            }

            record_index += 1;

            if let Some(limit) = args.flag_limit {
                if record_index >= limit.get() {
                    break;
                }
            }
        }

        return Ok(wtr.flush()?);
    }

    let mut rdr = rconfig.simd_reader()?;
    let sel = rdr.select(&args.flag_select)?;
    let byte_headers = rdr.byte_headers()?;

    let split_sel_opt = args
        .flag_split
        .map(|cols| {
            cols.select(
                &sel.select(byte_headers).collect::<ByteRecord>(),
                !rconfig.no_headers,
            )
        })
        .transpose()?;

    let pattern = if args.flag_highlight {
        let tag = escape(&args.flag_highlight_tag);
        Some(format!(r"<{tag}>(.+?)</{tag}>"))
    } else {
        args.flag_highlight_regex
    };

    let highlight_pattern = pattern
        .as_ref()
        .map(|pat| {
            RegexBuilder::new(pat)
                .case_insensitive(args.flag_ignore_case)
                .build()
        })
        .transpose()?;

    let mut cols = utils::acquire_term_cols_ratio(&args.flag_cols)?;

    if let Some(grid_cols) = args.flag_grid_cols {
        cols = (cols / grid_cols.get()).saturating_sub(grid_cols.get() - 1);

        if cols < 20 {
            Err("-G/--grid-cols did not leave enough space per row!")?;
        }
    }

    let potential_headers = rdr.byte_headers()?.clone().into_string_record()?;
    let potential_headers = sel.select(&potential_headers).collect::<StringRecord>();
    let mut headers: Vec<String> = Vec::new();

    for (i, header) in potential_headers.iter().enumerate() {
        let header = match rconfig.no_headers {
            true => i.to_string(),
            false => header.to_string(),
        };
        headers.push(header);
    }

    headers = headers
        .into_iter()
        .map(|name| utils::sanitize_text_for_single_line_printing(&name))
        .collect();

    let max_header_width = headers
        .iter()
        .map(|h| h.width())
        .max()
        .ok_or("file is empty")?
        .min(cols / 2);

    let mut record = StringRecord::new();

    let max_value_width = cols - max_header_width - 1;

    let prepare_cell = |i: usize, cell: &str, offset: usize| -> String {
        let cell = match cell {
            "" => "<empty>",
            _ => cell,
        };

        let cell_colorizer = if args.flag_rainbow {
            utils::colorizer_by_rainbow(i, cell)
        } else {
            utils::colorizer_by_type(cell)
        };

        let cell = if args.flag_condense {
            utils::unicode_aware_ellipsis(
                &utils::sanitize_text_for_single_line_printing(cell),
                max_value_width.saturating_sub(offset),
            )
        } else if args.flag_wrap {
            utils::wrap(
                &utils::sanitize_text_for_multi_line_printing(cell),
                max_value_width.saturating_sub(offset),
                max_header_width + 1 + offset,
            )
        } else {
            cell.to_string()
        };

        let mut cell = match (cell_colorizer.highlightable_color(), &highlight_pattern) {
            (Some(fg), Some(pattern)) => pattern
                .replace_all(&cell, |caps: &Captures| {
                    let content = if args.flag_highlight {
                        &caps[1]
                    } else {
                        &caps[0]
                    };
                    let mut r = String::from("\x1b[0;1;31m");
                    r.push_str(content);
                    r.push_str("\x1b[0;");
                    r.push_str(&fg);
                    r.push('m');
                    r
                })
                .into_owned(),
            _ => cell,
        };

        if !args.flag_condense {
            cell = utils::highlight_problematic_string_features(&cell);
        }

        cell_colorizer.colorize(&cell).to_string()
    };

    let display_headers = headers
        .iter()
        .map(|header| {
            if args.flag_flatter {
                utils::highlight_problematic_string_features(header)
            } else {
                utils::unicode_aware_highlighted_pad_with_ellipsis(
                    false,
                    header,
                    max_header_width + 1,
                    " ",
                    true,
                )
            }
        })
        .collect::<Vec<_>>();

    let padding = " ".repeat(cols);

    let mut output = io::stdout();
    let mut flattened_record = String::new();
    let mut flattened_row_opt: Option<Vec<String>> = args.flag_grid_cols.is_some().then(Vec::new);

    fn flush_flattened_row(
        flattened_row: &[String],
        cols: usize,
        padding: &str,
        output: &mut io::Stdout,
    ) -> io::Result<()> {
        let mut all_lines = flattened_row
            .iter()
            .map(|record| record.lines())
            .collect::<Vec<_>>();

        loop {
            let mut seen_anything = false;

            for (i, lines) in all_lines.iter_mut().enumerate() {
                if i > 0 {
                    write!(output, " ")?;
                }

                if let Some(line) = lines.next() {
                    seen_anything = true;
                    write!(
                        output,
                        "{}",
                        utils::unicode_aware_pad(false, line, cols, " ", Some(ansi_width(line)))
                    )?;
                } else {
                    write!(output, "{padding}")?;
                }
            }

            writeln!(output)?;

            if !seen_anything {
                break;
            }
        }

        Ok(())
    }

    while rdr.read_record(&mut record)? {
        if record_index > 0 {
            if let Some(separator) = &args.flag_row_sep {
                if !separator.is_empty() {
                    writeln!(&mut flattened_record, "{}", &separator)?;
                }
            } else if args.flag_grid_cols.is_none() {
                writeln!(&mut flattened_record)?;
            }
        }

        if args.flag_row_sep.is_none() {
            writeln!(
                &mut flattened_record,
                "{}",
                format!("Row n°{record_index}").bold()
            )?;
            writeln!(&mut flattened_record, "{}", "─".repeat(cols).dimmed())?;
        }

        for (i, (header, cell)) in display_headers.iter().zip(sel.select(&record)).enumerate() {
            if args.flag_non_empty && cell.is_empty() {
                continue;
            }

            // Split cell
            if matches!(&split_sel_opt, Some(split_sel) if !cell.is_empty() && split_sel.contains(&i))
            {
                let mut first: bool = true;

                if !args.flag_hide_headers {
                    write!(&mut flattened_record, "{header}")?;
                }

                for sub_cell in cell.split(&args.flag_sep) {
                    let sub_cell = prepare_cell(i, sub_cell, 2);

                    if first {
                        first = false;
                        writeln!(&mut flattened_record, "- {sub_cell}")?;
                    } else {
                        writeln!(
                            &mut flattened_record,
                            "{}- {}",
                            " ".repeat(max_header_width + 1),
                            sub_cell
                        )?;
                    }
                }

                writeln!(&mut flattened_record)?;

                continue;
            }

            // Regular cell
            let cell = prepare_cell(i, cell, 0);

            if args.flag_flatter {
                if !args.flag_hide_headers {
                    writeln!(&mut flattened_record, "{header}")?;
                }
                writeln!(&mut flattened_record, "{cell}\n")?;
            } else {
                if !args.flag_hide_headers {
                    write!(&mut flattened_record, "{header}")?;
                }
                writeln!(&mut flattened_record, "{cell}")?;
            }
        }

        record_index += 1;

        if let Some(flattened_row) = &mut flattened_row_opt {
            if flattened_row.len() == args.flag_grid_cols.unwrap().get() {
                flush_flattened_row(flattened_row, cols, &padding, &mut output)?;

                flattened_row.clear();
            }

            flattened_row.push(flattened_record.clone());
        } else {
            write!(&mut output, "{flattened_record}")?;
        }

        flattened_record.clear();

        if let Some(limit) = args.flag_limit {
            if record_index >= limit.get() {
                break;
            }
        }
    }

    if let Some(flattened_row) = &flattened_row_opt {
        flush_flattened_row(flattened_row, cols, &padding, &mut output)?;
    }

    Ok(())
}
