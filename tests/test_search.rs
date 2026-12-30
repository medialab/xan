use crate::workdir::Workdir;

fn data(headers: bool) -> Vec<Vec<String>> {
    let mut rows = vec![
        svec!["foobar", "barfoo"],
        svec!["a", "b"],
        svec!["barfoo", "foobar"],
    ];
    if headers {
        rows.insert(0, svec!["h1", "h2"]);
    }
    rows
}

#[test]
fn search() {
    let wrk = Workdir::new("search");
    wrk.create("data.csv", data(true));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("^foo").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_total() {
    let wrk = Workdir::new("search_total");
    wrk.create("data.csv", data(true));

    for (args, expected) in [
        (vec!["foo"], 2),
        (vec!["xxx"], 0),
        (vec!["-n", "h1"], 1),
        (vec!["-v", "foo"], 1),
        (vec!["-t", "2", "-l", "1", "foo"], 1),
        (vec!["-Z", "h1"], 0),
        (vec!["-Z", "-s", "h1", "foobar"], 1),
    ] {
        let mut cmd = wrk.command("search");
        cmd.arg("--total").args(args).arg("data.csv");
        assert_eq!(wrk.stdout::<usize>(&mut cmd), expected);
    }
}

#[test]
fn search_total_rejects_output_actions_and_context() {
    let wrk = Workdir::new("search_total_rejects_output_actions_and_context");
    wrk.create("data.csv", data(true));
    for args in [
        ["-c", "count"],
        ["-f", "flag"],
        ["-R", "bar"],
        ["-A", "1"],
        ["-B", "1"],
    ] {
        let mut cmd = wrk.command("search");
        cmd.arg("--total").args(args).args(["foo", "data.csv"]);
        wrk.assert_err(&mut cmd);
    }
}

#[test]
fn search_empty_regex() {
    let wrk = Workdir::new("search_empty_regex");
    wrk.create("data.csv", data(true));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("xxx").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["h1", "h2"]];
    assert_eq!(got, expected);
}

#[test]
fn search_empty_regex_no_headers() {
    let wrk = Workdir::new("search_empty_regex_no_headers");
    wrk.create("data.csv", data(true));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("xxx").arg("data.csv");
    cmd.arg("--no-headers");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected: Vec<Vec<String>> = vec![];
    assert_eq!(got, expected);
}

#[test]
fn search_ignore_case() {
    let wrk = Workdir::new("search_ignore_case");
    wrk.create("data.csv", data(true));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("^FoO").arg("data.csv");
    cmd.arg("--ignore-case");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["h1", "h2"],
        svec!["foobar", "barfoo"],
        svec!["barfoo", "foobar"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_no_headers() {
    let wrk = Workdir::new("search_no_headers");
    wrk.create("data.csv", data(false));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("^foo").arg("data.csv");
    cmd.arg("--no-headers");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["foobar", "barfoo"], svec!["barfoo", "foobar"]];
    assert_eq!(got, expected);
}

#[test]
fn search_select() {
    let wrk = Workdir::new("search_select");
    wrk.create("data.csv", data(true));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("^foo").arg("data.csv");
    cmd.arg("--select").arg("h2");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["h1", "h2"], svec!["barfoo", "foobar"]];
    assert_eq!(got, expected);
}

#[test]
fn search_select_no_headers() {
    let wrk = Workdir::new("search_select_no_headers");
    wrk.create("data.csv", data(false));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("^foo").arg("data.csv");
    cmd.arg("--select").arg("1");
    cmd.arg("--no-headers");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["barfoo", "foobar"]];
    assert_eq!(got, expected);
}

#[test]
fn search_invert_match() {
    let wrk = Workdir::new("search_invert_match");
    wrk.create("data.csv", data(false));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("^foo").arg("data.csv");
    cmd.arg("--invert-match");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["foobar", "barfoo"], svec!["a", "b"]];
    assert_eq!(got, expected);
}

#[test]
fn search_invert_match_no_headers() {
    let wrk = Workdir::new("search_invert_match");
    wrk.create("data.csv", data(false));
    let mut cmd = wrk.command("search");
    cmd.arg("-r").arg("^foo").arg("data.csv");
    cmd.arg("--invert-match");
    cmd.arg("--no-headers");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["a", "b"]];
    assert_eq!(got, expected);
}

#[test]
fn search_count() {
    let wrk = Workdir::new("search_count");
    wrk.create("data.csv", data(false));

    let mut cmd = wrk.command("search");
    cmd.arg("-r")
        .arg("foo")
        .arg("data.csv")
        .args(["--count", "matches"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["foobar", "barfoo", "matches"],
        svec!["barfoo", "foobar", "2"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.arg("-r")
        .arg("foo")
        .arg("-k")
        .arg("data.csv")
        .args(["--count", "matches"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["foobar", "barfoo", "matches"],
        svec!["a", "b", "0"],
        svec!["barfoo", "foobar", "2"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_flag() {
    let wrk = Workdir::new("search_flag");
    wrk.create("data.csv", data(false));

    let mut cmd = wrk.command("search");
    cmd.arg("-r")
        .arg("foo")
        .arg("data.csv")
        .args(["--flag", "is_match"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["foobar", "barfoo", "is_match"],
        svec!["a", "b", "false"],
        svec!["barfoo", "foobar", "true"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.arg("-r")
        .arg("foo")
        .arg("-p")
        .arg("data.csv")
        .args(["--flag", "is_match"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["foobar", "barfoo", "is_match"],
        svec!["a", "b", "false"],
        svec!["barfoo", "foobar", "true"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_substring() {
    let wrk = Workdir::new("search_substring");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "number"],
            svec!["John", "13"],
            svec!["JohnJohn", "24"],
            svec!["Abigail", "72"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("John").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "number"],
        svec!["John", "13"],
        svec!["JohnJohn", "24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_substring_case_insensitive() {
    let wrk = Workdir::new("search_substring_case_insensitive");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "number"],
            svec!["JOHN", "13"],
            svec!["John", "24"],
            svec!["Abigail", "72"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("jO").arg("data.csv").arg("-i");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "number"],
        svec!["JOHN", "13"],
        svec!["John", "24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_flag_exact() {
    let wrk = Workdir::new("search_exact");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "number"],
            svec!["John", "13"],
            svec!["JohnJohn", "24"],
            svec!["Abigail", "72"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("John").arg("data.csv").arg("--exact");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name", "number"], svec!["John", "13"]];
    assert_eq!(got, expected);
}

#[test]
fn search_flag_exact_case_insensitive() {
    let wrk = Workdir::new("search_exact_case_insensitive");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "number"],
            svec!["JOHN", "13"],
            svec!["John", "24"],
            svec!["Abigail", "72"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("joHn").arg("data.csv").arg("--exact").arg("-i");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "number"],
        svec!["JOHN", "13"],
        svec!["John", "24"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_substring() {
    let wrk = Workdir::new("search_patterns_substring");

    wrk.create("index.csv", vec![svec!["name"], svec!["suz"], svec!["jo"]]);

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["john"],
            svec!["abigail"],
            svec!["suzy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "index.csv"])
        .args(["--pattern-column", "name"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["john"], svec!["suzy"]];
    assert_eq!(got, expected);
}

#[test]
fn search_add_pattern_substring() {
    let wrk = Workdir::new("search_add_pattern_substring");

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["john"],
            svec!["abigail"],
            svec!["suzy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("jo").args(["-P", "abi"]).arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["john"], svec!["abigail"]];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_substring_case_insensitive() {
    let wrk = Workdir::new("search_patterns_substring_case_insensitive");

    wrk.create("index.csv", vec![svec!["name"], svec!["SUZ"], svec!["JO"]]);

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["JOHN"],
            svec!["ABigail"],
            svec!["SuZy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "index.csv"])
        .arg("-i")
        .args(["--pattern-column", "name"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["JOHN"], svec!["SuZy"]];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_exact() {
    let wrk = Workdir::new("search_patterns_exact");

    // NOTE: testing with two columns to make sure --pattern-colum is working
    wrk.create(
        "index.csv",
        vec![
            svec!["name", "color"],
            svec!["suzy", "red"],
            svec!["john", "yellow"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["john"],
            svec!["abigail"],
            svec!["suzy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "index.csv"])
        .args(["--pattern-column", "name"])
        .arg("data.csv")
        .arg("--exact");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["john"], svec!["suzy"]];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_exact_case_insensitive() {
    let wrk = Workdir::new("search_patterns_exact_case_insensitive");

    wrk.create(
        "index.csv",
        vec![svec!["name"], svec!["sUzy"], svec!["jOhn"]],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["John"],
            svec!["Abigail"],
            svec!["suZy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "index.csv"])
        .args(["--pattern-column", "name"])
        .arg("data.csv")
        .arg("--exact")
        .arg("-i");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["John"], svec!["suZy"]];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_regex() {
    let wrk = Workdir::new("search_patterns_regex");

    wrk.create(
        "index.csv",
        vec![svec!["name"], svec!["^su"], svec!["hn$"], svec![r"^a\."]],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["John"],
            svec!["Abigail"],
            svec!["Suzy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("-r")
        .args(["--patterns", "index.csv"])
        .args(["--pattern-column", "name"])
        .arg("data.csv")
        .arg("-i");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["John"], svec!["Suzy"]];
    assert_eq!(got, expected);
}

#[test]
fn search_non_empty() {
    let wrk = Workdir::new("search_non_empty");

    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec![""], svec!["Suzy"]],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("data.csv").arg("--non-empty");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["John"], svec!["Suzy"]];
    assert_eq!(got, expected);
}

#[test]
fn search_non_empty_invert_match() {
    let wrk = Workdir::new("search_non_empty_invert_match");

    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec![""], svec!["Suzy"]],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("data.csv").arg("--non-empty").arg("-v");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec![""]];
    assert_eq!(got, expected);
}

#[test]
fn search_empty() {
    let wrk = Workdir::new("search_empty");

    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["John"], svec![""], svec!["Suzy"]],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("data.csv").arg("--empty");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec![""]];
    assert_eq!(got, expected);
}

#[test]
fn search_every_column() {
    let wrk = Workdir::new("search_every_column");

    wrk.create(
        "data.csv",
        vec![
            svec!["name", "color"],
            svec!["John", "red"],
            svec!["", "yellow"],
            svec!["Suzy", ""],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("data.csv").arg("--non-empty").arg("--every-column");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name", "color"], svec!["John", "red"]];
    assert_eq!(got, expected);
}

#[test]
fn search_count_patterns_regex() {
    let wrk = Workdir::new("search_count_patterns_regex");

    wrk.create(
        "patterns.csv",
        vec![svec!["pattern"], svec!["john"], svec!["lucy"]],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["text"],
            svec!["Lucy went to school with John."],
            svec!["The dog was running on the grass."],
            svec!["john is dead. poor john"],
            svec!["Lucy in the sky with diamonds"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("-r")
        .arg("-i")
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "pattern"])
        .args(["--count", "matches"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "matches"],
        svec!["Lucy went to school with John.", "2"],
        svec!["john is dead. poor john", "2"],
        svec!["Lucy in the sky with diamonds", "1"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.arg("-r")
        .arg("-i")
        .arg("-k")
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "pattern"])
        .args(["--count", "matches"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "matches"],
        svec!["Lucy went to school with John.", "2"],
        svec!["The dog was running on the grass.", "0"],
        svec!["john is dead. poor john", "2"],
        svec!["Lucy in the sky with diamonds", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_count_overlapping_patterns_substring() {
    let wrk = Workdir::new("search_count_overlapping_patterns_substring");

    wrk.create(
        "patterns.csv",
        vec![svec!["pattern"], svec!["ab"], svec!["a"], svec!["b"]],
    );

    wrk.create("data.csv", vec![svec!["text"], svec!["baba"]]);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "pattern"])
        .args(["--count", "matches"])
        .arg("--overlapping")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["text", "matches"], svec!["baba", "5"]];
    assert_eq!(got, expected);
}

#[test]
fn search_count_overlapping_regex() {
    let wrk = Workdir::new("search_count_overlapping_regex");

    wrk.create("data.csv", vec![svec!["text"], svec!["baba"]]);

    let mut cmd = wrk.command("search");
    cmd.arg("--regex")
        .arg("(ba|a|b)")
        .args(["--count", "matches"])
        .arg("--overlapping")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["text", "matches"], svec!["baba", "4"]];
    assert_eq!(got, expected);
}

#[test]
fn search_count_overlapping_patterns_regex() {
    let wrk = Workdir::new("search_count_overlapping_patterns_regex");

    wrk.create(
        "patterns.csv",
        vec![svec!["pattern"], svec!["(ab|b|a)"], svec!["a"], svec!["b"]],
    );

    wrk.create("data.csv", vec![svec!["text"], svec!["baba"]]);

    let mut cmd = wrk.command("search");
    cmd.arg("--regex")
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "pattern"])
        .args(["--count", "matches"])
        .arg("--overlapping")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["text", "matches"], svec!["baba", "8"]];
    assert_eq!(got, expected);
}

#[test]
fn search_url_prefix() {
    let wrk = Workdir::new("search_url_prefix");

    wrk.create(
        "data.csv",
        vec![
            svec!["url"],
            svec!["http://lemonde.fr/pixels/one.html"],
            svec!["http://lefigaro.fr"],
            svec!["http://lemonde.fr/business/one.html"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("-u").arg("lemonde.fr/pixels").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["url"], svec!["http://lemonde.fr/pixels/one.html"]];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_url_prefix() {
    let wrk = Workdir::new("search_patterns_url_prefix");

    wrk.create(
        "patterns.csv",
        vec![
            svec!["url"],
            svec!["http://www.lemonde.fr"],
            svec!["lefigaro.fr/business"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["url"],
            svec!["http://lemonde.fr"],
            svec!["http://lemonde.fr/path/to.html"],
            svec!["http://lefigaro.fr"],
            svec!["http://lefigaro.fr/business/article.html"],
            svec!["http://liberation.fr"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("-u")
        .arg("lemonde.fr/pixels")
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "url"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["url"],
        svec!["http://lemonde.fr"],
        svec!["http://lemonde.fr/path/to.html"],
        svec!["http://lefigaro.fr/business/article.html"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_replace() {
    let wrk = Workdir::new("search_replace");

    wrk.create(
        "data1.csv",
        vec![svec!["number"], svec!["3,4"], svec!["2"], svec!["10,7"]],
    );

    wrk.create(
        "data2.csv",
        vec![
            svec!["id", "number"],
            svec!["1", "3,4"],
            svec!["2", "2"],
            svec!["3", "10,7"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg(",")
        .arg("-k")
        .args(["--replace", "."])
        .arg("data1.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["number"], svec!["3.4"], svec!["2"], svec!["10.7"]];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.arg(",")
        .args(["--replace", "."])
        .args(["-s", "number"])
        .arg("data2.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["id", "number"], svec!["1", "3.4"], svec!["3", "10.7"]];
    assert_eq!(got, expected);
}

#[test]
fn search_replace_case_insensitive() {
    let wrk = Workdir::new("search_replace_case_insensitive");

    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["JOHN"], svec!["LANDIS"]],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("o")
        .arg("-i")
        .arg("-k")
        .args(["--replace", "b"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name"], ["JbHN"], ["LANDIS"]];
    assert_eq!(got, expected);
}

#[test]
fn search_replace_patterns_case_insensitive() {
    let wrk = Workdir::new("search_replace_patterns_case_insensitive");

    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["JOHN"], svec!["LANDIS"]],
    );

    wrk.create(
        "patterns.csv",
        vec![
            svec!["pattern", "replacement"],
            svec!["o", "b"],
            svec!["a", "c"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("o")
        .arg("-i")
        .arg("-k")
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "0"])
        .args(["--replacement-column", "1"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name"], ["JbHN"], ["LcNDIS"]];
    assert_eq!(got, expected);
}

#[test]
fn search_replace_regex() {
    let wrk = Workdir::new("search_replace_regex");

    wrk.create(
        "data.csv",
        vec![svec!["name"], svec!["john berry"], svec!["mike apple"]],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("\\w+ (\\w+)")
        .arg("-k")
        .arg("--regex")
        .args(["--replace", "name: $1"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["name: berry"], svec!["name: apple"]];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_replace() {
    let wrk = Workdir::new("search_patterns_replace");

    wrk.create(
        "patterns.csv",
        vec![
            svec!["color", "replacement"],
            svec!["red", "rouge"],
            svec!["green", "vert"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["color"],
            svec!["this is red"],
            svec!["this is blue"],
            svec!["this is green"],
            svec!["this is yellow"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--replace", "."])
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "color"])
        .arg("-k")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["color"],
        svec!["this is ."],
        svec!["this is blue"],
        svec!["this is ."],
        svec!["this is yellow"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "color"])
        .args(["--replacement-column", "replacement"])
        .arg("-k")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["color"],
        svec!["this is rouge"],
        svec!["this is blue"],
        svec!["this is vert"],
        svec!["this is yellow"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_exact_replace() {
    let wrk = Workdir::new("search_patterns_exact_replace");

    wrk.create(
        "patterns.csv",
        vec![
            svec!["color", "replacement"],
            svec!["red", "rouge"],
            svec!["green", "vert"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["color"],
            svec!["this is red"],
            svec!["red"],
            svec!["this is green"],
            svec!["green"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--replace", "."])
        .arg("-e")
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "color"])
        .arg("-k")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["color"],
        svec!["this is red"],
        svec!["."],
        svec!["this is green"],
        svec!["."],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .arg("-e")
        .args(["--pattern-column", "color"])
        .args(["--replacement-column", "replacement"])
        .arg("-k")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["color"],
        svec!["this is red"],
        svec!["rouge"],
        svec!["this is green"],
        svec!["vert"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_regex_replace() {
    let wrk = Workdir::new("search_patterns_regex_replace");

    wrk.create(
        "patterns.csv",
        vec![
            svec!["color", "replacement"],
            svec!["this is (orange|red)", "color=$1"],
            svec!["this is (green)", "vert=$1"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["color"],
            svec!["this is red; this is orange"],
            svec!["this is blue ok"],
            svec!["this is green ok"],
            svec!["this is yellow"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--replace", "."])
        .args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "color"])
        .arg("-k")
        .arg("-r")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["color"],
        svec![".; ."],
        svec!["this is blue ok"],
        svec![". ok"],
        svec!["this is yellow"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "color"])
        .args(["--replacement-column", "replacement"])
        .arg("-k")
        .arg("-r")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["color"],
        svec!["color=red; color=orange"],
        svec!["this is blue ok"],
        svec!["vert=green ok"],
        svec!["this is yellow"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_url_replace() {
    let wrk = Workdir::new("search_patterns_url_replace");

    wrk.create(
        "urls.csv",
        vec![
            svec!["url", "color"],
            svec!["lemonde.fr", "yellow"],
            svec!["lefigaro.fr", "blue"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["url"],
            svec!["lemonde.fr/test"],
            svec!["liberation.fr/test"],
            svec!["lefigaro.fr/test"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--replace", "."])
        .arg("-u")
        .args(["--patterns", "urls.csv"])
        .args(["--pattern-column", "url"])
        .arg("-k")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["url"],
        svec!["."],
        svec!["liberation.fr/test"],
        svec!["."],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "urls.csv"])
        .arg("-u")
        .args(["--pattern-column", "url"])
        .args(["--replacement-column", "color"])
        .arg("-k")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["url"],
        svec!["yellow"],
        svec!["liberation.fr/test"],
        svec!["blue"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_breakdown() {
    let wrk = Workdir::new("search_patterns_breakdown");

    wrk.create(
        "patterns.csv",
        vec![
            svec!["article", "name"],
            svec!["le", "LE"],
            svec!["la", "LA"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["text"],
            svec!["le chien mange le fromage"],
            svec!["no match"],
            svec!["le chien mange la souris"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "article"])
        .arg("-b")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "le", "la"],
        svec!["le chien mange le fromage", "2", "0"],
        svec!["le chien mange la souris", "1", "1"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "article"])
        .arg("-b")
        .args(["--name-column", "name"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "LE", "LA"],
        svec!["le chien mange le fromage", "2", "0"],
        svec!["le chien mange la souris", "1", "1"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "article"])
        .arg("-b")
        .arg("-k")
        .args(["--name-column", "name"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "LE", "LA"],
        svec!["le chien mange le fromage", "2", "0"],
        svec!["no match", "0", "0"],
        svec!["le chien mange la souris", "1", "1"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_breakdown_harmonization() {
    let wrk = Workdir::new("search_patterns_breakdown_harmonization");

    wrk.create(
        "patterns.csv",
        vec![
            svec!["pattern", "name"],
            svec!["bfmtv", "bfmtv"],
            svec!["BFM", "bfmtv"],
            svec!["lemonde", "lemonde"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["text"],
            svec!["BFM is no lemonde"],
            svec!["BFM bfmtv"],
            svec!["lemonde is alright"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "pattern"])
        .args(["--name-column", "name"])
        .arg("-b")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "bfmtv", "lemonde"],
        svec!["BFM is no lemonde", "1", "1"],
        svec!["BFM bfmtv", "2", "0"],
        svec!["lemonde is alright", "0", "1"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "pattern"])
        .args(["--name-column", "name"])
        .arg("-b")
        .arg("-p")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    assert_eq!(got, expected);
}

#[test]
fn search_patterns_unique_matches() {
    let wrk = Workdir::new("search_patterns_unique_matches");

    wrk.create(
        "patterns.csv",
        vec![
            svec!["article", "name"],
            svec!["la", "LA"],
            svec!["le", "LE"],
        ],
    );

    wrk.create(
        "data.csv",
        vec![
            svec!["text"],
            svec!["le chien mange le fromage"],
            svec!["le chien mange la souris"],
            svec!["coucou"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "article"])
        .args(["-U", "matches"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "matches"],
        svec!["le chien mange le fromage", "[\"le\"]"],
        svec!["le chien mange la souris", "[\"la\",\"le\"]"],
    ];
    assert_eq!(got, expected);

    // --name-column
    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "article"])
        .args(["--name-column", "name"])
        .args(["-U", "matches"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "matches"],
        svec!["le chien mange le fromage", "[\"LE\"]"],
        svec!["le chien mange la souris", "[\"LA\",\"LE\"]"],
    ];
    assert_eq!(got, expected);

    // --sep
    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "article"])
        .args(["-U", "matches"])
        .args(["--sep", "§"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "matches"],
        svec!["le chien mange le fromage", "le"],
        svec!["le chien mange la souris", "la§le"],
    ];
    assert_eq!(got, expected);

    // --left
    let mut cmd = wrk.command("search");
    cmd.args(["--patterns", "patterns.csv"])
        .args(["--pattern-column", "article"])
        .args(["-U", "matches"])
        .arg("-k")
        .args(["--sep", "|"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["text", "matches"],
        svec!["le chien mange le fromage", "le"],
        svec!["le chien mange la souris", "la|le"],
        svec!["coucou", ""],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser() {
    let wrk = Workdir::new("search_fast_parser");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "surname"],
            svec!["john", "landy"],
            svec!["evan", "choucroute"],
            svec!["béatrice", "babka"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("-Z").arg("evan").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name", "surname"], svec!["evan", "choucroute"]];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_select() {
    let wrk = Workdir::new("search_fast_parser_select");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "surname"],
            svec!["john", "evan"],
            svec!["evan", "choucroute"],
            svec!["béatrice", "babka"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("-Z")
        .args(["-s", "surname"])
        .arg("evan")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name", "surname"], svec!["john", "evan"]];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_invert_match() {
    let wrk = Workdir::new("search_fast_parser_invert_match");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "surname"],
            svec!["john", "landy"],
            svec!["evan", "choucroute"],
            svec!["béatrice", "babka"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("-Z").arg("evan").arg("-v").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "surname"],
        svec!["john", "landy"],
        svec!["béatrice", "babka"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_no_headers() {
    let wrk = Workdir::new("search_fast_parser_no_headers");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "surname"],
            svec!["john", "landy"],
            svec!["evan", "choucroute"],
            svec!["béatrice", "babka"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("-Z").arg("evan").arg("-n").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["evan", "choucroute"]];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_regex() {
    let wrk = Workdir::new("search_fast_parser_regex");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "surname"],
            svec!["john", "landy"],
            svec!["evan", "choucroute"],
            svec!["béatrice", "babka"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("-Z").arg("evan|babka").arg("-r").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "surname"],
        svec!["evan", "choucroute"],
        svec!["béatrice", "babka"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_case_insensitive() {
    let wrk = Workdir::new("search_fast_parser_case_insensitive");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "surname"],
            svec!["john", "landy"],
            svec!["evan", "choucroute"],
            svec!["béatrice", "babka"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("-Z").arg("EVAN").arg("-i").arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name", "surname"], svec!["evan", "choucroute"]];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_regex_case_insensitive() {
    let wrk = Workdir::new("search_fast_parser_regex_case_insensitive");
    wrk.create(
        "data.csv",
        vec![
            svec!["name", "surname"],
            svec!["john", "landy"],
            svec!["evan", "choucroute"],
            svec!["béatrice", "babka"],
        ],
    );
    let mut cmd = wrk.command("search");
    cmd.arg("-Z")
        .arg("EVAN|BABKA")
        .arg("-r")
        .arg("-i")
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name", "surname"],
        svec!["evan", "choucroute"],
        svec!["béatrice", "babka"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_patterns_substring() {
    let wrk = Workdir::new("search_fast_parser_patterns_substring");

    wrk.create("index.csv", vec![svec!["name"], svec!["suz"], svec!["jo"]]);

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["john"],
            svec!["abigail"],
            svec!["suzy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("-Z")
        .args(["--patterns", "index.csv"])
        .args(["--pattern-column", "name"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![svec!["name"], svec!["john"], svec!["suzy"]];
    assert_eq!(got, expected);
}

#[test]
fn search_fast_parser_add_pattern_substring() {
    let wrk = Workdir::new("search_fast_parser_add_pattern_substring");

    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["john"],
            svec!["abigail"],
            svec!["suzy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("-Z")
        .arg("jo")
        .args(["-P", "abi"])
        .args(["-P", "su"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        svec!["name"],
        svec!["john"],
        svec!["abigail"],
        svec!["suzy"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn search_context() {
    let wrk = Workdir::new("search_context");
    wrk.create(
        "data.csv",
        vec![
            svec!["name"],
            svec!["clarice"],
            svec!["john"],
            svec!["john"],
            svec!["john"],
            svec!["john"],
            svec!["lucy"],
            svec!["amy"],
        ],
    );

    let mut cmd = wrk.command("search");
    cmd.arg("john").args(["-B", "3"]).arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        ["name"],
        ["clarice"],
        ["john"],
        ["john"],
        ["john"],
        ["john"],
    ];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.arg("lucy").args(["-B", "1"]).arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name"], ["john"], ["lucy"]];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.arg("lucy").args(["-A", "2"]).arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name"], ["lucy"], ["amy"]];
    assert_eq!(got, expected);

    let mut cmd = wrk.command("search");
    cmd.arg("lucy")
        .args(["-A", "1"])
        .args(["-B", "1"])
        .arg("data.csv");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name"], ["john"], ["lucy"], ["amy"]];
    assert_eq!(got, expected);
}
