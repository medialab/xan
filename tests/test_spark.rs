use crate::workdir::Workdir;

fn create_data(wrk: &Workdir) {
    let mut rows = vec![svec!["group", "category", "count"]];

    for group in ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"] {
        for (i, category) in ["x", "y", "z"].iter().enumerate() {
            rows.push(vec![
                group.to_string(),
                category.to_string(),
                (i + 1).to_string(),
            ]);
        }
    }

    wrk.create("data.csv", rows);
}

fn spark_cmd(wrk: &Workdir, args: &[&str]) -> std::process::Command {
    let mut cmd = wrk.command("spark");
    cmd.arg("count")
        .args(["-c", "category", "-g", "group", "--color", "never"])
        .args(args)
        .arg("data.csv");
    cmd
}

fn assert_not_enough_cols(wrk: &Workdir, args: &[&str]) {
    let mut cmd = spark_cmd(wrk, args);
    let output = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");
    assert!(stderr.contains("not enough cols"), "stderr: {stderr}");
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}

#[test]
fn spark_small_multiples_fit_in_cols() {
    let wrk = Workdir::new("spark_small_multiples_fit_in_cols");
    create_data(&wrk);

    let mut cmd = spark_cmd(&wrk, &["-S", "5", "-W", "5", "--cols", "80"]);
    let got: String = wrk.stdout(&mut cmd);

    assert!(got.lines().any(|line| line.contains('▁')));

    for line in got.lines() {
        assert!(line.chars().count() <= 80, "line is too wide: {line}");
    }
}

#[test]
fn spark_small_multiples_too_narrow() {
    let wrk = Workdir::new("spark_small_multiples_too_narrow");
    create_data(&wrk);

    assert_not_enough_cols(&wrk, &["-S", "12", "-W", "5", "--cols", "80"]);
}

#[test]
fn spark_more_small_multiples_than_cols() {
    let wrk = Workdir::new("spark_more_small_multiples_than_cols");
    create_data(&wrk);

    assert_not_enough_cols(&wrk, &["-S", "100", "--cols", "80"]);
}

#[test]
fn spark_width_larger_than_cols() {
    let wrk = Workdir::new("spark_width_larger_than_cols");
    create_data(&wrk);

    assert_not_enough_cols(&wrk, &["-W", "20", "--cols", "12"]);
}

#[test]
fn spark_wrap_width_larger_than_cols() {
    let wrk = Workdir::new("spark_wrap_width_larger_than_cols");
    create_data(&wrk);

    assert_not_enough_cols(&wrk, &["-w", "-W", "20", "--cols", "12"]);
}
