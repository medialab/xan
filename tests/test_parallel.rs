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
fn parallel_freq_approx() {
    let wrk = Workdir::new("parallel_freq_approx");
    let mut rows = vec![svec!["color"]];
    rows.extend((0..50).map(|_| svec!["blue"]));
    rows.push(svec!["red"]);
    wrk.create("data1.csv", rows.clone());
    wrk.create("data2.csv", rows);

    for algo in ["heavy-keeper", "space-saving"] {
        let mut cmd = wrk.command("parallel");
        cmd.arg("freq")
            .args(["--approx", "--approx-algo", algo])
            .args(["-l", "1"])
            .args(["data1.csv", "data2.csv"]);

        let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
        let expected = vec![
            svec!["field", "value", "count"],
            svec!["color", "blue", "100"],
            svec!["color", "<rest>", "2"],
        ];
        assert_eq!(got, expected);
    }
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
fn parallel_agg_approx_cardinality() {
    let wrk = Workdir::new("parallel_agg_approx_cardinality");
    let rows = vec![svec!["name"], svec!["john"], svec!["mary"], svec!["lucy"]];
    wrk.create("data1.csv", rows.clone());
    wrk.create("data2.csv", rows.clone());
    wrk.create("data3.csv", rows);

    let mut cmd = wrk.command("parallel");
    cmd.arg("agg")
        .arg("approx_cardinality(name) as count")
        .args(["data1.csv", "data2.csv", "data3.csv"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);

    let expected = vec![svec!["count"], svec!["3"]];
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
