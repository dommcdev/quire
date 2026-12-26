use std::process::Command;

#[test]
fn bench_measures_edits_that_reshape_one_paragraph() {
    let dir = std::env::temp_dir().join(format!("quire-bench-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_quire-cli"))
        .arg("bench")
        .arg(&dir)
        .output()
        .unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (_, rows) = stdout.split_once("Max reshaped\n").unwrap();
    for (i, name) in ["small-1p", "medium-30p", "huge-200p", "media-heavy"]
        .iter()
        .enumerate()
    {
        let row: Vec<_> = rows.lines().nth(i).unwrap().split_whitespace().collect();
        assert_eq!(row[0], *name);
        assert!(row[1].parse::<f64>().unwrap() <= row[3].parse::<f64>().unwrap());
        assert_eq!(row[5], "1");
    }
}
