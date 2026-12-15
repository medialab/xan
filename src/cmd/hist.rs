use std::collections::BTreeMap;
use std::io::{Write, stdout};

use colored::Colorize;
use jiff::{Unit, civil::Date};
use simd_csv::{ByteRecord, Selector};
use unicode_width::UnicodeWidthStr;

use crate::CliResult;
use crate::collections::{IndexMap, index_map::Entry, new_index_map};
use crate::config::{Config, Delimiter};
use crate::scales::{PowerExponent, Scale, ScaleType};
use crate::temporal;
use crate::utils::{self, ColorMode};

const SMALL_BAR_CHARS: [&str; 2] = ["╸", "━"]; // "╾"
const MEDIUM_BAR_CHARS: [&str; 1] = ["■"];
const LARGE_BAR_CHARS: [&str; 8] = ["▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];

static USAGE: &str = "
Print horizontal histograms for the given CSV file with each row representing
a bar in the graph.

This command is often used with the `frequency` or `bins` commands:

    $ xan freq -s username tweets.csv | xan hist

    $ xan bins -s retweet_count,like_count tweets.csv | xan hist

Else, this command expects a CSV file with the following columns:

    - \"field\" (optional): the name of a histogram to print
    - \"value\": a single bar's label
    - \"count\": a single bar's represented numerical value

You can always customize those column names through the -f/--field, -l/--label
and -v/--value flags respectively.

Usage:
    xan hist [options] [<input>]
    xan hist --help

hist options:
    --name <name>            Name of the represented field when no field column is
                             present. [default: unknown].
    -f, --field <name>       Name of the field column. I.e. the one containing
                             the represented value (remember this command can
                             print several histograms). [default: field].
    -l, --label <name>       Name of the label column. I.e. the one containing the
                             label for a single bar of the histogram. [default: value].
    -v, --value <name>       Name of the count column. I.e. the one containing the value
                             for each bar. [default: count].
    -B, --bar-size <size>    Size of the bar characters between \"small\", \"medium\"
                             and \"large\". [default: medium].
    --cols <num>             Width of the graph in terminal columns, i.e. characters.
                             Defaults to using all your terminal's width or 80 if
                             terminal's size cannot be found (i.e. when piping to file).
                             Can also be given as a ratio or percentage of the terminal's width
                             e.g. \"45%\" or \"0.5\".
    -R, --rainbow            Alternating colors for the bars.
    -m, --domain-max <type>  If \"max\" max bar length will be scaled to the
                             max bar value. If \"sum\", max bar length will be scaled to
                             the sum of bar values (i.e. sum of bar lengths will be 100%).
                             Can also be an absolute numerical value, to clamp the bars
                             or make sure different histograms are represented using the
                             same scale.
                             [default: max]
    -c, --category <col>     Name of the categorical column that will be used to
                             assign distinct colors per category.
                             Incompatible with -R, --rainbow.
    --color <when>           When to color the output using ANSI escape codes.
                             Use `auto` for automatic detection, `never` to
                             disable colors completely and `always` to force
                             colors, even when the output could not handle them.
                             [default: auto]
    -P, --hide-percent       Don't show percentages.
    --hide-labels             Don't show bar labels.
    -u, --unit <unit>        Value unit.
    -D, --dates              Set to indicate your values are dates (supporting year, year-month or
                             year-month-day). This will sort the bars by date, and add missing dates.
    -G, --compress-gaps <n>  If given, will compress gaps of minimum <n> consecutive
                             entries set to 0 and replace it with an ellipsis.
    --scale <scale>          Apply a scale to the values. Can be one of \"lin\", \"pow\",
                             \"sqrt\", \"pow(custom_exponent)\" like \"pow(4.5)\", \"log\",
                             \"log2\", \"log10\" or \"log(custom_base)\" like \"log(2.5)\".
                             [default: lin]
    --log                    Use a log scale, shorthand for --scale=log.

Common options:
    -h, --help             Display this message
    -n, --no-headers       When set, the file will be considered as having no
                           headers.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character.
";

#[derive(Deserialize)]
struct Args {
    arg_input: Option<String>,
    flag_no_headers: bool,
    flag_delimiter: Option<Delimiter>,
    flag_field: Selector,
    flag_label: Selector,
    flag_value: Selector,
    flag_cols: Option<String>,
    flag_color: ColorMode,
    flag_domain_max: String,
    flag_rainbow: bool,
    flag_name: String,
    flag_hide_percent: bool,
    flag_hide_labels: bool,
    flag_unit: Option<String>,
    flag_category: Option<Selector>,
    flag_bar_size: String,
    flag_dates: bool,
    flag_compress_gaps: Option<usize>,
    flag_scale: ScaleType,
    flag_log: bool,
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let mut args: Args = utils::get_args(USAGE, argv)?;

    if args.flag_log {
        args.flag_scale = ScaleType::ln();
    }

    args.flag_color.apply();
    let conf = Config::new(&args.arg_input)
        .delimiter(args.flag_delimiter)
        .no_headers(args.flag_no_headers);

    if args.flag_category.is_some() && args.flag_rainbow {
        Err("-c, --category cannot work with -R, --rainbow")?;
    }

    let mut out = stdout();

    let mut rdr = conf.simd_reader()?;
    let headers = rdr.byte_headers()?.clone();

    let err_msg = |err| {
        format!(
            "{err}\nxan hist expects a field?,value,count CSV input (typically produced by `xan freq` or `xan bins`)!\nSee xan hist --help for more info."
        )
    };

    let label_pos = rdr.select_one(&args.flag_label).map_err(err_msg)?;

    let value_pos = rdr.select_one(&args.flag_value).map_err(err_msg)?;

    let field_pos_option = rdr.select_one(&args.flag_field).ok();

    let mut histograms = Histograms::new();

    let mut record = ByteRecord::new();

    let category_column_index = args
        .flag_category
        .as_ref()
        .map(|name| rdr.select_one(name))
        .transpose()?;

    let mut category_colors: IndexMap<String, usize> = new_index_map();
    let mut categories_overflow: Vec<String> = Vec::new();

    while rdr.read_byte_record(&mut record)? {
        let field = match field_pos_option {
            Some(field_pos) => String::from_utf8_lossy(&record[field_pos]).into_owned(),
            None => args.flag_name.clone(),
        };
        let label = utils::sanitize_text_for_single_line_printing(&String::from_utf8_lossy(
            &record[label_pos],
        ));
        let value = fast_float::parse::<f64, &[u8]>(&record[value_pos])
            .map_err(|_| "could not parse value")?;

        if args.flag_scale.is_logarithmic() && (value <= 0.0 || (value > 0.0 && value < 1.0)) {
            Err(format!(
                "{} value cannot work with a log scale!",
                value.to_string().cyan()
            ))?;
        }

        if let Some(category_col) = category_column_index {
            let category = String::from_utf8_lossy(&record[category_col]).into_owned();

            if !category.is_empty() {
                let next_index = category_colors.len();

                match category_colors.entry(category.clone()) {
                    Entry::Vacant(entry) => {
                        if next_index < 7 {
                            entry.insert(next_index);
                            histograms.add(field, label, value, Some(next_index));
                        } else {
                            // NOTE: beware O(n) lol
                            if !categories_overflow.contains(&category) {
                                categories_overflow.push(category);
                            }

                            histograms.add(field, label, value, None);
                        }
                    }
                    Entry::Occupied(entry) => {
                        histograms.add(field, label, value, Some(*entry.get()));
                    }
                };
            } else {
                histograms.add(field, label, value, None);
            }
        } else {
            histograms.add(field, label, value, None);
        }
    }

    let cols = utils::acquire_term_cols_ratio(&args.flag_cols)?;

    let unit = args.flag_unit.as_deref().unwrap_or("");

    for histogram in histograms.iter_mut() {
        if histogram.len() == 0 {
            continue;
        }

        if args.flag_dates {
            histogram.complete_dates()?;
        }

        if args.flag_category.is_some() {
            histogram.collapse();
        }

        let sum = histogram.sum();

        let domain_max = match args.flag_domain_max.as_str() {
            "max" => histogram.max().unwrap(),
            "sum" => match args.flag_scale {
                ScaleType::Logarithmic(_) => histogram.product(), // sum log(a) = log (prod(a))
                ScaleType::Power(exponent) => histogram.inv_sum_of_pow(exponent), // sum(x^k) = [(sum(x^k))^(1/k)]^k
                ScaleType::Linear => histogram.sum(),
            },
            d => match d.parse::<f64>() {
                Ok(f) => f,
                _ => Err("unknown -m/--domain-max. Should be one of \"sum\", \"max\".")?,
            },
        };

        if domain_max <= 0.0 {
            Err("-m/--domain-max should be >= 0!")?;
        }

        writeln!(
            &mut out,
            "\nHistogram for {} (bars: {}, sum: {}{}, max: {}{}){}:\n",
            histogram.field.green(),
            utils::format_number(histogram.len()).cyan(),
            utils::format_number(sum).cyan(),
            unit.cyan(),
            utils::format_number(histogram.max().unwrap()).cyan(),
            unit.cyan(),
            if args.flag_scale.is_linear() {
                "".to_string()
            } else {
                format!(", {} scale", args.flag_scale.to_string().cyan())
            }
        )?;

        let pct_cols: usize = if args.flag_hide_percent { 0 } else { 8 };

        if cols < 30 {
            Err("You did not provide enough --cols to print anything!")?;
        }

        let value_max_width_unit_addendum = match &args.flag_unit {
            None => 0,
            Some(unit) => unit.width(),
        };

        let remaining_cols = cols - pct_cols;
        let count_cols = histogram.value_max_width().unwrap();
        let label_cols = if args.flag_hide_labels {
            0
        } else {
            usize::min(
                (remaining_cols as f64 * 0.4).floor() as usize,
                histogram.label_max_width().unwrap(),
            )
        };
        let separators_cols = if args.flag_hide_labels { 3 } else { 4 };
        let bar_cols = remaining_cols
            - (count_cols + value_max_width_unit_addendum)
            - label_cols
            - separators_cols;

        let mut odd = false;

        let chars: &[&str] = match args.flag_bar_size.as_str() {
            "small" => &SMALL_BAR_CHARS,
            "medium" => &MEDIUM_BAR_CHARS,
            "large" => &LARGE_BAR_CHARS,
            _ => Err("unknown -B, --bar-size. Should be one of \"small\", \"medium\", \"large\".")?,
        };

        let scale = Scale::new(
            args.flag_scale,
            (
                if args.flag_scale.disallows_zero() {
                    1.0
                } else {
                    0.0
                },
                domain_max,
            ),
            (0.0, bar_cols as f64),
        );

        for (i, bar_opt) in histogram
            .compressed_bars(args.flag_compress_gaps)
            .into_iter()
            .enumerate()
        {
            if bar_opt.is_none() {
                writeln!(&mut out, "...")?;
                continue;
            }

            let bar = bar_opt.unwrap();

            let bar_width = if scale.is_logarithmic() && bar.value == 0.0 {
                0.0
            } else {
                scale.map(bar.value)
            };

            let mut bar_as_chars =
                utils::unicode_aware_rpad(&create_bar(chars, bar_width), bar_cols, " ").clear();

            // Categorical colors
            if category_column_index.is_some() {
                if let Some(color_index) = bar.category {
                    bar_as_chars = utils::colorizer_by_rainbow(color_index, &bar_as_chars)
                        .colorize(&bar_as_chars);
                } else {
                    bar_as_chars = bar_as_chars.dimmed();
                }
            }
            // Rainbow
            else if args.flag_rainbow {
                bar_as_chars =
                    utils::colorizer_by_rainbow(i, &bar_as_chars).colorize(&bar_as_chars);
            }
            // Stripes
            else {
                if odd {
                    bar_as_chars = match args.flag_bar_size.as_str() {
                        "large" => bar_as_chars.dimmed(),
                        _ => bar_as_chars.bright_black(),
                    };
                }

                odd = !odd;
            }

            let label = utils::unicode_aware_rpad_with_ellipsis(&bar.label, label_cols, " ");
            let label = match bar.label.as_str() {
                "<rest>" | "<null>" | "<NaN>" | "<empty>" => label.dimmed(),
                _ => label.normal(),
            };

            let count = utils::unicode_aware_lpad_with_ellipsis(
                &utils::format_number(bar.value),
                count_cols,
                " ",
            );

            writeln!(
                &mut out,
                "{}|{}{}{}|{}|",
                if args.flag_hide_labels {
                    "".normal()
                } else {
                    format!("{} ", label).normal()
                },
                if bar.value == 0.0 {
                    count.dimmed()
                } else {
                    count.cyan()
                },
                unit.cyan(),
                if args.flag_hide_percent {
                    "".to_string().normal()
                } else {
                    format!(" {:>6.2}%", bar.value / sum * 100.0).purple()
                },
                bar_as_chars
            )?;
        }

        // Printing the categorical legend
        if let Some(category_col) = category_column_index {
            let category_column_name =
                std::str::from_utf8(&headers[category_col]).expect("could not decode header");

            writeln!(&mut out, "\nColors by {}:", category_column_name.green())?;

            for (category, color_index) in &category_colors {
                writeln!(
                    &mut out,
                    " {}  {}",
                    utils::colorizer_by_rainbow(*color_index, "■").colorize("■"),
                    &utils::colorizer_by_rainbow(*color_index, category).colorize(category),
                )?;
            }

            if !categories_overflow.is_empty() {
                let others = categories_overflow
                    .iter()
                    .map(|label| label.dimmed().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");

                writeln!(&mut out, " {}  {}", "■".dimmed(), &others)?;
            }
        }
    }

    writeln!(&mut out)?;

    Ok(())
}

fn create_bar(chars: &[&str], width: f64) -> String {
    let f = width.fract();

    if f < f64::EPSILON {
        chars[chars.len() - 1].repeat(width as usize)
    } else {
        let mut string = chars[chars.len() - 1].repeat(width.floor() as usize);

        let padding = chars[((chars.len() - 1) as f64 * f).floor() as usize];
        string.push_str(padding);

        string
    }
}

#[derive(Debug)]
struct Bar {
    label: String,
    value: f64,
    category: Option<usize>,
}

#[derive(Debug)]
struct Histogram {
    field: String,
    bars: Vec<Bar>,
}

impl Histogram {
    fn len(&self) -> usize {
        self.bars.len()
    }

    fn max(&self) -> Option<f64> {
        let mut max: Option<f64> = None;

        for bar in self.bars.iter() {
            let n = bar.value;

            max = match max {
                None => Some(n),
                Some(m) => Some(f64::max(n, m)),
            };
        }

        max
    }

    fn sum(&self) -> f64 {
        self.bars.iter().map(|bar| bar.value).sum()
    }

    fn inv_sum_of_pow(&self, exponent: PowerExponent) -> f64 {
        let sum_of_pow = self.bars.iter().map(|bar| exponent.apply(bar.value)).sum();
        exponent.invert(sum_of_pow)
    }

    fn product(&self) -> f64 {
        self.bars.iter().map(|bar| bar.value).product()
    }

    fn compressed_bars(&self, min_gap_size_opt: Option<usize>) -> Vec<Option<&Bar>> {
        match min_gap_size_opt {
            Some(min_gaph_size) => {
                let mut result = Vec::with_capacity(self.bars.len());

                let mut i: usize = 0;

                while i < self.bars.len() {
                    let bar = &self.bars[i];

                    if bar.value == 0.0 {
                        let mut j: usize = i + 1;
                        let mut streak: usize = 1;

                        while j < self.bars.len() {
                            let next_bar = &self.bars[j];

                            if next_bar.value == 0.0 {
                                streak += 1;
                            } else {
                                break;
                            }

                            j += 1;
                        }

                        if streak >= min_gaph_size {
                            i = j;
                            result.push(None);
                            continue;
                        }
                    }

                    result.push(Some(bar));
                    i += 1;
                }

                result
            }
            None => self.bars.iter().map(Some).collect(),
        }
    }

    fn label_max_width(&self) -> Option<usize> {
        self.bars.iter().map(|bar| bar.label.width()).max()
    }

    fn value_max_width(&self) -> Option<usize> {
        self.bars
            .iter()
            .map(|bar| utils::format_number(bar.value).len())
            .max()
    }

    fn collapse(&mut self) {
        let mut last_label_opt: Option<&str> = None;

        for bar in self.bars.iter_mut() {
            match last_label_opt {
                None => last_label_opt = Some(&bar.label),
                Some(last_label) => {
                    if last_label == bar.label {
                        bar.label = "".to_string();
                    } else {
                        last_label_opt = Some(&bar.label);
                    }
                }
            }
        }
    }

    fn complete_dates(&mut self) -> Result<(), String> {
        if self.bars.is_empty() {
            return Ok(());
        }

        let mut dates: Vec<(Date, Bar)> = Vec::with_capacity(self.bars.len());
        let mut current_unit_opt: Option<Unit> = None;

        for bar in self.bars.drain(0..) {
            if let Some(partial_date) = temporal::parse_partial_date(&bar.label) {
                match current_unit_opt {
                    None => {
                        current_unit_opt = Some(partial_date.as_unit());
                    }
                    Some(current_unit) if partial_date.as_unit() != current_unit => {
                        return Err("date formats are not homogeneous!".to_string());
                    }
                    _ => (),
                };

                dates.push((partial_date.into_inner(), bar));
            } else {
                return Err(format!("could not parse date \"{}\"!", &bar.label));
            }
        }

        let unit = current_unit_opt.unwrap();

        dates.sort_by_key(|a| a.0);

        let mut previous_date_opt: Option<Date> = None;

        for (date, bar) in dates {
            match previous_date_opt {
                None => {
                    previous_date_opt = Some(date);
                }
                Some(mut previous_date) => {
                    if date == previous_date {
                        self.bars.last_mut().unwrap().value += bar.value;

                        continue;
                    }

                    loop {
                        let expected_date = temporal::next_partial_date(unit, &previous_date);

                        if expected_date == date {
                            break;
                        }

                        self.bars.push(Bar {
                            label: temporal::format_partial_date(unit, &expected_date),
                            value: 0.0,
                            category: None,
                        });

                        previous_date = expected_date;
                    }

                    previous_date_opt = Some(date);
                }
            }

            self.bars.push(bar);
        }

        Ok(())
    }
}

#[derive(Debug)]
struct Histograms {
    histograms: BTreeMap<String, Histogram>,
}

impl Histograms {
    pub fn new() -> Self {
        Histograms {
            histograms: BTreeMap::new(),
        }
    }

    pub fn add(&mut self, field: String, label: String, value: f64, category: Option<usize>) {
        self.histograms
            .entry(field.clone())
            .and_modify(|h| {
                h.bars.push(Bar {
                    label: label.clone(),
                    value,
                    category,
                })
            })
            .or_insert_with(|| Histogram {
                field,
                bars: vec![Bar {
                    label,
                    value,
                    category,
                }],
            });
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Histogram> {
        self.histograms.values_mut()
    }
}
