//! Counts the decisions in each function.
//!
//! A `match` is one decision, whatever its number of arms, because the compiler
//! already proves that every case is handled. A `?` is none, because it only
//! hands a failure over.

use std::ops::RangeInclusive;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

#[derive(Debug, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub lines: RangeInclusive<usize>,
    pub complexity: u32,
}

/// The functions of a file, without its tests.
pub fn functions(source: &str) -> syn::Result<Vec<Function>> {
    let mut finder = Finder::default();
    finder.visit_file(&syn::parse_file(source)?);
    Ok(finder.found)
}

#[derive(Default)]
struct Finder {
    found: Vec<Function>,
    /// The type whose `impl` or trait is being read.
    owner: Option<String>,
}

impl Finder {
    fn add(&mut self, name: &syn::Ident, span: proc_macro2::Span, body: &syn::Block) {
        let mut decisions = Decisions(0);
        decisions.visit_block(body);
        self.found.push(Function {
            name: match &self.owner {
                Some(owner) => format!("{owner}::{name}"),
                None => name.to_string(),
            },
            lines: span.start().line..=span.end().line,
            complexity: decisions.0.saturating_add(1),
        });
    }

    fn inside(&mut self, owner: Option<String>, visit: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.owner, owner);
        visit(self);
        self.owner = outer;
    }
}

impl<'a> Visit<'a> for Finder {
    fn visit_item_mod(&mut self, module: &'a syn::ItemMod) {
        if !is_test(&module.attrs) {
            visit::visit_item_mod(self, module);
        }
    }

    fn visit_item_impl(&mut self, block: &'a syn::ItemImpl) {
        let owner = match &*block.self_ty {
            syn::Type::Path(ty) => ty.path.segments.last().map(|part| part.ident.to_string()),
            _ => None,
        };
        self.inside(owner, |finder| visit::visit_item_impl(finder, block));
    }

    fn visit_item_trait(&mut self, item: &'a syn::ItemTrait) {
        let owner = Some(item.ident.to_string());
        self.inside(owner, |finder| visit::visit_item_trait(finder, item));
    }

    fn visit_item_fn(&mut self, function: &'a syn::ItemFn) {
        if is_test(&function.attrs) {
            return;
        }
        self.add(&function.sig.ident, function.span(), &function.block);
        self.inside(None, |finder| visit::visit_item_fn(finder, function));
    }

    fn visit_impl_item_fn(&mut self, function: &'a syn::ImplItemFn) {
        self.add(&function.sig.ident, function.span(), &function.block);
        visit::visit_impl_item_fn(self, function);
    }

    fn visit_trait_item_fn(&mut self, function: &'a syn::TraitItemFn) {
        if let Some(body) = &function.default {
            self.add(&function.sig.ident, function.span(), body);
        }
        visit::visit_trait_item_fn(self, function);
    }
}

fn is_test(attributes: &[syn::Attribute]) -> bool {
    attributes.iter().any(|attribute| {
        let is_cfg_test = attribute.path().is_ident("cfg")
            && attribute
                .parse_args::<syn::Ident>()
                .is_ok_and(|name| name == "test");
        attribute.path().is_ident("test") || is_cfg_test
    })
}

/// Counts what makes the code take one way or another.
struct Decisions(u32);

impl Decisions {
    fn count(&mut self, decides: bool) {
        self.0 = self.0.saturating_add(u32::from(decides));
    }
}

impl<'a> Visit<'a> for Decisions {
    fn visit_expr(&mut self, expr: &'a syn::Expr) {
        let decides = match expr {
            syn::Expr::If(_)
            | syn::Expr::While(_)
            | syn::Expr::ForLoop(_)
            | syn::Expr::Loop(_)
            | syn::Expr::Match(_) => true,
            syn::Expr::Binary(binary) => {
                matches!(binary.op, syn::BinOp::And(_) | syn::BinOp::Or(_))
            }
            _ => false,
        };
        self.count(decides);
        visit::visit_expr(self, expr);
    }

    /// A condition added to an arm is a decision of its own.
    fn visit_arm(&mut self, arm: &'a syn::Arm) {
        self.count(arm.guard.is_some());
        visit::visit_arm(self, arm);
    }

    /// `let ... else`
    fn visit_local(&mut self, local: &'a syn::Local) {
        let has_else = local
            .init
            .as_ref()
            .is_some_and(|init| init.diverge.is_some());
        self.count(has_else);
        visit::visit_local(self, local);
    }

    /// A function inside another is counted on its own.
    fn visit_item(&mut self, _: &'a syn::Item) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complexity(body: &str) -> u32 {
        let found = functions(&format!("fn f() {{ {body} }}")).unwrap();
        found.first().unwrap().complexity
    }

    #[test]
    fn each_decision_adds_one() {
        for (body, expected) in [
            ("", 1),
            ("if a { 1 } else if b { 2 } else { 3 }", 3),
            ("if a && b || c {}", 4),
            ("for x in y { while z { loop { break } } }", 4),
            ("let Some(x) = y else { return };", 2),
            ("list.map(|x| if x { 1 } else { 2 })", 2),
        ] {
            assert_eq!(complexity(body), expected, "{body}");
        }
    }

    #[test]
    fn a_match_is_one_decision_and_its_conditions_count() {
        assert_eq!(complexity("match x { 1 => a, 2 => b, _ => c }"), 2);
        assert_eq!(complexity("match x { 1 if y => a, _ => c }"), 3);
        assert_eq!(complexity("match x { 1 => if y {}, _ => c }"), 3);
    }

    #[test]
    fn handing_a_failure_over_is_not_a_decision() {
        assert_eq!(complexity("a()?; b()?"), 1);
    }

    #[test]
    fn functions_have_owner_and_lines() {
        let source = "impl<'a> Lexer<'a> {\n    /// Doc\n    fn scan(&self) {\n    }\n}\n\
                      trait Walk {\n fn step(&self) { fn inner() {} }\n fn stop(&self);\n}";
        let found = functions(source).unwrap();
        let names: Vec<&str> = found.iter().map(|function| &*function.name).collect();
        assert_eq!(names, ["Lexer::scan", "Walk::step", "Walk::inner"]);
        assert_eq!(found.first().unwrap().lines, 2..=4);
    }

    #[test]
    fn tests_are_left_out() {
        let source = "#[cfg(test)] mod tests { fn help() {} }\n#[test] fn works() {}\n\
                      #[cfg(unix)] mod unix { fn kept() {} }";
        let found = functions(source).unwrap();
        let names: Vec<&str> = found.iter().map(|function| &*function.name).collect();
        assert_eq!(names, ["kept"]);
    }
}
