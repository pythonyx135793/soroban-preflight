use std::path::Path;

use toml::{Table, Value};

use crate::{Finding, Rule};

type Accept = fn(&Value) -> bool;

const PROFILE: [(Rule, &str, &str, Accept); 5] = [
    (Rule::ReleaseOptLevel, "opt-level", "\"z\"", |v| {
        v.as_str() == Some("z")
    }),
    (
        Rule::ReleaseOverflowChecks,
        "overflow-checks",
        "true",
        |v| v.as_bool() == Some(true),
    ),
    (Rule::ReleaseLto, "lto", "true", |v| {
        v.as_bool() == Some(true) || v.as_str() == Some("fat")
    }),
    (Rule::ReleaseStrip, "strip", "\"symbols\"", |v| {
        v.as_bool() == Some(true) || v.as_str() == Some("symbols")
    }),
    (Rule::ReleasePanic, "panic", "\"abort\"", |v| {
        v.as_str() == Some("abort")
    }),
];

pub fn check_profile(manifest: &Table, file: &Path) -> Vec<Finding> {
    let release = manifest
        .get("profile")
        .and_then(|p| p.get("release"))
        .and_then(Value::as_table);
    PROFILE
        .iter()
        .filter_map(|&(rule, key, want, accept)| {
            let message = match release.and_then(|r| r.get(key)) {
                Some(v) if accept(v) => return None,
                Some(v) => format!("[profile.release] {key} = {v}, expected {want}"),
                None => format!("[profile.release] is missing {key} = {want}"),
            };
            Some(Finding::new(rule, file, None, message))
        })
        .collect()
}

/// Only packages that depend on soroban-sdk are treated as contracts.
pub fn check_crate_type(manifest: &Table, file: &Path) -> Option<Finding> {
    let is_contract = manifest.contains_key("package")
        && manifest
            .get("dependencies")
            .and_then(Value::as_table)
            .is_some_and(|deps| deps.contains_key("soroban-sdk"));
    let has_cdylib = manifest
        .get("lib")
        .and_then(|lib| lib.get("crate-type"))
        .and_then(Value::as_array)
        .is_some_and(|types| types.iter().any(|t| t.as_str() == Some("cdylib")));
    (is_contract && !has_cdylib).then(|| {
        let message = "[lib] crate-type does not include \"cdylib\"".to_string();
        Finding::new(Rule::CdylibCrateType, file, None, message)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(findings: impl IntoIterator<Item = Finding>) -> Vec<Rule> {
        findings.into_iter().map(|f| f.rule).collect()
    }

    #[test]
    fn accepts_recommended_profile() {
        let toml: Table = r#"
            [profile.release]
            opt-level = "z"
            overflow-checks = true
            lto = "fat"
            strip = true
            panic = "abort"
        "#
        .parse()
        .unwrap();
        assert!(check_profile(&toml, Path::new("Cargo.toml")).is_empty());
    }

    #[test]
    fn flags_wrong_and_missing_profile_keys() {
        let toml: Table = "[profile.release]\nopt-level = 3\nlto = true\n"
            .parse()
            .unwrap();
        let found = check_profile(&toml, Path::new("Cargo.toml"));
        assert_eq!(
            rules(found.clone()),
            [
                Rule::ReleaseOptLevel,
                Rule::ReleaseOverflowChecks,
                Rule::ReleaseStrip,
                Rule::ReleasePanic
            ]
        );
        assert!(found[0].message.contains("opt-level = 3"));
    }

    #[test]
    fn crate_type_only_checked_for_contracts() {
        let lib: Table = "[package]\nname = \"x\"\n[dependencies]\nserde = \"1\""
            .parse()
            .unwrap();
        assert!(check_crate_type(&lib, Path::new("Cargo.toml")).is_none());

        let contract: Table = "[package]\nname = \"x\"\n[lib]\ncrate-type = [\"rlib\"]\n[dependencies]\nsoroban-sdk = \"22\""
            .parse()
            .unwrap();
        let found = check_crate_type(&contract, Path::new("Cargo.toml"));
        assert_eq!(rules(found), [Rule::CdylibCrateType]);
    }
}
