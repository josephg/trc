//! `impl Trait` in the signature of a fn where it may not stand: within `fn(..)`, `Fn(..)` and `<A as B>::C`, and in the
//! arguments of another one.
//!
//! rustc: `ImplTraitPosition` in `rustc_ast_lowering`, `NestedImplTrait` in `ast_validation.rs`.
use crate::around;
use crate::fail::CompileError;
use crate::glob::*;
use crate::lex::*;

/// A bracket that is open, `(`, `[` or `<`.
#[derive(Clone, Copy, Default)]
struct Open {
    /// Where a type stands that is written next, if no `impl Trait` may stand there; and the same behind a `,`.
    not_in: Option<&'static str>,
    not_in_next: Option<&'static str>,
    /// It is among the arguments of an `impl Trait`, and not behind a `Name =`.
    in_impl: bool,
    /// Behind an `impl` that is in this bracket itself, up to the next `,`.
    behind_impl: bool,
    /// What lies in the result that is written behind the last `(..)`, if this is one.
    result: Option<&'static str>,
}

/// The errors in the signatures of the fns of this crate.
pub fn misplaced(g: &G) -> Vec<CompileError> {
    let mut found = vec![];
    // Constructors and what a derive makes have no such text.
    for f in around::own_fns(g).filter(|f| around::name_of(g, f).is_some()) {
        signature(g, f, &mut found)
    }
    found
}

fn signature(g: &G, f: &Func, found: &mut Vec<CompileError>) {
    let close = g.behind_tree(f.sig) - 1;
    let is_end = |q: u32| matches!(g.tok(q).kind(), k::LC | k::RC | k::SEMI | k::EOF) || g.tok(q) == kw(s::WHERE);
    let mut end = close + 1;
    while !is_end(end) {
        end = g.behind_tree(end);
    }
    if !(f.sig..end).any(|q| g.tok(q) == kw(s::IMPL)) {
        return;
    }
    let is_foreign = f.cabi && !f.has_body() && f.home.is_own();
    let mut all = vec![Open::default()];
    let mut q = f.sig;
    while q < end {
        let t = g.tok(q);
        // Not what this thinks it is: it says nothing more.
        let Some(last) = all.last_mut() else { return };
        // What a bracket here takes over from around it.
        let within = Open { not_in: last.not_in, in_impl: last.in_impl || last.behind_impl, ..Open::default() };
        match t.kind() {
            k::LP | k::LB => {
                let before = g.tok(q - 1);
                let (inside, behind) = match before.kind() {
                    _ if q == f.sig => match is_foreign {
                        // Of its result the door says so.
                        true => (Some("`extern fn` parameters"), None),
                        false => (None, None),
                    },
                    _ if t.kind() == k::LB => (None, None),
                    _ if before == kw(s::FN) => (Some("`fn` pointer parameters"), Some("`fn` pointer return types")),
                    k::IDENT => {
                        let result = (!g.feature("impl_trait_in_fn_trait_return"))
                            .then_some("the return type of `Fn` trait bounds");
                        (Some("the parameters of `Fn` trait bounds"), result)
                    }
                    _ => (None, None),
                };
                last.result = behind;
                let not_in = inside.or(within.not_in);
                all.push(Open { not_in, not_in_next: not_in, ..within });
                q += 1;
                continue;
            }
            k::RP | k::RB => {
                all.pop();
                q += 1;
                continue;
            }
            // An array's length.
            k::LC => {
                q = g.behind_tree(q);
                continue;
            }
            _ => {}
        }
        match t {
            k::LT | k::SHL => {
                let is_of_path = matches!(g.tok(q - 1).kind(), k::IDENT) || g.tok(q - 1) == k::PATH || g.tok(q - 1) == kw(s::FOR);
                let not_in = if is_of_path { within.not_in } else { Some("paths") };
                all.push(Open { not_in, not_in_next: not_in, ..within });
                if t == k::SHL {
                    all.push(Open { not_in: Some("paths"), not_in_next: Some("paths"), ..within })
                }
            }
            k::GT | k::SHR => {
                all.pop();
                if t == k::SHR {
                    all.pop();
                }
            }
            k::ARROW => last.not_in = last.result.or(last.not_in),
            // `Name = impl A` is no argument.
            k::EQ => last.in_impl = false,
            k::COMMA => {
                let around = all.len().checked_sub(2).map(|n| all[n]).unwrap_or_default();
                let last = all.last_mut().expect("the outermost stays");
                (last.behind_impl, last.result, last.not_in) = (false, None, last.not_in_next);
                last.in_impl = around.in_impl || around.behind_impl;
            }
            _ if t == kw(s::IMPL) => {
                if last.in_impl {
                    found.push(CompileError::new(q, "nested `impl Trait` is not allowed").with_code(666))
                }
                if let Some(place) = last.not_in {
                    let msg = format!("`impl Trait` is not allowed in {place}");
                    found.push(CompileError::new(q, msg).with_code(562))
                }
                last.behind_impl = true
            }
            _ => {}
        }
        q += 1;
    }
}
