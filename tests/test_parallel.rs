use crate::workdir::Workdir;

#[test]
fn parallel_count() {
    let wrk = Workdir::new("parallel_count");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"]],
    );
    wrk.create("data2.csv", vec![svec!["color"], svec!["red"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("count").arg("data1.csv").arg("data2.csv");

    let got: String = wrk.stdout(&mut cmd);

    assert_eq!(got.trim(), "3");
}

#[test]
fn parallel_count_single_file() {
    let wrk = Workdir::new("parallel_count_single_file");

    let mut cmd = wrk.command("parallel");
    cmd.arg("count").arg(wrk.resource("series.csv"));

    let got: String = wrk.stdout(&mut cmd);

    assert_eq!(got.trim(), "432");
}

#[test]
fn parallel_count_single_file_preprocess() {
    let wrk = Workdir::new("parallel_count_single_file_preprocess");

    let mut cmd = wrk.command("parallel");
    cmd.arg("count")
        .args(["-P", "search -es Category Disc"])
        .arg(wrk.resource("series.csv"));

    let got: String = wrk.stdout(&mut cmd);

    assert_eq!(got.trim(), "85");
}

#[test]
fn parallel_count_source_column() {
    let wrk = Workdir::new("parallel_count_source_column");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"], svec!["red"]],
    );
    wrk.create("data2.csv", vec![svec!["color"], svec!["red"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("count")
        .args(["--source-column", "source"])
        .arg("data1.csv")
        .arg("data2.csv");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got[1..].sort_by_key(|r| r[0].to_owned());

    let expected = vec![
        svec!["source", "count"],
        svec!["data1.csv", "3"],
        svec!["data2.csv", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn parallel_freq() {
    let wrk = Workdir::new("parallel_freq");
    wrk.create(
        "data1.csv",
        vec![
            svec!["color"],
            svec!["blue"],
            svec!["blue"],
            svec!["yellow"],
        ],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["red"], svec!["blue"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("freq")
        .args(["-s", "color"])
        .arg("data1.csv")
        .arg("data2.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count"],
        svec!["color", "blue", "3"],
        svec!["color", "red", "2"],
        svec!["color", "yellow", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn parallel_freq_single_file() {
    let wrk = Workdir::new("parallel_freq_single_file");

    let mut cmd = wrk.command("parallel");
    cmd.arg("freq")
        .args(["-s", "Category"])
        .arg(wrk.resource("series.csv"));

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count"],
        svec!["Category", "Vinyl", "94"],
        svec!["Category", "Disc", "85"],
        svec!["Category", "Other", "75"],
        svec!["Category", "Download", "66"],
        svec!["Category", "Tape", "64"],
        svec!["Category", "Streaming", "48"],
    ];

    assert_eq!(got, expected);
}

#[test]
fn parallel_freq_sep() {
    let wrk = Workdir::new("parallel_freq_sep");
    wrk.create(
        "data1.csv",
        vec![
            svec!["color"],
            svec!["blue"],
            svec!["blue|red"],
            svec!["yellow|red"],
        ],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["red"], svec!["blue"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("freq")
        .args(["-s", "color"])
        .args(["--sep", "|"])
        .arg("data1.csv")
        .arg("data2.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count"],
        svec!["color", "red", "4"],
        svec!["color", "blue", "3"],
        svec!["color", "yellow", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn parallel_freq_empty_cells() {
    let wrk = Workdir::new("parallel_freq_empty_cells");
    wrk.create(
        "data1.csv",
        vec![svec!["color", "n"], svec!["", "1"], svec!["blue", "1"]],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color", "n"], svec!["", "1"], svec!["|", "1"]],
    );

    let run = |args: &[&str]| -> Vec<Vec<String>> {
        let mut cmd = wrk.command("parallel");
        cmd.arg("freq")
            .args(["-s", "color"])
            .args(args)
            .args(["data1.csv", "data2.csv"]);
        wrk.read_stdout(&mut cmd)
    };

    assert_eq!(
        run(&[]),
        vec![
            svec!["field", "value", "count"],
            svec!["color", "<empty>", "2"],
            svec!["color", "blue", "1"],
            svec!["color", "|", "1"],
        ]
    );
    assert_eq!(
        run(&["--no-extra"]),
        vec![
            svec!["field", "value", "count"],
            svec!["color", "blue", "1"],
            svec!["color", "|", "1"],
        ]
    );
    assert_eq!(
        run(&["--sep", "|"]),
        vec![
            svec!["field", "value", "count"],
            svec!["color", "<empty>", "4"],
            svec!["color", "blue", "1"],
        ]
    );
}

#[test]
fn parallel_freq_no_headers() {
    let wrk = Workdir::new("parallel_freq_no_headers");
    wrk.create("data1.csv", vec![svec!["1", "blue"], svec!["2", "blue"]]);
    wrk.create("data2.csv", vec![svec!["3", "red"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("freq")
        .arg("--no-headers")
        .args(["-s", "1"])
        .args(["data1.csv", "data2.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["field", "value", "count"],
        svec!["1", "blue", "2"],
        svec!["1", "red", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn parallel_stats_no_headers() {
    let wrk = Workdir::new("parallel_stats_no_headers");
    wrk.create("data1.csv", vec![svec!["a", "4"], svec!["b", "5"]]);
    wrk.create("data2.csv", vec![svec!["c", "6"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("stats")
        .arg("--no-headers")
        .args(["data1.csv", "data2.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let got: Vec<_> = got.iter().map(|row| &row[..2]).collect();

    assert_eq!(got, [["field", "count"], ["0", "3"], ["1", "3"]]);
}

#[test]
fn parallel_stats_sep() {
    let wrk = Workdir::new("parallel_stats_sep");
    wrk.create("data.csv", vec![svec!["n"], svec!["1|2"], svec!["3"]]);

    let run = |args: &[&str]| -> Vec<Vec<String>> {
        let mut cmd = wrk.command("stats");
        cmd.args(["--sep", "|"]).args(args).arg("data.csv");
        wrk.read_stdout(&mut cmd)
    };

    let got = run(&["-t", "2"]);

    assert_eq!(got[1][..2], ["n", "3"]);
    assert_eq!(got, run(&[]));
}

#[test]
fn parallel_groupby_no_headers() {
    let wrk = Workdir::new("parallel_groupby_no_headers");
    wrk.create("data1.csv", vec![svec!["a", "1"], svec!["b", "2"]]);
    wrk.create("data2.csv", vec![svec!["a", "3"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("groupby")
        .arg("--no-headers")
        .arg("0")
        .arg("sum(col(1)) as sum")
        .args(["data1.csv", "data2.csv"]);

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got.sort();

    assert_eq!(got, [["a", "4"], ["b", "2"]]);
}

#[test]
fn parallel_no_headers_name_selection() {
    let wrk = Workdir::new("parallel_no_headers_name_selection");
    wrk.create("data.csv", vec![svec!["a", "1"], svec!["b", "2"]]);

    for args in [
        &["freq", "-s", "a"][..],
        &["stats", "-s", "a"],
        &["agg", "count(a)"],
        &["groupby", "a", "count()"],
        &["top", "a"],
    ] {
        let mut cmd = wrk.command(args[0]);
        cmd.args(&args[1..])
            .arg("--no-headers")
            .args(["-t", "2"])
            .arg("data.csv");

        wrk.assert_err(&mut cmd);
    }
}

#[test]
fn parallel_count_output() {
    let wrk = Workdir::new("parallel_count_output");
    let mut rows = vec![svec!["n"]];
    rows.extend((0..1500).map(|i| vec![i.to_string()]));
    wrk.create("data.csv", rows);

    let mut cmd = wrk.command("count");
    cmd.args(["-H", "-t", "2"])
        .args(["-o", "count.txt"])
        .arg("data.csv");

    wrk.assert_success(&mut cmd);

    let got: String = wrk.from_str(&wrk.path("count.txt"));
    assert_eq!(got.trim(), "1,500");
}

#[test]
fn parallel_incompatible_flags() {
    let wrk = Workdir::new("parallel_incompatible_flags");
    wrk.create("data.csv", vec![svec!["a", "b"], svec!["1", "2"]]);

    for args in [
        &["groupby", "a", "count()", "--keep", "b"][..],
        &["stats", "--report"],
    ] {
        let mut cmd = wrk.command(args[0]);
        cmd.args(&args[1..]).args(["-t", "2"]).arg("data.csv");

        wrk.assert_err(&mut cmd);
    }
}

#[test]
fn parallel_cat() {
    let wrk = Workdir::new("parallel_cat");
    wrk.create(
        "data1.csv",
        vec![
            svec!["color"],
            svec!["blue"],
            svec!["blue"],
            svec!["yellow"],
        ],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["red"], svec!["blue"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("cat")
        .args(["-P", "search -e 'yellow'"])
        .arg("data1.csv")
        .arg("data2.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["color"], svec!["yellow"]];
    assert_eq!(got, expected);
}

#[test]
fn parallel_cat_source_column() {
    let wrk = Workdir::new("parallel_cat_source_column");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"]],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["red"], svec!["blue"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("cat")
        .args(["-P", "search -e 'blue'"])
        .args(["--source-column", "file"])
        .arg("data1.csv")
        .arg("data2.csv");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got[1..].sort_by_key(|r| r[1].to_owned());

    let expected = vec![
        svec!["color", "file"],
        svec!["blue", "data1.csv"],
        svec!["blue", "data2.csv"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn parallel_agg() {
    let wrk = Workdir::new("parallel_agg");
    wrk.create("data1.csv", vec![svec!["n"], svec!["4"], svec!["7"]]);
    wrk.create("data2.csv", vec![svec!["n"], svec!["8"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("agg")
        .arg("sum(n) as sum")
        .arg("data1.csv")
        .arg("data2.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let expected = vec![svec!["sum"], svec!["19"]];
    assert_eq!(got, expected);
}

#[test]
fn parallel_groupby() {
    let wrk = Workdir::new("parallel_groupby");
    wrk.create(
        "data1.csv",
        vec![svec!["n", "name"], svec!["4", "john"], svec!["7", "mary"]],
    );
    wrk.create("data2.csv", vec![svec!["n", "name"], svec!["8", "john"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("groupby")
        .arg("name")
        .arg("sum(n) as sum")
        .arg("data1.csv")
        .arg("data2.csv");

    let mut got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    got[1..].sort_by_key(|r| r[0].to_owned());

    let expected = vec![
        svec!["name", "sum"],
        svec!["john", "12"],
        svec!["mary", "7"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn parallel_top() {
    let wrk = Workdir::new("parallel_top");
    wrk.create("data1.csv", vec![svec!["n"], svec!["4"], svec!["7"]]);
    wrk.create("data2.csv", vec![svec!["n"], svec!["8"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("top")
        .arg("n")
        .args(["-l", "1"])
        .arg("data1.csv")
        .arg("data2.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let expected = vec![svec!["n"], svec!["8"]];
    assert_eq!(got, expected);
}

#[test]
fn parallel_top_rank() {
    let wrk = Workdir::new("parallel_top_rank");
    wrk.create("data1.csv", vec![svec!["n"], svec!["4"], svec!["7"]]);
    wrk.create("data2.csv", vec![svec!["n"], svec!["8"]]);

    let mut cmd = wrk.command("parallel");
    cmd.arg("top")
        .arg("n")
        .args(["-l", "2"])
        .args(["-r", "rank"])
        .arg("data1.csv")
        .arg("data2.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let expected = vec![svec!["rank", "n"], svec!["1", "8"], svec!["2", "7"]];
    assert_eq!(got, expected);
}

#[test]
fn parallel_top_single_file() {
    let wrk = Workdir::new("parallel_top_single_file");

    let mut cmd = wrk.command("parallel");
    cmd.arg("top")
        .args(["-l", "3"])
        .arg("Units")
        .arg(wrk.resource("series.csv"));

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        [
            "Category",
            "Format",
            "Year",
            "year-date",
            "Units",
            "Revenues in millions",
            "Revenues in millions (Adjusted for inflation)",
        ],
        [
            "Download",
            "Download Single",
            "2012",
            "2012-01-01",
            "1402.739373",
            "1644.570645",
            "1831.258646",
        ],
        [
            "Download",
            "Download Single",
            "2013",
            "2013-01-01",
            "1332.795366",
            "1573.420534",
            "1726.739156",
        ],
        [
            "Download",
            "Download Single",
            "2011",
            "2011-01-01",
            "1332.3",
            "1522.4",
            "1730.301179",
        ],
    ];

    assert_eq!(got, expected);
}

#[test]
fn parallel_map() {
    let wrk = Workdir::new("parallel_map");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"]],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["ochre"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("map")
        .arg("{}_slice.csv")
        .args(["-P", "slice -l 1"])
        .arg("data1.csv")
        .arg("data2.csv");

    wrk.assert_success(&mut cmd);

    assert_eq!(
        wrk.ls(),
        &[
            "data1.csv",
            "data1_slice.csv",
            "data2.csv",
            "data2_slice.csv"
        ]
    );

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data1_slice.csv");

    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data2_slice.csv");

    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got1, &[["color"], ["blue"]]);
    assert_eq!(got2, &[["color"], ["red"]]);
}

#[test]
fn parallel_map_inplace() {
    let wrk = Workdir::new("parallel_map_inplace");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"]],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["ochre"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("map")
        .arg("--inplace")
        .args(["--tmp-dir", wrk.dir_as_str()])
        .args(["-P", "slice -l 1"])
        .arg("data1.csv")
        .arg("data2.csv");

    wrk.assert_success(&mut cmd);

    assert_eq!(wrk.ls(), &["data1.csv", "data2.csv",]);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data1.csv");

    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data2.csv");

    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got1, &[["color"], ["blue"]]);
    assert_eq!(got2, &[["color"], ["red"]]);
}

#[test]
fn parallel_map_replace() {
    let wrk = Workdir::new("parallel_map_replace");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"]],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["ochre"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("map")
        .arg("--replace")
        .args(["--tmp-dir", wrk.dir_as_str()])
        .arg("{}_slice.csv")
        .args(["-P", "slice -l 1"])
        .arg("data1.csv")
        .arg("data2.csv");

    wrk.assert_success(&mut cmd);

    assert_eq!(wrk.ls(), &["data1_slice.csv", "data2_slice.csv",]);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data1_slice.csv");

    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data2_slice.csv");

    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got1, &[["color"], ["blue"]]);
    assert_eq!(got2, &[["color"], ["red"]]);
}

#[test]
fn parallel_map_inplace_file_atomicity() {
    let wrk = Workdir::new("parallel_map_inplace_file_atomicity");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"]],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["ochre"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("map")
        .arg("--inplace")
        .args(["--tmp-dir", wrk.dir_as_str()])
        .args(["--atomicity", "file"])
        .args(["-P", "slice -l 1"])
        .arg("data1.csv")
        .arg("data2.csv");

    wrk.assert_success(&mut cmd);

    assert_eq!(wrk.ls(), &["data1.csv", "data2.csv",]);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data1.csv");

    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data2.csv");

    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got1, &[["color"], ["blue"]]);
    assert_eq!(got2, &[["color"], ["red"]]);
}

#[test]
fn parallel_map_replace_file_atomicity() {
    let wrk = Workdir::new("parallel_map_replace_file_atomicity");
    wrk.create(
        "data1.csv",
        vec![svec!["color"], svec!["blue"], svec!["yellow"]],
    );
    wrk.create(
        "data2.csv",
        vec![svec!["color"], svec!["red"], svec!["ochre"]],
    );

    let mut cmd = wrk.command("parallel");
    cmd.arg("map")
        .arg("--replace")
        .args(["--tmp-dir", wrk.dir_as_str()])
        .args(["--atomicity", "file"])
        .arg("{}_slice.csv")
        .args(["-P", "slice -l 1"])
        .arg("data1.csv")
        .arg("data2.csv");

    wrk.assert_success(&mut cmd);

    assert_eq!(wrk.ls(), &["data1_slice.csv", "data2_slice.csv",]);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data1_slice.csv");

    let got1: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let mut cmd = wrk.command("cat");
    cmd.arg("rows").arg("data2_slice.csv");

    let got2: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    assert_eq!(got1, &[["color"], ["blue"]]);
    assert_eq!(got2, &[["color"], ["red"]]);
}
