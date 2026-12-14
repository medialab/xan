use std::env;
use std::io::{self, IsTerminal, Write};
use std::num::NonZeroU8;
use std::str::FromStr;

use colored::{self, ColoredString, Colorize};
use numfmt::{Formatter, Precision, Scales};
use simd_csv::{ByteRecord, Selection, Selector, StringRecord};
use unicode_width::UnicodeWidthStr;

use crate::CliResult;
use crate::config::{Config, Delimiter};
use crate::read::LeakySponge;
use crate::utils::{self, ColorMode, DataType};

use crate::tui::{FrameTheme, ViewApp};

#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub enum ComplexToggle {
    #[default]
    Auto,
    Never,
    Always,
}

impl ComplexToggle {
    fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum FrameIntensity {
    Low,
    Medium,
    High,
}

trait FrameIntensityExt {
    fn frame_intensity(&self, intensity: FrameIntensity) -> ColoredString;
}

impl<T: AsRef<str>> FrameIntensityExt for T {
    fn frame_intensity(&self, intensity: FrameIntensity) -> ColoredString {
        let as_ref = self.as_ref();

        match intensity {
            FrameIntensity::Low => as_ref.dimmed().bright_black(),
            FrameIntensity::Medium => as_ref.bright_black(),
            FrameIntensity::High => as_ref.dimmed(),
        }
    }
}

impl FrameIntensity {
    fn tui_style(self) -> ratatui::style::Style {
        use ratatui::style::{Color, Modifier, Style};

        let base = Style::new().remove_modifier(Modifier::BOLD | Modifier::ITALIC);

        match self {
            FrameIntensity::Low => base.fg(Color::DarkGray).add_modifier(Modifier::DIM),
            FrameIntensity::Medium => base.fg(Color::DarkGray),
            FrameIntensity::High => base
                .fg(Color::Reset)
                .bg(Color::Reset)
                .add_modifier(Modifier::DIM),
        }
    }
}

fn prepend(record: &StringRecord, cell_value: &str) -> StringRecord {
    let mut new_record = StringRecord::new();
    new_record.push_field(cell_value);
    new_record.extend(record);

    new_record
}

const HEADERS_ROWS: usize = 8;
const MAX_RATIO_EXTEND: f64 = 0.75;
const MAX_RATIO_TUI: f64 = 0.4;

type BoxCharsArray = [char; 11];

#[repr(u8)]
enum BoxChar {
    CornerUpLeft,
    CornerUpRight,
    CornerBottomLeft,
    CornerBottomRight,
    CrossLeft,
    CrossRight,
    CrossBottom,
    CrossUp,
    CrossFull,
    Horizontal,
    Vertical,
}

const BOX_CHARS: BoxCharsArray = ['┌', '┐', '└', '┘', '┤', '├', '┬', '┴', '┼', '─', '│'];
const ROUNDED_BOX_CHARS: BoxCharsArray = ['╭', '╮', '╰', '╯', '┤', '├', '┬', '┴', '┼', '─', '│'];
const INVISIBLE_BOX_CHARS: BoxCharsArray = [' '; 11];

struct ViewTheme {
    padding: &'static str,
    index_column_header: &'static str,
    box_chars: BoxCharsArray,
    hr_under_headers: bool,
    external_borders: bool,
    striped: bool,
}

impl Default for ViewTheme {
    fn default() -> Self {
        Self {
            padding: " ",
            index_column_header: "-",
            box_chars: BOX_CHARS,
            hr_under_headers: true,
            external_borders: true,
            striped: false,
        }
    }
}

impl ViewTheme {
    // Themes beyond default
    fn borderless() -> Self {
        Self {
            index_column_header: " ",
            box_chars: INVISIBLE_BOX_CHARS,
            hr_under_headers: false,
            external_borders: false,
            ..Self::default()
        }
    }

    fn compact() -> Self {
        Self {
            padding: "",
            index_column_header: " ",
            box_chars: INVISIBLE_BOX_CHARS,
            hr_under_headers: false,
            external_borders: false,
            ..Self::default()
        }
    }

    fn rounded() -> Self {
        Self {
            box_chars: ROUNDED_BOX_CHARS,
            ..Self::default()
        }
    }

    fn slim() -> Self {
        Self {
            index_column_header: " ",
            external_borders: false,
            ..Self::default()
        }
    }

    fn striped() -> Self {
        Self {
            padding: "",
            index_column_header: " ",
            box_chars: INVISIBLE_BOX_CHARS,
            hr_under_headers: false,
            external_borders: false,
            striped: true,
        }
    }

    // Methods
    #[inline]
    fn horizontal_box(&self) -> String {
        self.box_chars[BoxChar::Horizontal as usize].to_string()
    }

    #[inline]
    fn corner_up_left(&self) -> char {
        self.box_chars[BoxChar::CornerUpLeft as usize]
    }

    #[inline]
    fn corner_up_right(&self) -> char {
        self.box_chars[BoxChar::CornerUpRight as usize]
    }

    #[inline]
    fn corner_bottom_left(&self) -> char {
        self.box_chars[BoxChar::CornerBottomLeft as usize]
    }

    #[inline]
    fn corner_bottom_right(&self) -> char {
        self.box_chars[BoxChar::CornerBottomRight as usize]
    }

    #[inline]
    fn cross_left(&self) -> char {
        self.box_chars[BoxChar::CrossLeft as usize]
    }

    #[inline]
    fn cross_right(&self) -> char {
        self.box_chars[BoxChar::CrossRight as usize]
    }

    #[inline]
    fn cross_bottom(&self) -> char {
        self.box_chars[BoxChar::CrossBottom as usize]
    }

    #[inline]
    fn cross_up(&self) -> char {
        self.box_chars[BoxChar::CrossUp as usize]
    }

    #[inline]
    fn cross_full(&self) -> char {
        self.box_chars[BoxChar::CrossFull as usize]
    }

    #[inline]
    fn vertical(&self) -> char {
        self.box_chars[BoxChar::Vertical as usize]
    }

    fn tui_frame(&self, intensity: FrameIntensity) -> FrameTheme {
        use ratatui::widgets::BorderType;

        // the frozen separator is drawn with double lines, except for
        // invisible themes where its junctions must stay blank
        let invisible = self.box_chars == INVISIBLE_BOX_CHARS;

        FrameTheme {
            vertical: self.vertical(),
            horizontal: self.box_chars[BoxChar::Horizontal as usize],
            cross: self.cross_full(),
            tee_down: self.cross_bottom(),
            tee_up: self.cross_up(),
            tee_right: self.cross_right(),
            tee_left: self.cross_left(),
            corner_bottom_right: self.corner_bottom_right(),
            padding: self.padding.chars().count(),
            external_borders: self.external_borders,
            border_type: if self.box_chars == ROUNDED_BOX_CHARS {
                BorderType::Rounded
            } else {
                BorderType::Plain
            },
            separator_border_type: if invisible {
                BorderType::Plain
            } else {
                BorderType::Double
            },
            separator_tee_down: if invisible {
                self.cross_bottom()
            } else {
                '╥'
            },
            separator_tee_up: if invisible { self.cross_up() } else { '╨' },
            separator_cross: if invisible { self.cross_full() } else { '╫' },
            hr_under_headers: self.hr_under_headers,
            striped: self.striped,
            style: intensity.tui_style(),
        }
    }
}

impl FromStr for ViewTheme {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s.to_ascii_lowercase().as_str() {
            "table" => Self::default(),
            "borderless" => Self::borderless(),
            "compact" => Self::compact(),
            "rounded" => Self::rounded(),
            "slim" => Self::slim(),
            "striped" => Self::striped(),
            _ => return Err(format!("unknown \"{s}\" theme!")),
        })
    }
}

static USAGE: &str = "
Preview CSV data in the terminal in a human-friendly way with aligned columns,
shiny colors & all.

The command will by default try to display as many columns as possible but
will truncate cells/columns to avoid overflowing available terminal screen.

If you want to display all the columns using a pager, prefer using
the -p/--pager flag that internally rely on the ubiquitous \"less\"
command.

If you still want to use a pager manually, don't forget to use
the -e/--expand and --color=always flags before piping like so:

    $ xan view -e --color=always file.csv | less -SR

Finally, it is possible to customize the default behavior of this command through
the \"XAN_VIEW_ARGS\" environment variable. This variable takes a series of
supported flags: -t/--theme, -p/--pager, -l/--limit, -R/--rainbow, -E/--sanitize-emojis,
and -S/--significance, -I/--hide-index, --color, --repeat-headers, --reveal-whitespace
& -M/--hide-info. Other flags are ignored.

To use the `borderless` theme, hide the index column and restrict the number of
floating points decimals to be shown by default, here is how it would be done
through the \"XAN_VIEW_ARGS\" variable:

    $ XAN_VIEW_ARGS=\"-t borderless -S 5 -I\"

Use the --ignore-defaults flag to ignore this variable entirely, which is
recommended in scripts where the output should not depend on user preferences.

Usage:
    xan view [options] [<input>]
    xan v [options] [<input>]
    xan view --help

view options:
    -s, --select <arg>          Select the columns to visualize. See 'xan select -h'
                                for the full syntax.
    -t, --theme <name>          Theme for the table display, one of: \"table\", \"borderless\",
                                \"compact\", \"rounded\", \"slim\" or \"striped\".
                                [default: table]
    --name <name>               Name for the viewed table. Will default to the path of the file
                                if any or \"<stdin>\" when viewing standard input.
    --tui                       Display result in a terminal user interface.
    -p, --pager                 Automatically use the \"less\" command to page the results.
                                Ignored when stdout is not a terminal, e.g. when piping
                                or redirecting to a file. This flag does not work on windows!
    --no-pager                  Never page the results, even if -p/--pager is given or
                                set through the \"XAN_VIEW_ARGS\" environment variable.
    -A, --all                   Remove the row limit and display everything.
    -l, --limit <number>        Maximum of rows to read into memory. Use -A, --all or
                                set to 0 to disable the limit. Defaults to 100 rows, or 5 rows
                                when -T/--tee is set.
    -R, --rainbow               Alternating colors for columns, rather than color by value type.
    --cols <num>                Width of the graph in terminal columns, i.e. characters.
                                Defaults to using all your terminal's width or 80 if
                                terminal's size cannot be found (i.e. when piping to file).
                                Can also be given as a ratio or percentage of the terminal's width
                                e.g. \"45%\" or \"0.5\".
    --color <when>              When to color the output using ANSI escape codes.
                                Use `auto` for automatic detection, `never` to
                                disable colors completely and `always` to force
                                colors, even when the output could not handle them.
                                [default: auto]
    --frame-intensity <mode>    Color intensity of the table's frames. Can be used to subdue frame
                                color and be easier on the eye if required. Must be one of
                                \"low\", \"medium\" or \"high\".
                                [default: high]
    -e, --expand                Expand the table so that in can be easily piped to
                                a pager such as \"less\", with larger width constraints.
    -E, --sanitize-emojis       Replace emojis by their shortcode to avoid formatting issues.
    -S, --significance <n>      Maximum floating point significance used to format numbers.
    -k, --thousands-sep <sep>   Thousands separator to use when formatting values detected as numbers.
    -I, --hide-index            Hide the row index on the left.
    -M, --hide-info             Hide information about number of displayed columns, rows etc.
    --hide-headers              Hide the headers. Implied when -n, --no-headers is given.
    -g, --groupby <cols>        Isolate and emphasize groups of rows, represented by consecutive
                                rows with identical values in selected columns.
    -r, --right <col>           Force right alignment of selected columns.
    --repeat-headers <when>     When to repeat headers at the bottom of the printed table.
                                By default, the header is repeated when your terminal is too short
                                to display the full data, meaning you will need to scroll up to see
                                the headers. Use `auto` for automatic detection, `never` or `always`.
                                [default: auto]
    --reveal-whitespace <when>  When to reveal leading/trailing whitespace using mid dots and highlight
                                carriage return, tabulation, line feed etc. Those are by default
                                revealed when color is enabled for the output. Use `auto` for
                                automatic detection, `never` or `always`.
                                [default: auto]
    -T, --tee                   When used, will print the table to stderr and forward given stream
                                to stdout. Very useful to print transitional tables in pipes.
                                Default --limit will be set to 5 and implies --color=always
                                as well as --repeat-headers=never. Incompatible with -p/--pager,
                                but takes precedence over it when set through the
                                \"XAN_VIEW_ARGS\" environment variable.
    --ignore-env                Ignore flags overrides given to the \"XAN_VIEW_ARGS\" environment
                                variable.
    --diff                      Highlight cells that have different values than the equivalent one in the
                                row above them. This can be useful to identify near duplicates. Note
                                that this flag knows how to work with -g/--groupby so that the test resets
                                on each new group.

Common options:
    -h, --help             Display this message
    -n, --no-headers       When set, the first row will not considered as being
                           the file header.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character.
";

#[derive(Deserialize, Debug)]
struct Args {
    arg_input: Option<String>,
    flag_select: Selector,
    flag_pager: bool,
    flag_tui: bool,
    flag_no_pager: bool,
    flag_theme: String,
    flag_cols: Option<String>,
    flag_delimiter: Option<Delimiter>,
    flag_no_headers: bool,
    flag_color: ColorMode,
    flag_all: bool,
    flag_limit: Option<usize>,
    flag_rainbow: bool,
    flag_expand: bool,
    flag_frame_intensity: FrameIntensity,
    flag_sanitize_emojis: bool,
    flag_hide_index: bool,
    flag_hide_headers: bool,
    flag_hide_info: bool,
    flag_groupby: Option<Selector>,
    flag_right: Option<Selector>,
    flag_significance: Option<NonZeroU8>,
    flag_thousands_sep: Option<Delimiter>,
    flag_repeat_headers: ComplexToggle,
    flag_reveal_whitespace: ComplexToggle,
    flag_tee: bool,
    flag_diff: bool,
    flag_ignore_env: bool,
    flag_name: Option<String>,
}

impl Args {
    fn resolve(&mut self) {
        if self.flag_all {
            self.flag_limit = Some(0);
        }

        if self.flag_no_headers {
            self.flag_hide_headers = true;
        }

        // NOTE: paging makes no sense when stdout is not a terminal, and we don't
        // want the flag to force colors, expand the table etc. in this case.
        if self.flag_no_pager || !io::stdout().is_terminal() {
            self.flag_pager = false;
        }

        if (self.flag_pager || self.flag_tee || self.flag_tui) && !self.flag_color.is_never() {
            self.flag_color = ColorMode::Always;
        }

        if self.flag_limit.is_none() {
            self.flag_limit = Some(if self.flag_tee { 5 } else { 100 });
        }

        if self.flag_tui {
            self.flag_sanitize_emojis = true;
        }
    }

    fn infer_expand_max_ratio(&self) -> Option<f64> {
        if self.flag_pager || self.flag_expand {
            Some(MAX_RATIO_EXTEND)
        } else if self.flag_tui {
            Some(MAX_RATIO_TUI)
        } else {
            None
        }
    }

    fn merge(from_env: Self, mut from_argv: Self) -> Self {
        if from_argv.flag_theme == "table" && from_env.flag_theme != "table" {
            from_argv.flag_theme = from_env.flag_theme;
        }

        if matches!(from_argv.flag_frame_intensity, FrameIntensity::High)
            && !matches!(from_env.flag_frame_intensity, FrameIntensity::High)
        {
            from_argv.flag_frame_intensity = from_env.flag_frame_intensity;
        }

        if !from_argv.flag_hide_index && from_env.flag_hide_index {
            from_argv.flag_hide_index = true;
        }

        if !from_argv.flag_hide_info && from_env.flag_hide_info {
            from_argv.flag_hide_info = true;
        }

        // NOTE: -T/--tee is incompatible with the pager and the tui and should
        // take precedence over a default
        if !from_argv.flag_pager && !from_argv.flag_tui && !from_argv.flag_tee {
            if from_env.flag_pager {
                from_argv.flag_pager = true;
            }
            if from_env.flag_tui {
                from_argv.flag_tui = true;
            }
        }

        if !from_argv.flag_rainbow && from_env.flag_rainbow {
            from_argv.flag_rainbow = true;
        }

        if !from_argv.flag_sanitize_emojis && from_env.flag_sanitize_emojis {
            from_argv.flag_sanitize_emojis = true;
        }

        if from_argv.flag_limit.is_none() && from_env.flag_limit.is_some() {
            from_argv.flag_limit = from_env.flag_limit;
        }

        if from_argv.flag_significance.is_none() && from_env.flag_significance.is_some() {
            from_argv.flag_significance = from_env.flag_significance;
        }

        if from_argv.flag_thousands_sep.is_none() && from_env.flag_thousands_sep.is_some() {
            from_argv.flag_thousands_sep = from_env.flag_thousands_sep;
        }

        if from_argv.flag_color.is_auto() && !from_env.flag_color.is_auto() {
            from_argv.flag_color = from_env.flag_color;
        }

        if from_argv.flag_repeat_headers.is_auto() && !from_env.flag_repeat_headers.is_auto() {
            from_argv.flag_repeat_headers = from_env.flag_repeat_headers;
        }

        if from_argv.flag_reveal_whitespace.is_auto() && !from_env.flag_reveal_whitespace.is_auto()
        {
            from_argv.flag_reveal_whitespace = from_env.flag_reveal_whitespace;
        }

        from_argv
    }
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let cli_args: Args = utils::get_args(USAGE, argv)?;

    let mut args = if cli_args.flag_ignore_env {
        cli_args
    } else {
        let mut env_var_argv = vec!["xan", "view"];
        let env_var_split =
            shlex::split(&env::var("XAN_VIEW_ARGS").unwrap_or("".to_string())).unwrap_or_default();

        for env_arg in env_var_split.iter() {
            env_var_argv.push(env_arg);
        }

        let env_args: Args = utils::get_args(USAGE, &env_var_argv)?;

        Args::merge(env_args, cli_args)
    };

    args.resolve();
    args.flag_color.apply();

    if args.flag_tee && args.flag_pager {
        Err("-T/--tee does not work with -p/--pager!")?;
    }

    if args.flag_tee && args.flag_tui {
        Err("-T/--tee does not work with --tui!")?;
    }

    if args.flag_pager && args.flag_tui {
        Err("-p/--pager does not work with --tui!")?;
    }

    let emoji_sanitizer_opt = args.flag_sanitize_emojis.then(utils::EmojiSanitizer::new);

    let mut output: Box<dyn Write> = if args.flag_tee {
        Box::new(io::stderr())
    } else {
        Box::new(io::stdout())
    };

    let cols = utils::acquire_term_cols_ratio(&args.flag_cols)?;
    let rows = termsize::get().map(|size| size.rows as usize);

    // Theme
    let theme = args.flag_theme.parse::<ViewTheme>()?;

    let padding = theme.padding;
    let horizontal_box = theme.horizontal_box();

    let rconfig = Config::new(&args.arg_input)
        .delimiter(args.flag_delimiter)
        .no_headers(args.flag_no_headers);

    if rconfig.no_headers {
        args.flag_hide_headers = true;
    }

    let io_rdr = rconfig.io_reader()?;

    let mut sponge = LeakySponge::new(io_rdr, !args.flag_tee);
    let mut rdr = rconfig.simd_csv_reader_from_reader(&mut sponge);

    let byte_headers = rdr.byte_headers()?.clone();
    let mut sel = rdr.select(&args.flag_select)?;

    // NOTE: the groupby selection logic is a bit complex because it must work
    // in conjunction with --select correctly.
    let mut groupby_sel_opt = args
        .flag_groupby
        .as_ref()
        .map(|cols| rdr.select(cols))
        .transpose()?;

    if let Some(groupby_sel) = &groupby_sel_opt {
        for i in groupby_sel.iter().rev() {
            if !sel.contains(&i) {
                sel.insert(0, i);
            }
        }
    }

    groupby_sel_opt = args
        .flag_groupby
        .as_ref()
        .map(|cols| {
            cols.select(
                &sel.select(&byte_headers).collect::<ByteRecord>(),
                !rconfig.no_headers,
            )
        })
        .transpose()?;

    if let (Some(groupby_sel), false) = (&mut groupby_sel_opt, args.flag_hide_index) {
        for i in groupby_sel.iter_mut() {
            *i += 1;
        }
    }

    let headers = rdr.byte_headers()?.clone().into_string_record()?;
    let mut headers = sel.select(&headers).collect::<StringRecord>();

    let mut right_sel_opt = args
        .flag_right
        .as_ref()
        .map(|s| s.select(headers.as_byte_record(), !rconfig.no_headers))
        .transpose()?;

    if !args.flag_hide_index {
        headers = prepend(&headers, theme.index_column_header);

        if let Some(right_sel) = &mut right_sel_opt {
            *right_sel = Selection::new(right_sel.iter().map(|i| i + 1).collect(), headers.len());
        }
    }

    if rconfig.no_headers {
        headers = headers
            .into_iter()
            .enumerate()
            .map(|(i, h)| {
                if args.flag_hide_index {
                    i.to_string()
                } else if i == 0 {
                    h.to_string()
                } else {
                    (i - 1).to_string()
                }
            })
            .collect();
    }

    headers = headers
        .into_iter()
        .map(utils::sanitize_text_for_single_line_printing)
        .collect();

    let mut number_formatter = (args.flag_significance.is_some()
        || args.flag_thousands_sep.is_some())
    .then(|| Formatter::new().scales(Scales::none()));

    if let Some(mut formatter) = number_formatter {
        if let Some(s) = args.flag_significance {
            formatter = formatter.precision(Precision::Significance(s.get()));
        }

        if let Some(k) = args.flag_thousands_sep {
            formatter = formatter
                .separator(Some(k.as_byte() as char))
                .map_err(|_| {
                    format!(
                        "invalid character given as -k/--thousands-sep \"{}\"",
                        k.as_byte() as char
                    )
                })?;
        }

        number_formatter = Some(formatter);
    }

    let mut all_records_buffered = false;

    let records: Vec<(StringRecord, Vec<DataType>)> = {
        let limit = args.flag_limit.unwrap();
        let mut record = StringRecord::new();
        let mut i: usize = 0;

        let mut records = Vec::with_capacity(limit);

        while rdr.read_record(&mut record)? {
            let mut processed_record = StringRecord::new();
            let mut data_types = Vec::with_capacity(record.len());

            if !args.flag_hide_index {
                processed_record.push_field(&i.to_string());
                data_types.push(DataType::Nullish);
            }

            for cell in sel.select(&record) {
                if cell.is_empty() {
                    processed_record.push_field("<empty>");
                    data_types.push(DataType::Nullish);

                    continue;
                }

                let data_type = utils::infer_data_type(cell);
                data_types.push(data_type);

                match data_type {
                    DataType::Float(f) => {
                        if let Some(fmt) = number_formatter.as_mut() {
                            processed_record
                                .push_field(utils::format_number_with_formatter(fmt, f));
                        } else {
                            processed_record.push_field(cell);
                        }
                    }
                    DataType::Integer(i) => {
                        if let Some(k) = args.flag_thousands_sep {
                            processed_record.push_field(&utils::format_int(i, k.as_byte() as char));
                        } else {
                            processed_record.push_field(cell);
                        }
                    }
                    _ => {
                        let cell = utils::sanitize_text_for_single_line_printing(cell);

                        if let Some(sanitizer) = &emoji_sanitizer_opt {
                            processed_record.push_field(&sanitizer.sanitize(&cell));
                        } else {
                            processed_record.push_field(&cell);
                        }
                    }
                };
            }

            records.push((processed_record, data_types));

            i += 1;

            if limit > 0 && records.len() == limit {
                break;
            }
        }

        if !rdr.read_record(&mut record)? {
            all_records_buffered = true;
        }

        records
    };

    if records.is_empty() && byte_headers.is_empty() {
        Err("either input is completely empty or piped process errored upstream!")?;
    }

    let need_to_repeat_headers = match args.flag_repeat_headers {
        ComplexToggle::Auto => {
            let mut auto = match rows {
                None => true,
                Some(r) => records.len() + HEADERS_ROWS > r,
            };

            if args.flag_pager || args.flag_tee {
                auto = false;
            }

            auto
        }
        ComplexToggle::Always => true,
        ComplexToggle::Never => false,
    };

    let reveal_whitespace = match args.flag_reveal_whitespace {
        ComplexToggle::Auto => colored::control::SHOULD_COLORIZE.should_colorize(),
        ComplexToggle::Always => true,
        ComplexToggle::Never => false,
    };

    let max_column_widths: Vec<usize> = headers
        .iter()
        .enumerate()
        .map(|(i, h)| {
            usize::max(
                if args.flag_hide_headers { 0 } else { h.width() },
                records.iter().map(|(c, _)| c[i].width()).max().unwrap_or(0),
            )
        })
        .collect();

    // Alignment inference
    // TODO: type tagging for values should happen on initial read
    let right_sel_mask_opt = right_sel_opt.map(|sel| sel.mask());

    let alignments = (0..headers.len())
        .map(|i| {
            if !args.flag_hide_index && i == 0 {
                return false;
            }

            if let Some(right_sel_mask) = &right_sel_mask_opt {
                if right_sel_mask[i] {
                    return true;
                }
            }

            records
                .iter()
                .all(|(_, t)| matches!(t[i], DataType::Nullish | DataType::Integer(_)))
        })
        .collect::<Vec<_>>();

    // Width inference
    let displayed_columns = infer_best_column_display(
        cols,
        &max_column_widths,
        args.infer_expand_max_ratio(),
        if args.flag_hide_index { 0 } else { 1 },
        padding,
    );

    let all_columns_shown = displayed_columns.len() == headers.len();

    // NOTE: we setup the pager or the tui when everything has been read and process
    // and no error occurred along the way, so that we don't get to read a paged error
    if args.flag_pager {
        #[cfg(not(windows))]
        {
            pager::Pager::with_pager("less -SR").setup();
        }

        #[cfg(windows)]
        {
            Err("The -p/--pager flag does not work on windows, sorry :'(".to_string())?;
        }
    }

    let name = match (&args.flag_name, &args.arg_input) {
        (Some(name), _) => name,
        (None, Some(filename)) => filename,
        (None, None) => "<stdin>",
    };

    if args.flag_tui {
        let mut terminal = ratatui::init();

        let result = ViewApp::new(
            name.to_string(),
            headers,
            records,
            displayed_columns.left,
            all_records_buffered,
            args.flag_hide_headers,
            args.flag_hide_index,
            theme.tui_frame(args.flag_frame_intensity),
        )
        .run(&mut terminal);

        ratatui::restore();

        return result;
    }

    let write_info = |out: &mut Box<dyn Write>| -> Result<(), io::Error> {
        if args.flag_hide_info {
            return Ok(());
        }

        let len_offset = if args.flag_hide_index { 0 } else { 1 };

        let pretty_records_len = utils::format_number(records.len());
        let pretty_headers_len = utils::format_number(headers.len() - len_offset);
        let pretty_displayed_headers_len =
            utils::format_number(displayed_columns.len().saturating_sub(len_offset));

        writeln!(
            out,
            "Displaying {} col{} from {} of {}",
            if all_columns_shown {
                format!("{}", pretty_headers_len.cyan())
            } else {
                format!(
                    "{}/{}",
                    pretty_displayed_headers_len.cyan(),
                    pretty_headers_len.cyan(),
                )
            },
            if headers.len() > 2 { "s" } else { "" },
            if all_records_buffered {
                format!("{} rows", pretty_records_len.cyan())
            } else {
                format!("{} first rows", pretty_records_len.cyan())
            },
            name.dimmed()
        )?;

        Ok(())
    };

    enum HRPosition {
        Top,
        Middle,
        Bottom,
    }

    let write_horizontal_ruler =
        |out: &mut Box<dyn Write>, pos: HRPosition| -> Result<(), io::Error> {
            let mut s = String::new();

            if theme.external_borders {
                s.push(match pos {
                    HRPosition::Bottom => theme.corner_up_left(),
                    HRPosition::Top => theme.corner_bottom_left(),
                    HRPosition::Middle => theme.cross_right(),
                });
            }

            displayed_columns.iter().enumerate().for_each(|(i, col)| {
                s.push_str(&horizontal_box.repeat(
                    col.allowed_width + 2 * padding.len()
                        - (if i == 0 && !theme.external_borders {
                            1
                        } else {
                            0
                        }),
                ));

                if !all_columns_shown && Some(i) == displayed_columns.split_point() {
                    s.push(match pos {
                        HRPosition::Bottom => theme.cross_bottom(),
                        HRPosition::Top => theme.cross_up(),
                        HRPosition::Middle => theme.cross_full(),
                    });

                    s.push_str(&horizontal_box.repeat(1 + 2 * padding.len()));
                }

                if i == displayed_columns.len() - 1 {
                    return;
                }

                s.push(match pos {
                    HRPosition::Bottom => theme.cross_bottom(),
                    HRPosition::Top => theme.cross_up(),
                    HRPosition::Middle => theme.cross_full(),
                });
            });

            if theme.external_borders {
                s.push(match pos {
                    HRPosition::Bottom => theme.corner_up_right(),
                    HRPosition::Top => theme.corner_bottom_right(),
                    HRPosition::Middle => theme.cross_left(),
                });
            }

            writeln!(out, "{}", s.frame_intensity(args.flag_frame_intensity))?;

            Ok(())
        };

    let write_row = |out: &mut Box<dyn Write>,
                     row: Vec<colored::ColoredString>,
                     mut dimmed: bool|
     -> Result<(), io::Error> {
        if !theme.striped {
            dimmed = false;
        }

        if theme.external_borders {
            write!(
                out,
                "{}",
                format!("{}{}", theme.vertical(), padding)
                    .frame_intensity(args.flag_frame_intensity)
            )?;
        }

        for (i, cell) in row.iter().enumerate() {
            if i != 0 {
                write!(
                    out,
                    "{}",
                    format!("{}{}{}", padding, theme.vertical(), padding)
                        .frame_intensity(args.flag_frame_intensity)
                )?;
            }

            if dimmed {
                write!(out, "{}", cell.clone().reversed())?;
            } else {
                write!(out, "{cell}")?;
            }

            if !all_columns_shown && Some(i) == displayed_columns.split_point() {
                write!(
                    out,
                    "{}",
                    format!("{}{}{}…", padding, theme.vertical(), padding)
                        .frame_intensity(args.flag_frame_intensity),
                )?;
            }
        }

        if theme.external_borders {
            write!(
                out,
                "{}",
                format!("{}{}", padding, theme.vertical())
                    .frame_intensity(args.flag_frame_intensity)
            )?;
        }

        writeln!(out)?;

        Ok(())
    };

    let write_headers = |out: &mut Box<dyn Write>, above: bool| -> Result<(), io::Error> {
        if above || theme.hr_under_headers {
            write_horizontal_ruler(
                out,
                if above {
                    HRPosition::Bottom
                } else {
                    HRPosition::Middle
                },
            )?;
        }

        let headers_row: Vec<colored::ColoredString> = displayed_columns
            .iter()
            .map(|col| (col, &headers[col.index]))
            .enumerate()
            .map(|(i, (col, h))| {
                let cell = utils::unicode_aware_highlighted_pad_with_ellipsis(
                    false,
                    h,
                    col.allowed_width,
                    " ",
                    reveal_whitespace,
                );

                if !args.flag_hide_index && i == 0 {
                    cell.dimmed()
                } else {
                    cell.bold()
                }
            })
            .collect();

        write_row(out, headers_row, false)?;

        if !above || theme.hr_under_headers {
            write_horizontal_ruler(
                out,
                if above {
                    HRPosition::Middle
                } else {
                    HRPosition::Top
                },
            )?;
        }

        Ok(())
    };

    writeln!(&mut output)?;
    write_info(&mut output)?;

    // NOTE: we stop if there is nothing to show
    let nothing_to_show =
        records.is_empty() && (headers.is_empty() || (!args.flag_hide_index && headers.len() == 1));

    if nothing_to_show {
        return Ok(());
    }

    if args.flag_hide_headers {
        write_horizontal_ruler(&mut output, HRPosition::Bottom)?;
    } else {
        write_headers(&mut output, true)?;
    }

    let mut last_group: Option<StringRecord> = None;
    let mut record_i: usize = 0;

    for (record, types) in records.iter() {
        let (need_to_draw_hr, need_to_erase_sel) = if let Some(groupby_sel) = &groupby_sel_opt {
            let current_key = groupby_sel.select(record).collect::<StringRecord>();

            match &last_group {
                None => {
                    last_group = Some(current_key);
                    (false, false)
                }
                Some(last_key) if last_key != &current_key => {
                    last_group = Some(current_key);
                    (true, false)
                }
                _ => (false, true),
            }
        } else {
            (false, false)
        };

        if need_to_draw_hr {
            write_horizontal_ruler(&mut output, HRPosition::Middle)?;
        }

        let last_record_opt = if args.flag_diff && record_i > 0 && !need_to_draw_hr {
            Some(&records[record_i - 1].0)
        } else {
            None
        };

        let row: Vec<colored::ColoredString> = displayed_columns
            .iter()
            .map(|col| (col, &record[col.index]))
            .enumerate()
            .map(|(i, (col, cell))| {
                if let Some(groupby_sel) = &groupby_sel_opt {
                    if need_to_erase_sel && groupby_sel.contains(&i) {
                        return " ".repeat(col.allowed_width).normal();
                    }
                }

                let colorizer = if args.flag_rainbow {
                    utils::colorizer_by_rainbow(i, cell)
                } else {
                    types[col.index].as_colorizer()
                };

                let mut colorized = if !args.flag_hide_index && i == 0 {
                    utils::unicode_aware_rpad_with_ellipsis(cell, col.allowed_width, " ").dimmed()
                } else {
                    colorizer.colorize(&utils::unicode_aware_highlighted_pad_with_ellipsis(
                        alignments[col.index],
                        cell,
                        col.allowed_width,
                        " ",
                        reveal_whitespace,
                    ))
                };

                if (args.flag_hide_index || i > 0)
                    && let Some(last_record) = &last_record_opt
                    && cell != &last_record[col.index]
                {
                    colorized = colorized.reversed();
                }

                colorized
            })
            .collect();

        write_row(&mut output, row, record_i % 2 == 0)?;
        record_i += 1;
    }

    if !all_records_buffered {
        let row: Vec<colored::ColoredString> = displayed_columns
            .iter()
            .map(|col| {
                utils::unicode_aware_pad_with_ellipsis(
                    alignments[col.index],
                    "…",
                    col.allowed_width,
                    " ",
                )
                .dimmed()
            })
            .collect();

        write_row(&mut output, row, record_i % 2 == 0)?;
    }

    if need_to_repeat_headers {
        if args.flag_hide_headers {
            write_horizontal_ruler(&mut output, HRPosition::Top)?;
        } else {
            write_headers(&mut output, false)?;
        }
        write_info(&mut output)?;
        writeln!(&mut output)?;
    } else {
        write_horizontal_ruler(&mut output, HRPosition::Top)?;
        writeln!(&mut output)?;
    }

    if args.flag_tee {
        let mut leaked = sponge.leak();

        io::copy(&mut leaked, &mut io::stdout())?;
    }

    Ok(())
}

fn adjust_column_widths(widths: &[usize], max_width: usize) -> Vec<usize> {
    widths.iter().map(|m| usize::min(*m, max_width)).collect()
}

#[derive(Debug)]
pub struct DisplayedColumn {
    index: usize,
    allowed_width: usize,
    max_width: usize,
}

impl DisplayedColumn {
    // used in tui/app.rs
    pub fn allowed_width(&self) -> usize {
        self.allowed_width
    }
}

#[derive(Debug)]
struct DisplayedColumns {
    max_allowed_cols: usize,
    left: Vec<DisplayedColumn>,
    // NOTE: columns are inserted into right in reversed order
    right: Vec<DisplayedColumn>,
}

impl DisplayedColumns {
    fn new(max_allowed_cols: usize) -> Self {
        DisplayedColumns {
            max_allowed_cols,
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    fn split_point(&self) -> Option<usize> {
        self.left.last().map(|col| col.index)
    }

    fn len(&self) -> usize {
        self.left.len() + self.right.len()
    }

    fn fitting_count(&self) -> usize {
        self.iter()
            .filter(|col| col.allowed_width == col.max_width)
            .count()
    }

    fn push(&mut self, left: bool, index: usize, allowed_width: usize, max_width: usize) {
        let col = DisplayedColumn {
            index,
            allowed_width,
            max_width,
        };

        if left {
            self.left.push(col);
        } else {
            self.right.push(col);
        }
    }

    fn iter(&self) -> DisplayedColumnsIter<'_> {
        DisplayedColumnsIter {
            iter_left: self.left.iter(),
            iter_right: self.right.iter(),
        }
    }
}

struct DisplayedColumnsIter<'a> {
    iter_left: std::slice::Iter<'a, DisplayedColumn>,
    iter_right: std::slice::Iter<'a, DisplayedColumn>,
}

impl<'a> Iterator for DisplayedColumnsIter<'a> {
    type Item = &'a DisplayedColumn;

    fn next(&mut self) -> Option<Self::Item> {
        self.iter_left
            .next()
            .or_else(|| self.iter_right.next_back())
    }
}

// NOTE: greedy way to find best ratio for columns
// We basically test a range of dividers based on the number of columns in the
// CSV file and we try to find the organization optimizing the number of columns
// fitting perfectly, then the number of columns displayed.
fn infer_best_column_display(
    cols: usize,
    max_column_widths: &[usize],
    expand_max_ratio: Option<f64>,
    left_advantage: usize,
    padding: &str,
) -> DisplayedColumns {
    if let Some(ratio) = expand_max_ratio {
        let left = max_column_widths
            .iter()
            .copied()
            .enumerate()
            .map(|(i, w)| DisplayedColumn {
                index: i,
                allowed_width: w.min(((cols as f64) * ratio) as usize),
                max_width: w,
            })
            .collect::<Vec<_>>();

        return DisplayedColumns {
            max_allowed_cols: cols,
            left,
            right: Vec::new(),
        };
    }

    let per_cell_padding_cols = padding.len() * 2 + 1;
    let ellipsis_padding_cols = padding.len() * 4 + 4;

    let mut attempts: Vec<DisplayedColumns> = Vec::new();

    // NOTE: we could also proceed by col increments rather than dividers I suppose
    let extra_dividers = [1.05, 1.1, 2.5];

    let mut dividers = extra_dividers
        .iter()
        .copied()
        .chain((1..=max_column_widths.len()).map(|d| d as f64))
        .collect::<Vec<_>>();

    dividers.sort_by(|a, b| a.total_cmp(b));

    // TODO: this code can be greatly optimized and early break
    // NOTE: here we iteratively test for a range of max width being a division
    // of the term width. But we could also test for an increasing number of
    // columns, all while respecting the width proportion of each column compared
    // to the other selected ones.
    for divider in dividers {
        let max_allowed_width = (cols as f64 / divider) as usize;

        // If we don't have reasonable space we break
        if max_allowed_width <= 3 {
            break;
        }

        let mut attempt = DisplayedColumns::new(max_allowed_width);

        let widths = adjust_column_widths(max_column_widths, max_allowed_width);

        let mut col_budget = cols.saturating_sub(ellipsis_padding_cols);
        let mut widths_iter = widths.iter().enumerate();
        let mut toggle = true;
        let mut left_leaning = left_advantage;

        loop {
            let value = if toggle {
                widths_iter
                    .next()
                    .map(|step| (step, true))
                    .or_else(|| widths_iter.next_back().map(|step| (step, false)))
            } else {
                widths_iter
                    .next_back()
                    .map(|step| (step, false))
                    .or_else(|| widths_iter.next().map(|step| (step, true)))
            };

            if let Some(((i, column_width), left)) = value {
                // NOTE: we favor left-leaning columns because of
                // the index column or just for aesthetical reasons
                if left_leaning > 0 {
                    left_leaning -= 1;
                } else {
                    toggle = !toggle;
                }

                if col_budget == 0 {
                    break;
                }

                if *column_width + per_cell_padding_cols > col_budget {
                    if col_budget > 7 {
                        attempt.push(left, i, col_budget, max_column_widths[i]);
                    }
                    break;
                }

                col_budget -= column_width + per_cell_padding_cols;
                attempt.push(left, i, *column_width, max_column_widths[i]);
            } else {
                break;
            }
        }

        attempts.push(attempt);
    }

    // NOTE: we sort by number of columns fitting perfectly, then number of
    // columns we can display, then the maximum cols one cell can have
    attempts
        .into_iter()
        .max_by_key(|a| (a.fitting_count(), a.len(), a.max_allowed_cols))
        .unwrap_or_else(|| DisplayedColumns::new(cols))
}
