# soroban-preflight

Static checks for Stellar Soroban contract repositories. Run it before
deploying or in CI to catch release-profile mistakes, missing authorization,
and code paths that abort the contract.

It reads `Cargo.toml` files and parses Rust sources with `syn`. Nothing is
compiled or executed.

## Install

```sh
cargo install --git https://github.com/pythonyx135793/soroban-preflight
```

Or from a checkout:

```sh
cargo install --path .
```

## Usage

```sh
soroban-preflight [--path <dir>] [--format text|json] [--strict] [--ignore <rule>]...
```

| Flag | Description |
| --- | --- |
| `--path <dir>` | Repository root containing `Cargo.toml` (default `.`) |
| `--format text\|json` | Output format (default `text`) |
| `--strict` | Also fail on warnings |
| `--ignore <rule>` | Skip a rule by id; repeatable |

Exit codes: `0` passed, `1` errors found (or warnings with `--strict`),
`2` usage or I/O error.

## Rules

| Id | Severity | Checks |
| --- | --- | --- |
| `release-opt-level` | warning | `[profile.release] opt-level = "z"` |
| `release-overflow-checks` | error | `[profile.release] overflow-checks = true` |
| `release-lto` | warning | `[profile.release] lto = true` |
| `release-strip` | warning | `[profile.release] strip = "symbols"` |
| `release-panic` | warning | `[profile.release] panic = "abort"` |
| `cdylib-crate-type` | error | `[lib] crate-type` includes `"cdylib"` |
| `unwrap` | warning | `.unwrap()` calls |
| `expect` | warning | `.expect(..)` calls |
| `panic` | warning | `panic!` (use `panic_with_error!`) |
| `todo` | error | `todo!` |
| `unimplemented` | error | `unimplemented!` |
| `missing-require-auth` | error | Exported fn in a `#[contractimpl]` block takes an `Address` but never calls `require_auth()` or `require_auth_for_args()` |
| `unsafe-block` | error | `unsafe { .. }` blocks |

Scope:

- Profile rules apply to the root `Cargo.toml`, where Cargo reads profiles.
- `cdylib-crate-type` applies to every package that depends on `soroban-sdk`.
- Source rules skip `#[cfg(test)]` items, `#[test]` functions, `tests/` and
  `benches/` directories, and files named `test.rs` or `*_test.rs`. `target/`
  and hidden directories are skipped too.
- In `#[contractimpl]` blocks, `pub fn`s and all methods of trait impls count
  as exported. The auth check only looks for a call anywhere in the function
  body; read-only getters such as `balance(id: Address)` will be flagged.
- Code inside macro invocations other than the flagged macros is not inspected.

## Sample output

```
$ soroban-preflight --path tests/fixtures/buggy
Cargo.toml: warning[release-opt-level] [profile.release] opt-level = 3, expected "z"
Cargo.toml: error[release-overflow-checks] [profile.release] is missing overflow-checks = true
Cargo.toml: warning[release-lto] [profile.release] lto = false, expected true
Cargo.toml: warning[release-strip] [profile.release] is missing strip = "symbols"
Cargo.toml: warning[release-panic] [profile.release] is missing panic = "abort"
Cargo.toml: error[cdylib-crate-type] [lib] crate-type does not include "cdylib"
src/lib.rs:9: error[missing-require-auth] `transfer` takes an Address but never calls require_auth
src/lib.rs:10: warning[unwrap] `.unwrap()` can abort the contract; return an error instead
src/lib.rs:12: warning[panic] `panic!` aborts without a contract error; prefer panic_with_error!
src/lib.rs:18: warning[expect] `.expect()` can abort the contract; return an error instead
src/lib.rs:22: error[todo] unfinished code path
src/lib.rs:26: error[unimplemented] unfinished code path
src/lib.rs:30: error[unsafe-block] unsafe block in contract code
6 errors, 7 warnings
```

JSON output:

```json
{
  "errors": 6,
  "findings": [
    {
      "file": "Cargo.toml",
      "line": null,
      "message": "[profile.release] opt-level = 3, expected \"z\"",
      "rule": "release-opt-level",
      "severity": "warning"
    }
  ],
  "warnings": 7
}
```

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`tests/fixtures/clean` must pass with `--strict`; `tests/fixtures/buggy`
must trigger every rule.

## License

MIT
