use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use soroban_preflight::{Finding, Rule, Severity};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// Repository root containing Cargo.toml
    #[arg(long, default_value = ".")]
    path: PathBuf,

    /// Output format
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Exit with status 1 on warnings as well as errors
    #[arg(long)]
    strict: bool,

    /// Skip a rule by id (repeatable)
    #[arg(long, value_name = "RULE")]
    ignore: Vec<Rule>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let findings: Vec<Finding> = match soroban_preflight::check(&cli.path) {
        Ok(found) => found
            .into_iter()
            .filter(|f| !cli.ignore.contains(&f.rule))
            .collect(),
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let count = |s| findings.iter().filter(|f| f.severity == s).count();
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));

    match cli.format {
        Format::Text => {
            for f in &findings {
                println!("{f}");
            }
            println!(
                "{}, {}",
                plural(errors, "error"),
                plural(warnings, "warning")
            );
        }
        Format::Json => {
            let report = serde_json::json!({
                "findings": findings,
                "errors": errors,
                "warnings": warnings,
            });
            println!("{report:#}");
        }
    }

    if errors > 0 || (cli.strict && warnings > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}
