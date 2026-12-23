//! Static preflight checks for Stellar Soroban smart contract repositories.

mod manifest;
mod source;

use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::{Serialize, Serializer};
use walkdir::{DirEntry, WalkDir};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Severity::Warning => "warning",
            Severity::Error => "error",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    ReleaseOptLevel,
    ReleaseOverflowChecks,
    ReleaseLto,
    ReleaseStrip,
    ReleasePanic,
    CdylibCrateType,
    Unwrap,
    Expect,
    Panic,
    Todo,
    Unimplemented,
    MissingRequireAuth,
    UnsafeBlock,
}

impl Rule {
    pub const ALL: [Rule; 13] = [
        Rule::ReleaseOptLevel,
        Rule::ReleaseOverflowChecks,
        Rule::ReleaseLto,
        Rule::ReleaseStrip,
        Rule::ReleasePanic,
        Rule::CdylibCrateType,
        Rule::Unwrap,
        Rule::Expect,
        Rule::Panic,
        Rule::Todo,
        Rule::Unimplemented,
        Rule::MissingRequireAuth,
        Rule::UnsafeBlock,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Rule::ReleaseOptLevel => "release-opt-level",
            Rule::ReleaseOverflowChecks => "release-overflow-checks",
            Rule::ReleaseLto => "release-lto",
            Rule::ReleaseStrip => "release-strip",
            Rule::ReleasePanic => "release-panic",
            Rule::CdylibCrateType => "cdylib-crate-type",
            Rule::Unwrap => "unwrap",
            Rule::Expect => "expect",
            Rule::Panic => "panic",
            Rule::Todo => "todo",
            Rule::Unimplemented => "unimplemented",
            Rule::MissingRequireAuth => "missing-require-auth",
            Rule::UnsafeBlock => "unsafe-block",
        }
    }

    pub fn severity(self) -> Severity {
        match self {
            Rule::ReleaseOverflowChecks
            | Rule::CdylibCrateType
            | Rule::Todo
            | Rule::Unimplemented
            | Rule::MissingRequireAuth
            | Rule::UnsafeBlock => Severity::Error,
            _ => Severity::Warning,
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for Rule {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Rule::ALL
            .into_iter()
            .find(|r| r.id() == s)
            .ok_or_else(|| format!("unknown rule `{s}`"))
    }
}

impl Serialize for Rule {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub rule: Rule,
    pub severity: Severity,
    pub file: PathBuf,
    pub line: Option<usize>,
    pub message: String,
}

impl Finding {
    fn new(rule: Rule, file: &Path, line: Option<usize>, message: String) -> Self {
        Finding {
            rule,
            severity: rule.severity(),
            file: file.to_path_buf(),
            line,
            message,
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}[{}] {}", self.severity, self.rule, self.message)
    }
}

#[derive(Debug)]
pub enum Error {
    NoManifest(PathBuf),
    Io(PathBuf, std::io::Error),
    Toml(PathBuf, toml::de::Error),
    Rust(PathBuf, syn::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::NoManifest(p) => write!(f, "no Cargo.toml in {}", p.display()),
            Error::Io(p, e) => write!(f, "{}: {e}", p.display()),
            Error::Toml(p, e) => write!(f, "{}: invalid TOML: {e}", p.display()),
            Error::Rust(p, e) => write!(f, "{}: parse error: {e}", p.display()),
        }
    }
}

impl std::error::Error for Error {}

/// Runs every check against the repository at `root`.
pub fn check(root: &Path) -> Result<Vec<Finding>, Error> {
    if !root.join("Cargo.toml").is_file() {
        return Err(Error::NoManifest(root.to_path_buf()));
    }
    let mut findings = Vec::new();
    let walker = WalkDir::new(root).sort_by_file_name().into_iter();
    for entry in walker.filter_entry(|e| e.depth() == 0 || !is_skipped_dir(e)) {
        let entry = entry.map_err(|e| {
            let path = e.path().unwrap_or(root).to_path_buf();
            Error::Io(path, e.into())
        })?;
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(path);
        if !entry.file_type().is_file() {
            continue;
        }
        if entry.file_name() == "Cargo.toml" {
            let text = read(path)?;
            let table = text
                .parse()
                .map_err(|e| Error::Toml(path.to_path_buf(), e))?;
            if entry.depth() == 1 {
                findings.extend(manifest::check_profile(&table, rel));
            }
            findings.extend(manifest::check_crate_type(&table, rel));
        } else if path.extension().is_some_and(|e| e == "rs") && !is_test_file(path) {
            let text = read(path)?;
            let found =
                source::check(&text, rel).map_err(|e| Error::Rust(path.to_path_buf(), e))?;
            findings.extend(found);
        }
    }
    findings.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    Ok(findings)
}

fn read(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|e| Error::Io(path.to_path_buf(), e))
}

fn is_skipped_dir(entry: &DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy();
    entry.file_type().is_dir()
        && (name.starts_with('.') || matches!(&*name, "target" | "tests" | "benches"))
}

fn is_test_file(path: &Path) -> bool {
    path.file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s == "test" || s == "tests" || s.ends_with("_test"))
}
