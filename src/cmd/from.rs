use std::convert::TryFrom;
use std::num::NonZeroUsize;
use std::{
    fs,
    io::{self, BufReader, Cursor, Read},
    path::Path,
};

use calamine::{Data, Reader, open_workbook_auto_from_rs};
use flate2::read::MultiGzDecoder;
use jiff::civil::{DateTime, Time};
use pariter::IteratorExt;
use serde_json::{Map, Value};
use simd_csv::{ByteRecord, Selector};

use crate::CliError;
use crate::CliResult;
use crate::config::{Config, Delimiter};
use crate::json::{GetPathOwned, JSONTabularizer, fill_record_from_tape_value};
use crate::moonblade::Path as JSONPath;
use crate::serialize::AmortizedSerializer;
use crate::utils::{self, ChunksIteratorExt};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(try_from = "String")]
enum SupportedFormat {
    Xls,
    NdJSON,
    Json,
    Toml,
    Text,
    Npy,
    Tar,
    Md,
    Parquet,
    Raw,
}

impl SupportedFormat {
    fn parse(string: &str) -> Option<Self> {
        Some(match string {
            "xls" | "xlsx" | "xlsb" | "ods" => Self::Xls,
            "jsonl" | "ndjson" => Self::NdJSON,
            "json" => Self::Json,
            "toml" => Self::Toml,
            "txt" | "text" | "lines" | "log" => Self::Text,
            "npy" => Self::Npy,
            "tar" | "tar.gz" => Self::Tar,
            "md" | "markdown" => Self::Md,
            "parquet" => Self::Parquet,
            "raw" => Self::Raw,
            _ => return None,
        })
    }

    fn infer_from_extension(path: &str) -> Option<Self> {
        let path = path.strip_suffix(".gz").unwrap_or(path);

        Self::parse(
            Path::new(path)
                .extension()
                .map(|e| e.to_str().unwrap())
                .unwrap_or(""),
        )
    }
}

impl TryFrom<String> for SupportedFormat {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        SupportedFormat::parse(&value).ok_or_else(|| format!("unknown format \"{}\"", &value))
    }
}

static USAGE: &str = r#"
Convert a variety of data formats to CSV.

Usage:
    xan from [options] [<input>]
    xan from --help

Supported formats:
    - `ods`: OpenOffice spreadsheet
    - `xls`, `xlsb`, `xlsx`: Excel spreadsheet
    - `json`: JSON array or object
    - `ndjson`, `jsonl`: newline-delimited JSON data
    - `parquet`: Parquet dataframe
    - `toml`: TOML configuration
    - `txt`: text lines
    - `npy`: numpy array
    - `tar`: tarball archive
    - `md`, `markdown`: Markdown table
    - `raw`: read whole input as a single CSV cell

Some formats can be streamed, some others require the full file to be loaded into
memory. The streamable formats are `ndjson`, `jsonl`, `parquet`, `tar`,`txt` and `npy`.

Some formats will handle decompression on the fly if the filename ends in `.gz`
or `.zst`: `json`, `ndjson`, `jsonl`, `raw`, `tar` and `txt`.

Tarball extraction was designed for utf8-encoded text files. Expect weird or
broken results with other encodings or binary files.

# Examples

*Restricting/reshaping a JSON stream*

Let's say you have the following JSON data to process:

[{"name": "John", "data": {"age": 34, "colors": {"default": "red", "preferred": "purple"}}}]

You could run the following command:

    $ xan from file.json --model '{"name": "username", "data": {"colors": {"preferred": "preferred_color"}}}'

And get the following CSV output:

┌──────────┬─────────────────┐
│ username │ preferred_color │
├──────────┼─────────────────┤
│ John     │ purple          │
└──────────┴─────────────────┘

# Regarding parallelization

Currently the only format that can benefit from parallelization when being converted
to a CSV stream is `ndjson`.

This said, your mileage may vary and parallelization (through the -p and -t flags)
is usually only beneficial when JSON records are very large. Else it is often
detrimental to the overall performance so be sure to run some tests before committing
to using parallelization.

Also try to tweak --chunk-size as the sweet spot is often very dependent on the
actual JSON records being parsed.

from options:
    -f, --format <format>         Format to convert from. Will be inferred from file
                                  extension if not given. Must be specified when reading
                                  from stdin, since we don't have a file extension to
                                  work with.
    -D, --output-delimiter <arg>  Delimiter for the output CSV format. Defaults to a comma.

Excel/OpenOffice-related options:
    --sheet-index <i>    0-based index of the sheet to convert. Defaults to converting
                         the first sheet. Use -s/--sheet alternatively to select a
                         sheet by name.
                         [default: 0]
    --sheet-name <name>  Name of the sheet to convert.
    --list-sheets        Print sheet names instead of converting file.

JSON/NDJSON/TOML options:
    --sample-size <n>      Number of records to sample before emitting headers.
                           Set to -1 to sample ALL records before emitting headers.
                           This may cost a lot of memory but will ensure all possible
                           keys have been observed and no data is lost when converting.
                           [default: 64]
    --sort-keys            Sort JSON keys lexicographically to emit columns accordingly.
                           This can be useful to harmonize different JSON sources with
                           no consistent key ordering.
    --key-column <name>    Name for the key column when parsing a JSON map.
                           [default: key]
    --value-column <name>  Name for the value column when parsing a JSON map.
                           [default: value]
    --single-object        Use if JSON only represents a single object that you want
                           to map to a single CSV row, instead of mapping to key,value columns.
    --root <path>          Convert nested object found at path instead of root object. This path
                           must be given as a getter using the expression language. For instance
                           "data" or "_.nodes[0].metadata".
    --model <json>         Pass a dummy JSON object that will be used as the extraction "model".
                           Leaf nodes of said object must be strings that will be used as column names
                           in the CSV output. This can be useful to reshape the output and/or limit
                           memory usage and downstream bandwidth.

NDJSON options:
    -p, --parallel           Whether to use parallelization to speed up JSON parsing.
                             Will automatically select a suitable number of threads to use
                             based on your number of cores. Use -t, --threads if you want to
                             indicate the number of threads yourself.
    -t, --threads <threads>  Parellize computations using this many threads. Use -p, --parallel
                             if you want the number of threads to be automatically chosen instead.
    --chunk-size <n>         Number of JSON records to parse at once per thread in parallel.
                             [default: 16]

Parquet options:
    -s, --select <columns>  Selection of columns to keep in the CSV output.
    --row-group-index <i>   Only yield rows from desired row group, by index.

Text lines & raw options:
    -c, --column <name>    Name of the column to create. Will default to "line" with -f=txt
                           and "value" with -f=raw.

Markdown options:
    -n, --nth-table <n>    Select nth table in document, starting at 0.
                           Negative index can be used to select from the end.
                           [default: 0]

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
"#;

#[derive(Deserialize)]
struct Args {
    arg_input: Option<String>,
    flag_sheet_index: usize,
    flag_sheet_name: Option<String>,
    flag_list_sheets: bool,
    flag_format: Option<SupportedFormat>,
    flag_output: Option<String>,
    flag_sample_size: isize,
    flag_sort_keys: bool,
    flag_key_column: String,
    flag_value_column: String,
    flag_single_object: bool,
    flag_model: Option<String>,
    flag_root: Option<String>,
    flag_column: Option<String>,
    flag_nth_table: isize,
    flag_parallel: bool,
    flag_threads: Option<NonZeroUsize>,
    flag_chunk_size: NonZeroUsize,
    flag_select: Option<Selector>,
    flag_row_group_index: Option<usize>,
    flag_output_delimiter: Option<Delimiter>,
}

impl Args {
    fn writer(&self) -> io::Result<simd_csv::Writer<Box<dyn io::Write + Send>>> {
        Config::new(&self.flag_output)
            .delimiter(self.flag_output_delimiter)
            .simd_writer()
    }

    fn sample_size(&self) -> Option<NonZeroUsize> {
        if self.flag_sample_size <= 0 {
            None
        } else {
            Some(NonZeroUsize::new(self.flag_sample_size as usize).unwrap())
        }
    }

    fn root(&self) -> CliResult<Option<JSONPath>> {
        if let Some(path) = &self.flag_root {
            Ok(Some(path.parse::<JSONPath>()?))
        } else {
            Ok(None)
        }
    }

    fn model(&self) -> CliResult<Option<Value>> {
        if let Some(model) = &self.flag_model {
            Ok(Some(serde_json::from_str(model)?))
        } else {
            Ok(None)
        }
    }

    fn convert_xls(&self) -> CliResult<()> {
        let reader = Cursor::new(match self.arg_input.as_ref() {
            None => {
                let mut contents = Vec::<u8>::new();
                io::stdin().read_to_end(&mut contents)?;
                contents
            }
            Some(path) => {
                let mut contents = Vec::<u8>::new();
                fs::File::open(path)?.read_to_end(&mut contents)?;
                contents
            }
        });

        let mut workbook = open_workbook_auto_from_rs(reader)?;

        if self.flag_list_sheets {
            let mut wtr = Config::new(&self.flag_output).io_writer()?;

            for sheet_name in workbook.sheet_names() {
                writeln!(&mut wtr, "{sheet_name}")?;
            }

            return Ok(());
        }

        let mut wtr = self.writer()?;
        let mut record = ByteRecord::new();

        let range = match &self.flag_sheet_name {
            Some(name) => Some(workbook.worksheet_range(name)),
            None => workbook.worksheet_range_at(self.flag_sheet_index),
        };

        match range {
            None => {
                let sheets = workbook.sheet_names().len();

                Err(format!(
                    "--sheet-index {} is out-of-bounds (number of sheets: {})!",
                    self.flag_sheet_index, sheets
                ))?;
            }
            Some(Err(_)) => {
                let sheets = workbook.sheet_names().join(", ");

                Err(format!(
                    "could not find the \"{}\" sheet\nshould be one of: {}",
                    self.flag_sheet_name.as_ref().unwrap(),
                    sheets
                ))?;
            }
            Some(Ok(range)) => {
                for row in range.rows() {
                    record.clear();

                    for cell in row {
                        match cell {
                            Data::String(value) => record.push_field(value.as_bytes()),
                            Data::DateTimeIso(value) => record.push_field(value.as_bytes()),
                            Data::DurationIso(value) => record.push_field(value.as_bytes()),
                            Data::Bool(value) => {
                                record.push_field(if *value { b"true" } else { b"false" })
                            }
                            Data::Int(value) => record.push_field(value.to_string().as_bytes()),
                            Data::Float(value) => record.push_field(value.to_string().as_bytes()),
                            Data::DateTime(value) => {
                                let (year, month, day, hour, minute, second, millisecond) =
                                    value.to_ymd_hms_milli();

                                let datetime = DateTime::new(
                                    year as i16,
                                    month as i8,
                                    day as i8,
                                    hour as i8,
                                    minute as i8,
                                    second as i8,
                                    millisecond as i32 * 1_000_000,
                                )
                                .unwrap();

                                if datetime.time() == Time::MIN {
                                    record.push_field(datetime.date().to_string().as_bytes());
                                } else {
                                    record.push_field(datetime.to_string().as_bytes());
                                }
                            }
                            Data::Error(err) => record.push_field(err.to_string().as_bytes()),
                            Data::Empty => record.push_field(b""),
                        }
                    }

                    wtr.write_record(&record)?;
                }
            }
        }

        Ok(wtr.flush()?)
    }

    fn convert_ndjson(&self) -> CliResult<()> {
        use simd_json::{Buffers, Tape};

        let root_opt = self.root()?;

        let wtr = self.writer()?;
        let mut rdr = simd_csv::LineReader::from_reader(Config::new(&self.arg_input).io_reader()?);
        let mut tabularizer = JSONTabularizer::from_writer(wtr, self.sample_size());

        if self.flag_sort_keys {
            tabularizer.reorder_keys();
        }

        if let Some(model) = self.model()? {
            tabularizer
                .set_model(&model)
                .map_err(|msg| format!("{msg} while processing --model!"))?;
        }

        let mut buffers = Buffers::default();

        while tabularizer.is_sampling() {
            if let Some(line) = rdr.read_line()? {
                let line_mut =
                    unsafe { std::slice::from_raw_parts_mut(line.as_ptr() as *mut u8, line.len()) };

                let mut value: Value =
                    simd_json::serde::from_slice_with_buffers(line_mut, &mut buffers)?;

                if let Some(path) = &root_opt {
                    value = value
                        .get_path_owned(path)
                        .ok_or("could not extract at --root!")?;
                }

                tabularizer.process(value)?;
            } else {
                break;
            }
        }

        let threads =
            utils::parallelization(self.flag_parallel, self.flag_threads.map(|t| t.get()));

        if let Some(t) = threads {
            tabularizer.flush()?;

            let json_stack = tabularizer.stack.clone();

            for results in rdr
                .lines()
                .chunks(self.flag_chunk_size)
                .parallel_map_custom(
                    |o| o.threads(t),
                    move |results| -> CliResult<Vec<ByteRecord>> {
                        let mut output = Vec::with_capacity(results.len());
                        let mut local_tape = Tape::null();
                        let mut local_buffers = Buffers::default();
                        let mut serializer = AmortizedSerializer::new();

                        for result in results {
                            let mut line = result?;

                            simd_json::fill_tape(&mut line, &mut local_buffers, &mut local_tape)?;

                            let value = local_tape.as_value();

                            let mut nested = value;

                            if let Some(path) = root_opt.as_ref() {
                                nested = nested
                                    .get_path_owned(path)
                                    .ok_or("could not extract at --root!")?;
                            }

                            let mut record = ByteRecord::new();

                            fill_record_from_tape_value(
                                nested,
                                &mut record,
                                &json_stack,
                                &mut serializer,
                            );

                            output.push(record);
                            local_tape = local_tape.reset();
                        }

                        Ok(output)
                    },
                )
            {
                for record in results? {
                    tabularizer.writer.write_byte_record(&record)?;
                }
            }
        } else {
            let mut tape = Tape::null();

            while let Some(line) = rdr.read_line()? {
                // Sshhh... it's alright, really.
                let line_mut =
                    unsafe { std::slice::from_raw_parts_mut(line.as_ptr() as *mut u8, line.len()) };

                simd_json::fill_tape(line_mut, &mut buffers, &mut tape)?;
                let value = tape.as_value();

                let mut nested = value;

                if let Some(path) = &root_opt {
                    nested = nested
                        .get_path_owned(path)
                        .ok_or("could not extract at --root!")?;
                }

                tabularizer.process_tape_no_sampling(nested)?;
            }
        }

        Ok(tabularizer.flush()?)
    }

    fn convert_json_like(&self, format: SupportedFormat) -> CliResult<()> {
        let mut rdr = BufReader::new(Config::new(&self.arg_input).io_reader()?);

        let mut value: Value = match format {
            SupportedFormat::Json => {
                serde_json::from_reader(rdr).map_err(|err| CliError::Other(err.to_string()))?
            }
            SupportedFormat::Toml => {
                let mut buffer = Vec::new();
                rdr.read_to_end(&mut buffer)?;

                toml::from_slice(&buffer).map_err(|err| CliError::Other(err.to_string()))?
            }
            _ => unreachable!(),
        };

        if let Some(path) = self.root()? {
            value = value
                .get_path_owned(&path)
                .ok_or("could not extract at --root!")?;
        }

        // NOTE: recombobulating objects as collections
        if let Value::Object(object) = value {
            if self.flag_single_object {
                value = Value::Array(vec![Value::Object(object)]);
            } else {
                let mut items = Vec::with_capacity(object.len());

                for (k, v) in object {
                    items.push(Value::Object(Map::from_iter([
                        (self.flag_key_column.clone(), Value::String(k)),
                        (self.flag_value_column.clone(), v),
                    ])));
                }

                value = Value::Array(items);
            }
        }

        if let Value::Array(array) = value {
            let wtr = self.writer()?;
            let mut tabularizer = JSONTabularizer::from_writer(wtr, self.sample_size());

            if self.flag_sort_keys {
                tabularizer.reorder_keys();
            }

            if let Some(model) = self.model()? {
                tabularizer
                    .set_model(&model)
                    .map_err(|msg| format!("{msg} while processing --model!"))?;
            }

            for item in array.into_iter() {
                tabularizer.process(item)?;
            }

            Ok(tabularizer.flush()?)
        } else {
            Err(CliError::Other(
                "target JSON does not contain an array nor an object".to_string(),
            ))
        }
    }

    fn convert_text_lines(&self) -> CliResult<()> {
        let mut rdr = simd_csv::LineReader::from_reader(Config::new(&self.arg_input).io_reader()?);
        let mut wtr = self.writer()?;

        wtr.write_record([self.flag_column.as_deref().unwrap_or("line")])?;

        while let Some(line) = rdr.read_line()? {
            wtr.write_record([line])?;
        }

        Ok(wtr.flush()?)
    }

    fn convert_raw(&self) -> CliResult<()> {
        let mut rdr = Config::new(&self.arg_input).io_reader()?;
        let mut wtr = self.writer()?;

        let mut contents = Vec::new();
        rdr.read_to_end(&mut contents)?;

        wtr.write_record([self.flag_column.as_deref().unwrap_or("value")])?;
        wtr.write_record([contents])?;

        Ok(wtr.flush()?)
    }

    fn convert_npy(&self) -> CliResult<()> {
        use npyz::{DType, NpyFile, TypeChar};

        let rdr: Box<dyn Read> = match self.arg_input.as_ref() {
            None => Box::new(io::stdin()),
            Some(p) => Box::new(fs::File::open(p)?),
        };

        let rdr = NpyFile::new(rdr)?;

        let shape = rdr.shape();

        if shape.len() != 2 {
            Err("npy conversion only works with matrices (ndim = 2)!")?;
        }

        // let rows = shape[0];
        let columns = shape[1];

        let (type_char, size_field) = if let DType::Plain(descr) = rdr.dtype() {
            (descr.type_char(), descr.size_field())
        } else {
            return Err("npy conversion only works with simple dtypes!")?;
        };

        let mut wtr = self.writer()?;

        wtr.write_record_no_quoting((0..columns).map(|i| format!("dim_{i}")))?;

        let mut fields_writer = wtr.fields_writer();

        let mut buffer = zmij::Buffer::new();

        macro_rules! process {
            ($type: ty) => {
                for row in rdr
                    .data::<$type>()
                    .unwrap()
                    .chunks(NonZeroUsize::new(columns as usize).unwrap())
                {
                    for result in row {
                        let x = result?;

                        // NOTE: this is safe because the output delimiter is guaranteed to be a comma
                        fields_writer.write_field_no_quoting(buffer.format(x).as_bytes())?;
                    }

                    fields_writer.finalize_record()?;
                }
            };
        }

        match (type_char, size_field) {
            (TypeChar::Float, 8) => {
                process!(f64)
            }
            (TypeChar::Float, 4) => {
                process!(f32)
            }
            _ => Err("unsupported dtype!")?,
        };

        Ok(wtr.flush()?)
    }

    fn convert_tar(&self) -> CliResult<()> {
        let mut rdr: Box<dyn Read> = match self.arg_input.as_ref() {
            None => Box::new(io::stdin()),
            Some(p) => Box::new(fs::File::open(p)?),
        };

        if matches!(self.arg_input.as_ref(), Some(p) if p.ends_with(".gz")) {
            rdr = Box::new(MultiGzDecoder::new(rdr));
        }

        let mut archive = tar::Archive::new(rdr);

        let mut wtr = self.writer()?;

        let mut bytes: Vec<u8> = Vec::new();

        wtr.write_record(["path".as_bytes(), b"size", b"content"])?;

        for result in archive.entries()? {
            let mut entry = result?;

            if entry.size() == 0 {
                continue;
            }

            bytes.clear();

            if entry.path_bytes().ends_with(b".gz") {
                let mut inner_gz = MultiGzDecoder::new(&mut entry);
                inner_gz.read_to_end(&mut bytes)?;
            } else {
                entry.read_to_end(&mut bytes)?;
            }

            wtr.write_record([
                &entry.path_bytes(),
                entry.size().to_string().as_bytes(),
                &bytes,
            ])?;
        }

        Ok(wtr.flush()?)
    }

    fn convert_markdown(&self) -> CliResult<()> {
        use comrak::nodes::NodeValue;
        use comrak::{Arena, Options, parse_document};

        let mut rdr = Config::new(&self.arg_input).io_reader()?;
        let mut buf = String::new();
        rdr.read_to_string(&mut buf)?;

        let arena = Arena::new();
        let mut options = Options::default();
        options.extension.table = true;
        let root = parse_document(&arena, &buf, &options);
        let tables = root
            .descendants()
            .filter(|n| matches!(n.data.borrow().value, NodeValue::Table(_)))
            .collect::<Vec<_>>();

        if tables.is_empty() {
            Err("target Markdown does not contain a table")?;
        }
        let table = usize::try_from(self.flag_nth_table)
            .ok()
            // select from end if negative.
            .or_else(|| tables.len().checked_add_signed(self.flag_nth_table))
            .and_then(|i| tables.get(i))
            .ok_or_else(|| {
                let bounds = if self.flag_nth_table >= 0 {
                    [0, tables.len()].map(|n| n.to_string())
                } else {
                    // Saturating to avoid underflow.
                    // isize::MIN is smallest supported number anyway due to type of `flag_select`.
                    let low = 0isize.saturating_sub_unsigned(tables.len());
                    [-1, low].map(|n| n.to_string())
                };
                format!(
                    "table index {} is out of bounds in target Markdown (must be between {} and {})",
                    self.flag_nth_table,
                    bounds[0],
                    bounds[1]
                )
            })?;

        let mut wtr = self.writer()?;
        let mut record = ByteRecord::new();
        let lines = buf.lines().collect::<Vec<_>>();
        for row in table.children() {
            // Ignore non-row nodes, though there shouldn't be any.
            if !matches!(row.data.borrow().value, NodeValue::TableRow(_)) {
                continue;
            }
            for cell in row.children() {
                // Ignore non-cell nodes, though there shouldn't be any.
                if !matches!(cell.data.borrow().value, NodeValue::TableCell) {
                    continue;
                }

                // `cell.to_string()` drops formatting so extract raw string from `buf`.
                // Position of whole cell includes padding so get range from start
                // of first child to end of last child.
                if let Some((start, end)) = (|| {
                    let first = cell.first_child()?.data.borrow();
                    let last = cell.last_child()?.data.borrow();
                    Some((first.sourcepos.start, last.sourcepos.end))
                })() {
                    if start.line != end.line {
                        // Markdown does not support multiline table cells
                        // so this shouldn't happen.
                        return Err("Unsupported multiline Markdown table cell".into());
                    }
                    // sourcepos is 1-based, inclusive, and by bytes not characters
                    let line = lines[start.line - 1].as_bytes();
                    record.push_field(&line[start.column - 1..end.column]);
                } else {
                    record.push_field(&[]);
                }
            }
            wtr.write_byte_record(&record)?;
            record.clear();
        }

        Ok(wtr.flush()?)
    }

    fn convert_parquet(&self) -> CliResult<()> {
        use parquet::file::reader::{FileReader, RowGroupReader};

        let reader = Config::new(&self.arg_input).parquet_reader()?;

        if let Some(row_group_index) = self.flag_row_group_index {
            let row_groups = reader.count_row_groups() as usize;

            if row_group_index >= row_groups {
                Err(format!(
                    "--row-group-index {row_group_index} is out of bound (only {row_groups} row groups in target parquet file)!"
                ))?;
            }
        }

        let mut headers = reader.byte_headers();

        let mut sel_opt = self
            .flag_select
            .as_ref()
            .map(|sel| sel.select(&headers, true))
            .transpose()?;

        if let Some(sel) = &mut sel_opt {
            sel.sort_and_dedup();
            headers = sel.select(&headers).collect();
        }

        let projection = sel_opt
            .map(|sel| reader.project(sel.as_slice()))
            .transpose()?;

        let mut wtr = self.writer()?;

        wtr.write_byte_record(&headers)?;

        let reader = reader.into_inner();

        let mut serializer = AmortizedSerializer::new();
        let row_group_opt: Option<Box<dyn RowGroupReader>>;

        let iter = if let Some(row_group_index) = self.flag_row_group_index {
            row_group_opt = Some(reader.get_row_group(row_group_index)?);
            row_group_opt.as_ref().unwrap().get_row_iter(projection)?
        } else {
            reader.get_row_iter(projection)?
        };

        for result in iter {
            let row = result?;

            wtr.write_fields(|w| {
                for (_, field) in row.get_column_iter() {
                    w.write_field(serializer.serialize_parquet_field(field))?;
                }
                Ok(())
            })?;
        }

        Ok(wtr.flush()?)
    }
}

pub fn run(argv: &[&str]) -> CliResult<()> {
    let args: Args = utils::get_args(USAGE, argv)?;

    let target_format = {
        if let Some(format) = args.flag_format {
            format
        } else if let Some(p) = args.arg_input.as_ref() {
            match SupportedFormat::infer_from_extension(p) {
                Some(format) => format,
                None => {
                    return Err(CliError::Other(
                        "could not infer format from extension.".to_string(),
                    ));
                }
            }
        } else {
            return Err(CliError::Other(
                "cannot infer format from stdin. Please provide the -f/--format flag.".to_string(),
            ));
        }
    };

    match target_format {
        SupportedFormat::Xls => args.convert_xls(),
        SupportedFormat::NdJSON => args.convert_ndjson(),
        SupportedFormat::Json => args.convert_json_like(target_format),
        SupportedFormat::Toml => args.convert_json_like(target_format),
        SupportedFormat::Text => args.convert_text_lines(),
        SupportedFormat::Npy => args.convert_npy(),
        SupportedFormat::Tar => args.convert_tar(),
        SupportedFormat::Md => args.convert_markdown(),
        SupportedFormat::Parquet => args.convert_parquet(),
        SupportedFormat::Raw => args.convert_raw(),
    }
}
