//! The crate of the library with what wasm lacks, and what of it a program needs.
use crate::{glob::*, wasm::HELP};
use std::ops::Range;

const RT: &str = include_str!("../lib/wasmrt.rs");

/// The crate of the library with what wasm lacks: `CRATE`. Its fns are C's, but for those that only it calls.
pub fn library(t: &crate::target::Target) -> String {
    let l: Vec<&str> = RT.split("//---").collect();
    let parts = if t.name == "wasm32-wasip1" {
        vec![l[0], l[1], l[2], l[3], include_str!("../lib/wasi_libc.rs"), include_str!("../lib/wasi_libc_text.rs")]
    } else {
        vec![l[0], l[1], l[3]]
    };
    let mut o = String::from("#![no_std]\n#![feature(f128)]\n#![allow(warnings)]\n");
    for line in parts.join("//---").lines() {
        let name = line.strip_prefix("    fn ").and_then(|r| r.split('(').next());
        let out = name.is_some_and(|n| {
            !n.starts_with("__")
                || n.starts_with("__wasilibc_")
                || HELP.contains(&n)
                || ["__end", "__errno_location"].contains(&n)
        });
        if out {
            o.push_str("    #[no_mangle] pub extern \"C\" ");
            o.push_str(line.trim_start());
        } else {
            o.push_str(line);
        }
        o.push('\n');
    }
    o
}

pub const CRATE: &str = "derust_wasm";

/// The fns of `CRATE`, or nothing.
pub(super) fn of_library(g: &G) -> Range<usize> {
    let Some(i) = g.crates.iter().position(|c| c.name == CRATE && c.metadata == "std") else {
        return 0..0;
    };
    // In a project other crates have rows between those of the library and those of this one.
    let end = if g.win.no == 0 {
        g.base.fns.row()
    } else {
        crate::shared::ground_len(g.fns.table)
    };
    let first = |m: ModId| {
        let (mut a, mut b) = (NBF.row(), end);
        while a < b {
            let c = (a + b) / 2;
            if g.fns[FnId::new(c)].module < m {
                a = c + 1;
            } else {
                b = c;
            }
        }
        a
    };
    first(g.crates[i].root)..g.crates.get(i + 1).map_or(end, |c| first(c.root))
}

/// A panic is nothing but a trap.
pub(super) fn quiet(g: &G) -> bool {
    !g.loud && g.aborts
}

/// What `link` calls of that crate: always, if `help` is `None`, or because code refers to that one of `HELP`.
pub fn roots(g: &G, help: Option<usize>) -> Vec<FnId> {
    if g.target.arch != crate::target::Arch::Wasm32 {
        return vec![];
    }
    let l: &[&str] = match help {
        None if g.target.name == "wasm32-wasip1" => &["__end", "exit"],
        None => &[],
        Some(0 | 5 | 7) if quiet(g) => &[],
        // See the bodies of `OWN`.
        Some(0 | 7) => {
            if g.loud {
                &["__report"]
            } else {
                &["__panic"]
            }
        }
        Some(i) if i >= HELP.len() => &[],
        Some(i) => &HELP[i..=i],
    };
    // Those that multiply call `__trap` themselves, by its name.
    if matches!(help, Some(1 | 2)) {
        let mut both = roots(g, Some(0));
        both.extend(named(g, l));
        return both;
    }
    named(g, l)
}
fn named(g: &G, l: &[&str]) -> Vec<FnId> {
    if l.is_empty() {
        return vec![];
    }
    of_library(g)
        .map(FnId::new)
        .filter(|&f| g.fns[f].has_body() && l.contains(&g.link_name(&g.fns[f])))
        .collect()
}

/// The crate with the runtime.
pub(super) struct Runtime<'g> {
    pub g: &'g G,
    pub fns: Range<usize>,
}

impl Runtime<'_> {
    /// Its fn `name`, if it has one with a body.
    pub fn find(&self, name: &str) -> Option<FnId> {
        let g = self.g;
        self.fns
            .clone()
            .map(FnId::new)
            .find(|&f| g.fns[f].has_body() && g.link_name(&g.fns[f]) == name)
    }
}
