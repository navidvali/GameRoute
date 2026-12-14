use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_gameroute"))
}

#[test]
fn help_describes_all_commands() {
    let output = cli().arg("--help").output().unwrap();
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(output.status.success());
    assert!(help.contains("ping"));
    assert!(help.contains("demo"));
    assert!(help.contains("history"));
}

#[test]
fn invalid_measurement_options_exit_before_probing() {
    for (flag, value) in [
        ("--count", "0"),
        ("--count", "100001"),
        ("--interval", "99"),
        ("--interval", "60001"),
        ("--timeout", "49"),
        ("--timeout", "10001"),
    ] {
        let output = cli()
            .args(["ping", "127.0.0.1", flag, value])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(String::from_utf8(output.stderr).unwrap().contains(flag));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn demo_reports_one_dropped_reply_and_a_summary() {
    let output = cli().args(["demo", "--no-history"]).output().unwrap();
    assert!(output.status.success(), "{:?}", output);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("UDP loopback"));
    assert!(text
        .lines()
        .any(|line| line.split_whitespace().take(2).eq(["5", "timeout"])));
    assert!(text.contains("8 sent, 7 received, 1 lost (12.5%)"));
    assert!(text.contains("RTT min/avg/max (ms)"));
    assert!(text.contains("Mean jitter (ms)"));
}

#[test]
#[ignore = "requires permission for native ICMP on the host"]
fn native_loopback() {
    let output = cli()
        .args(["ping", "127.0.0.1", "-c", "3", "-i", "100", "--no-history"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("3 sent, 3 received, 0 lost (0.0%)"), "{text}");
}

fn test_dir(name: &str) -> std::path::PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("gameroute-{name}-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    path
}

#[test]
fn comparison_persists_and_can_be_inspected_in_another_process() {
    let dir = test_dir("history");
    let file = dir.join("test data.sqlite3");
    let output = cli()
        .args(["demo", "--compare", "--window", "3", "--db"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let live = String::from_utf8(output.stdout).unwrap();
    for item in [
        "Rolling window of 3",
        "7 received, 1 lost",
        "8 received, 0 lost",
        "Saved run #1",
        "P50/P95/P99",
    ] {
        assert!(live.contains(item), "{live}");
    }
    let list = cli()
        .arg("--db")
        .arg(&file)
        .args(["history", "--limit", "1"])
        .output()
        .unwrap();
    assert!(list.status.success(), "{list:?}");
    let text = String::from_utf8(list.stdout).unwrap();
    for item in [
        "Variable",
        "Steady",
        "DEMO",
        "7/8 replies",
        "8/8 replies",
        "P95",
        "P99",
        "score",
    ] {
        assert!(text.contains(item), "{text}");
    }
    let details = cli()
        .args(["history", "--run", "1", "--db"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(details.status.success(), "{details:?}");
    let raw = String::from_utf8(details.stdout).unwrap();
    assert_eq!(raw.lines().filter(|s| s.ends_with("timeout")).count(), 1);
    assert_eq!(
        raw.lines()
            .filter(|s| s
                .split_whitespace()
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .is_some()
                && s.split_whitespace().count() == 3)
            .count(),
        16
    );
    assert!(raw.contains("window 3"));
    let missing = cli()
        .args(["history", "--run", "99", "--db"])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8(missing.stderr)
        .unwrap()
        .contains("no saved run #99"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn no_history_never_creates_the_data_directory() {
    let dir = test_dir("private");
    let output = cli()
        .env("LOCALAPPDATA", &dir)
        .env("XDG_DATA_HOME", &dir)
        .args(["demo", "--no-history"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn rejects_ambiguous_or_out_of_range_inputs() {
    for args in [
        &["ping", "127.0.0.1", "127.0.0.1", "--no-history"][..],
        &["ping", "127.0.0.1", "--window", "2", "--no-history"],
        &["demo", "--window", "1001"],
        &["history", "--limit", "0"],
        &["history", "--run", "0"],
        &["history", "--run", "1", "--limit", "10"],
        &[
            "ping",
            "127.0.0.1",
            "127.0.0.2",
            "127.0.0.3",
            "127.0.0.4",
            "127.0.0.5",
            "127.0.0.6",
            "127.0.0.7",
            "127.0.0.8",
            "127.0.0.9",
            "--no-history",
        ],
    ] {
        let output = cli().args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

#[test]
fn missing_history_path_is_not_created_by_listing() {
    let dir = test_dir("missing");
    let path = dir.join("missing.db");
    let result = cli().args(["history", "--db"]).arg(&path).output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("no history file"));
    assert!(!path.exists());
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn unreadable_database_is_preserved_with_an_actionable_message() {
    let dir = test_dir("unreadable");
    let path = dir.join("not-a-database");
    std::fs::write(&path, "not a SQLite database").unwrap();
    let result = cli().args(["history", "--db"]).arg(&path).output().unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("Keep the original file"));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "not a SQLite database"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn trace_rejects_bad_destinations_before_probing() {
    for address in ["https://localhost", "127.1", "224.0.0.1", "0.0.0.0"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_gameroute"))
            .args(["trace", address])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }
}

#[test]
#[ignore = "requires local ICMP or UDP error queue support"]
fn trace_loopback() {
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_gameroute"))
        .args(["trace", "127.0.0.1"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result);
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("reached"));
    assert!(text.lines().nth(1).unwrap().trim_start().starts_with("1 "));
}
