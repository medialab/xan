<!-- Generated -->
# xan view

```txt
Preview CSV data in the terminal in a human-friendly way with aligned columns,
shiny colors & all.

The command will by default try to display as many columns as possible but
will truncate cells/columns to avoid overflowing available terminal screen.

If you want to display all the columns using a pager, prefer using
the -p/--pager flag that internally rely on the ubiquitous "less"
command.

If you still want to use a pager manually, don't forget to use
the -e/--expand and --color=always flags before piping like so:

    $ xan view -e --color=always file.csv | less -SR

Finally, it is possible to customize the default behavior of this command through
the "XAN_VIEW_ARGS" environment variable. This variable takes a series of
supported flags: -t/--theme, -p/--pager, -l/--limit, -R/--rainbow, -E/--sanitize-emojis,
and -S/--significance, -I/--hide-index, --color, --repeat-headers, --reveal-whitespace
& -M/--hide-info. Other flags are ignored.

To use the `borderless` theme, hide the index column and restrict the number of
floating points decimals to be shown by default, here is how it would be done
through the "XAN_VIEW_ARGS" variable:

    $ XAN_VIEW_ARGS="-t borderless -S 5 -I"

Use the --ignore-defaults flag to ignore this variable entirely, which is
recommended in scripts where the output should not depend on user preferences.

Usage:
    xan view [options] [<input>]
    xan v [options] [<input>]
    xan view --help

view options:
    -s, --select <arg>          Select the columns to visualize. See 'xan select -h'
                                for the full syntax.
    -t, --theme <name>          Theme for the table display, one of: "table", "borderless",
                                "compact", "rounded", or "slim".
                                [default: table]
    --name <name>               Name for the viewed table. Will default to the path of the file
                                if any or "<stdin>" when viewing standard input.
    --tui                       Display result in a terminal user interface.
    -p, --pager                 Automatically use the "less" command to page the results.
                                Ignored when stdout is not a terminal, e.g. when piping
                                or redirecting to a file. This flag does not work on windows!
    --no-pager                  Never page the results, even if -p/--pager is given or
                                set through the "XAN_VIEW_ARGS" environment variable.
    -A, --all                   Remove the row limit and display everything.
    -l, --limit <number>        Maximum of rows to read into memory. Use -A, --all or
                                set to 0 to disable the limit. Defaults to 100 rows, or 5 rows
                                when -T/--tee is set.
    -R, --rainbow               Alternating colors for columns, rather than color by value type.
    --cols <num>                Width of the graph in terminal columns, i.e. characters.
                                Defaults to using all your terminal's width or 80 if
                                terminal's size cannot be found (i.e. when piping to file).
                                Can also be given as a ratio or percentage of the terminal's width
                                e.g. "45%" or "0.5".
    --color <when>              When to color the output using ANSI escape codes.
                                Use `auto` for automatic detection, `never` to
                                disable colors completely and `always` to force
                                colors, even when the output could not handle them.
                                [default: auto]
    --frame-intensity <mode>    Color intensity of the table's frames. Can be used to subdue frame
                                color and be easier on the eye if required. Must be one of
                                "low", "medium" or "high".
                                [default: high]
    -e, --expand                Expand the table so that in can be easily piped to
                                a pager such as "less", with larger width constraints.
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
                                "XAN_VIEW_ARGS" environment variable.
    --ignore-env                Ignore flags overrides given to the "XAN_VIEW_ARGS" environment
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
```
