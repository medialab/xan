use crate::workdir::Workdir;

#[test]
fn from_ndjson() {
    let wrk = Workdir::new("from_ndjson");
    wrk.write(
        "data.ndjson",
        "{\"name\": \"john\", \"age\": 34}\n{\"age\": 56, \"surname\": \"landis\"}",
    );

    let mut cmd = wrk.command("from");
    cmd.arg("data.ndjson");

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        ["name", "age", "surname"],
        ["john", "34", ""],
        ["", "56", "landis"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn from_ndjson_sample_size() {
    let wrk = Workdir::new("from_ndjson_sample_size");
    wrk.write(
        "data.ndjson",
        "{\"name\": \"john\", \"age\": 34}\n{\"age\": 56, \"surname\": \"landis\"}",
    );

    let mut cmd = wrk.command("from");
    cmd.arg("data.ndjson").args(["--sample-size", "1"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name", "age"], ["john", "34"], ["", "56"]];
    assert_eq!(got, expected);
}

#[test]
fn from_ndjson_numbers_after_sample() {
    let wrk = Workdir::new("from_ndjson_numbers_after_sample");
    wrk.write(
        "data.ndjson",
        "{\"n\": 1.0}\n{\"n\": 1.0}\n{\"n\": 1e21}\n{\"n\": -0.0}\n{\"n\": 18446744073709551615}",
    );

    let mut cmd = wrk.command("from");
    cmd.arg("data.ndjson").args(["--sample-size", "1"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        ["n"],
        ["1.0"],
        ["1.0"],
        ["1e+21"],
        ["-0.0"],
        ["18446744073709551615"],
    ];
    assert_eq!(got, expected);
}

#[test]
fn from_ndjson_model() {
    let wrk = Workdir::new("from_ndjson_model");
    wrk.write(
        "data.ndjson",
        "{\"name\": \"john\", \"age\": 34}\n{\"age\": 56, \"surname\": \"landis\"}",
    );

    let mut cmd = wrk.command("from");
    cmd.arg("data.ndjson")
        .args(["--model", "{\"name\": \"name\"}"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name"], ["john"], [""]];
    assert_eq!(got, expected);
}

#[test]
fn from_json_model() {
    let wrk = Workdir::new("from_json_model");
    wrk.write(
        "data.json",
        "[{\"name\": \"john\", \"age\": 34}, {\"age\": 56, \"surname\": \"landis\"}]",
    );

    let mut cmd = wrk.command("from");
    cmd.arg("data.json")
        .args(["--model", "{\"name\": \"name\"}"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![["name"], ["john"], [""]];
    assert_eq!(got, expected);
}

#[test]
fn from_json_root() {
    let wrk = Workdir::new("from_json_root");
    wrk.write(
        "data.json",
        "{\"data\":[{\"name\": \"john\", \"age\": 34}, {\"age\": 56, \"surname\": \"landis\"}]}",
    );

    let mut cmd = wrk.command("from");
    cmd.arg("data.json").args(["--root", "data"]);

    let got: Vec<Vec<String>> = wrk.read_stdout(&mut cmd);
    let expected = vec![
        ["name", "age", "surname"],
        ["john", "34", ""],
        ["", "56", "landis"],
    ];
    assert_eq!(got, expected);
}
