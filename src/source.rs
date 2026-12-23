use std::path::Path;

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, ExprMethodCall, FnArg, ImplItem, Type, Visibility};

use crate::{Finding, Rule};

pub fn check(src: &str, file: &Path) -> syn::Result<Vec<Finding>> {
    let ast = syn::parse_file(src)?;
    let mut visitor = Checker {
        file,
        findings: Vec::new(),
    };
    visitor.visit_file(&ast);
    Ok(visitor.findings)
}

struct Checker<'a> {
    file: &'a Path,
    findings: Vec<Finding>,
}

impl Checker<'_> {
    fn report(&mut self, rule: Rule, span: Span, message: String) {
        let line = Some(span.start().line);
        self.findings
            .push(Finding::new(rule, self.file, line, message));
    }
}

impl<'ast> Visit<'ast> for Checker<'_> {
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        if !is_test(&m.attrs) {
            visit::visit_item_mod(self, m);
        }
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        if !is_test(&f.attrs) {
            visit::visit_item_fn(self, f);
        }
    }

    fn visit_item_impl(&mut self, imp: &'ast syn::ItemImpl) {
        if is_test(&imp.attrs) {
            return;
        }
        if has_attr(&imp.attrs, "contractimpl") {
            for item in &imp.items {
                let ImplItem::Fn(f) = item else { continue };
                let exported = imp.trait_.is_some() || matches!(f.vis, Visibility::Public(_));
                let takes_address = f.sig.inputs.iter().any(|arg| match arg {
                    FnArg::Typed(pat) => is_address(&pat.ty),
                    FnArg::Receiver(_) => false,
                });
                if exported && takes_address && !calls_require_auth(&f.block) {
                    let name = &f.sig.ident;
                    let message = format!("`{name}` takes an Address but never calls require_auth");
                    self.report(Rule::MissingRequireAuth, name.span(), message);
                }
            }
        }
        visit::visit_item_impl(self, imp);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        let rule = match call.method.to_string().as_str() {
            "unwrap" if call.args.is_empty() => Some(Rule::Unwrap),
            "expect" if call.args.len() == 1 => Some(Rule::Expect),
            _ => None,
        };
        if let Some(rule) = rule {
            let message = format!(
                "`.{}()` can abort the contract; return an error instead",
                call.method
            );
            self.report(rule, call.method.span(), message);
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let rule = match mac.path.segments.last().map(|s| s.ident.to_string()) {
            Some(name) if name == "panic" => Rule::Panic,
            Some(name) if name == "todo" => Rule::Todo,
            Some(name) if name == "unimplemented" => Rule::Unimplemented,
            _ => return,
        };
        let message = match rule {
            Rule::Panic => "`panic!` aborts without a contract error; prefer panic_with_error!",
            _ => "unfinished code path",
        };
        self.report(rule, mac.path.span(), message.to_string());
    }

    fn visit_expr_unsafe(&mut self, e: &'ast syn::ExprUnsafe) {
        let message = "unsafe block in contract code".to_string();
        self.report(Rule::UnsafeBlock, e.unsafe_token.span, message);
        visit::visit_expr_unsafe(self, e);
    }
}

fn has_attr(attrs: &[Attribute], name: &str) -> bool {
    attrs
        .iter()
        .any(|a| a.path().segments.last().is_some_and(|s| s.ident == name))
}

fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("test")
            || (a.path().is_ident("cfg")
                && a.parse_args::<syn::Path>()
                    .is_ok_and(|p| p.is_ident("test")))
    })
}

fn is_address(ty: &Type) -> bool {
    match ty {
        Type::Reference(r) => is_address(&r.elem),
        Type::Path(p) => p.path.segments.last().is_some_and(|s| s.ident == "Address"),
        _ => false,
    }
}

fn calls_require_auth(block: &syn::Block) -> bool {
    struct Finder(bool);
    impl<'ast> Visit<'ast> for Finder {
        fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
            self.0 |= call.method == "require_auth" || call.method == "require_auth_for_args";
            visit::visit_expr_method_call(self, call);
        }
    }
    let mut finder = Finder(false);
    finder.visit_block(block);
    finder.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(src: &str) -> Vec<(Rule, usize)> {
        check(src, Path::new("lib.rs"))
            .unwrap()
            .into_iter()
            .map(|f| (f.rule, f.line.unwrap()))
            .collect()
    }

    #[test]
    fn flags_aborting_calls_and_macros() {
        let src = "fn f(x: Option<u8>) {\n    x.unwrap();\n    x.expect(\"x\");\n    panic!(\"no\");\n    todo!();\n    unimplemented!();\n}";
        assert_eq!(
            rules(src),
            [
                (Rule::Unwrap, 2),
                (Rule::Expect, 3),
                (Rule::Panic, 4),
                (Rule::Todo, 5),
                (Rule::Unimplemented, 6)
            ]
        );
    }

    #[test]
    fn skips_test_code() {
        let src = "#[cfg(test)]\nmod tests { fn f() { None::<u8>.unwrap(); } }\n#[test]\nfn t() { todo!() }";
        assert!(rules(src).is_empty());
    }

    #[test]
    fn flags_unsafe_blocks() {
        assert_eq!(rules("fn f() { unsafe {} }"), [(Rule::UnsafeBlock, 1)]);
    }

    #[test]
    fn requires_auth_for_address_params() {
        let src = "
#[contractimpl]
impl Token {
    pub fn transfer(env: Env, from: Address, to: Address) { from.require_auth(); }
    pub fn burn(env: Env, from: &Address) {}
    pub fn approve(env: Env, from: Address) { from.require_auth_for_args(()); }
    fn helper(from: Address) {}
}
impl Other {
    pub fn plain(from: Address) {}
}";
        assert_eq!(rules(src), [(Rule::MissingRequireAuth, 5)]);
    }

    #[test]
    fn trait_impl_methods_are_exported() {
        let src = "#[soroban_sdk::contractimpl]\nimpl Iface for C {\n    fn set(env: Env, admin: Address) {}\n}";
        assert_eq!(rules(src), [(Rule::MissingRequireAuth, 3)]);
    }
}
