<!-- Generated -->
# xan count

```txt
Print the number of records in given CSV data.

Note that the count will not include the header row (unless --no-headers is
given).

This command uses by default a very performant CSV parser that does not even need
to find cell delimitations. This means it will not validate given CSV stream by
checking that every row has the same number of column. You can always use
the -c/--check-alignment flag to force the command to use a less performant parser
but that will perform the check.

You can also use the -p/--parallel or -t/--threads flag to count the number
of records of the file in parallel to go faster. But this cannot work on streams
or gzipped files, unless a `.gzi` index (as created by `bgzip -i`) can be found
beside it.

Finally, this command is able to access the number of rows of a `.parquet` file
out of the box.

Usage:
    xan count [options] [<input>]
    xan c [options] [<input>]

count options:
    -H, --human-readable     Format the count so it is easier to read.
    -a, --approx             Attempt to approximate a CSV file row count by sampling its
                             first rows. Target must be seekable, which means this cannot
                             work on a stream fed through stdin nor with gzipped data.
    --row-groups             When used on a parquet file, return the number of row groups of
                             the file.
    -c, --check-alignment    Use a slower parser validating that given CSV stream yields rows
                             having the same number of columns.
    -p, --parallel           Whether to use parallelization to speed up counting.
                             Will automatically select a suitable number of threads to use
                             based on your number of cores. Use -t, --threads if you want to
                             indicate the number of threads yourself.
    -t, --threads <threads>  Parellize computations using this many threads. Use -p, --parallel
                             if you want the number of threads to be automatically chosen instead.

Common options:
    -h, --help             Display this message
    -o, --output <file>    Write output to <file> instead of stdout.
    -n, --no-headers       When set, the first row will not be interpreted
                           as headers and will be included in the count.
    -d, --delimiter <arg>  The field delimiter for reading CSV data.
                           Must be a single character.
```
