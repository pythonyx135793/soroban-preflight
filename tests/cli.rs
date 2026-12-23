use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::Value;
use soroban_preflight::{Rule, Severity};

const CLEAN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/clean");
const BUGGY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/buggy");

fn preflight(path: &str) -> Command {
    let mut cmd = Command::cargo_bin("soroban-preflight").unwrap();
    cmd.args(["--path", path]);
    cmd
}

#[test]
fn clean_fixture_passes_strict() {
    preflight(CLEAN)
        .arg("--strict")
        .assert()
        .success()
        .stdout("0 errors, 0 warnings\n");
}

#[test]
fn buggy_fixture_triggers_every_rule() {
    let output = preflight(BUGGY)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let ids: Vec<&str> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    for rule in Rule::ALL {
        assert!(ids.contains(&rule.id()), "{rule} not triggered");
    }
    let unwraps = ids.iter().filter(|id| **id == "unwrap").count();
    assert_eq!(unwraps, 1, "test module should be skipped");
}

#[test]
fn text_output_has_locations() {
    preflight(BUGGY)
        .assert()
        .code(1)
        .stdout(predicate::str::contains(
            "src/lib.rs:9: error[missing-require-auth] `transfer` takes an Address",
        ))
        .stdout(predicate::str::contains(
            "Cargo.toml: warning[release-opt-level]",
        ));
}

#[test]
fn warnings_only_fail_in_strict_mode() {
    let mut cmd = preflight(BUGGY);
    for rule in Rule::ALL.iter().filter(|r| r.severity() == Severity::Error) {
        cmd.args(["--ignore", rule.id()]);
    }
    cmd.assert().success();
    cmd.arg("--strict").assert().code(1);
}

#[test]
fn unknown_rule_is_usage_error() {
    preflight(CLEAN)
        .args(["--ignore", "nope"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unknown rule `nope`"));
}

#[test]
fn missing_manifest_is_io_error() {
    preflight(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))
        .assert()
        .code(2)
        .stderr(predicate::str::contains("no Cargo.toml"));
}
