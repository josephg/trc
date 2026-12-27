//! Names that a program imports and no library has. Without a linker nobody would say so before the program starts, and
//! then it does not. What we know of the libraries: `elf::GLIBC` and `elf::FBSD`, the unwinder's fns, the files that
//! `-l` names, and only for what is in none of these the libraries of this machine.
use crate::{
    cg::{Gen, RelocTarget},
    glob::*,
    insts::CodeRef,
    link::{extern_name_places, system_dirs, Batch, FnPlace, Native, Order},
    util::*,
};
use std::collections::HashSet;

/// What is to be done with such a name, by the linker arguments.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Unresolved {
    #[default]
    Error,
    Warning,
    Allowed,
}

/// libgcc_s has them, on FreeBSD too.
const UNWINDER: [&str; 18] = [
    "_Unwind_Backtrace",
    "_Unwind_DeleteException",
    "_Unwind_FindEnclosingFunction",
    "_Unwind_Find_FDE",
    "_Unwind_ForcedUnwind",
    "_Unwind_GetCFA",
    "_Unwind_GetDataRelBase",
    "_Unwind_GetGR",
    "_Unwind_GetIP",
    "_Unwind_GetIPInfo",
    "_Unwind_GetLanguageSpecificData",
    "_Unwind_GetRegionStart",
    "_Unwind_GetTextRelBase",
    "_Unwind_RaiseException",
    "_Unwind_Resume",
    "_Unwind_Resume_or_Rethrow",
    "_Unwind_SetGR",
    "_Unwind_SetIP",
];

/// The C library, and the others that every program of rustc is linked with, but for libgcc_s.
const OF_GLIBC: [&str; 6] = ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1", "libutil.so.1"];
const OF_FREEBSD: [&str; 4] = ["libc.so.7", "libm.so.5", "libthr.so.3", "librt.so.1"];

/// So many callers are told of each name.
const CALLERS: usize = 3;

/// All that the code of the program is found by.
pub struct Code<'a, C> {
    pub cgs: &'a [C],
    pub order: &'a Order,
    pub places: &'a VArr<FnPlace, FnId>,
}

/// Of the names `open` nothing is known so far: says which of them nobody has. A library of the machine that turns out
/// to have one is added to those of the program.
pub fn check<C: Gen>(g: &G, code: &Code<C>, mut open: Vec<&str>, libs: &mut Native) {
    let how = g.orders.link.unresolved;
    open.retain(|n| !UNWINDER.contains(n));
    if how != Unresolved::Allowed && !open.is_empty() {
        look_further(g, code, open, how, libs);
    }
}

#[cold]
fn look_further<C: Gen>(g: &G, code: &Code<C>, mut missing: Vec<&str>, how: Unresolved, libs: &mut Native) {
    for file in &libs.files {
        // One that cannot be read may have them all.
        let Some(has) = std::fs::read(file).ok().and_then(|f| exported(&f)) else {
            return;
        };
        missing.retain(|n| !has.contains(*n));
    }
    let of_system: &[&str] = if g.target.os == "freebsd" {
        &OF_FREEBSD
    } else {
        &OF_GLIBC
    };
    let more: Vec<String> = of_system.iter().map(|x| x.to_string()).chain(libs.dynamic.clone()).collect();
    let mut is_here = false;
    for file in &more {
        if missing.is_empty() {
            return;
        }
        let read = system_dirs(g).iter().find_map(|d| std::fs::read(format!("{d}/{file}")).ok());
        let Some(has) = read.and_then(|f| exported(&f)) else {
            continue;
        };
        is_here |= file == of_system[0];
        let before = missing.len();
        missing.retain(|n| !has.contains(*n));
        // The C library is loaded in any case.
        if missing.len() != before && file != of_system[0] && !libs.dynamic.contains(file) {
            libs.dynamic.push(file.clone());
        }
    }
    if missing.is_empty() {
        return;
    }
    if how == Unresolved::Error && is_here {
        undefined(g, code, &missing);
    }
    let known = if is_here {
        ""
    } else {
        ": whether the system that the program is for has it is not known here"
    };
    for name in missing {
        crate::opts::tell("warning", &format!("undefined symbol: `{name}`{known}"), "");
    }
}

fn undefined<C: Gen>(g: &G, code: &Code<C>, missing: &[&str]) -> ! {
    let places = extern_name_places(g, missing[0]);
    let mut error = CompileError::new(places.declared, format!("undefined symbol: `{}`", missing[0]));
    for name in missing {
        if *name != missing[0] {
            error = error.note(format!("undefined symbol: `{name}`"));
        }
        let targets = extern_name_places(g, name).targets;
        let callers = referrers(g, code, &targets);
        for c in callers.iter().take(CALLERS) {
            error = error.note(format!("`{name}` is referenced by `{c}`"));
        }
        if callers.len() > CALLERS {
            error = error.note(format!("`{name}` is referenced {} more times", callers.len() - CALLERS));
        }
        if targets.is_empty() {
            error = error.note(format!("`{name}` is referenced by a static library"));
        }
    }
    error
        .help(
            "some `extern` functions couldn't be found; some native libraries may need to be installed or have \
            their path specified",
        )
        .raise()
}

/// The fns whose code refers to one of `targets`, in the order in which they are in the program.
fn referrers<C: Gen>(g: &G, code: &Code<C>, targets: &[RelocTarget]) -> Vec<String> {
    let order = code.order;
    // The address of a fn may stand in an object.
    let stands_for = |x: usize| {
        order
            .code_objects
            .iter()
            .find(|c| c.0 as usize == x)
            .map(|c| RelocTarget::Code(c.1))
    };
    let is_wanted = |t: RelocTarget| {
        let t = match t {
            RelocTarget::Address(x) => RelocTarget::Code(x),
            RelocTarget::Object(x) => stands_for(x).unwrap_or(t),
            t => t,
        };
        targets.contains(&t)
    };
    let mut found: Vec<CodeRef> = vec![];
    for (k, b) in order.batches.iter().enumerate() {
        for r in b.relocs(code.cgs).iter().filter(|r| is_wanted(r.refers_to())) {
            let Some(who) = owner(g, code, k, b, r.at) else {
                continue;
            };
            if !found.contains(&who) {
                found.push(who);
            }
        }
    }
    let mut names = crate::symbols::Writer::new(g);
    let named = found.into_iter().map(|f| {
        names.clear();
        names.out.clear();
        names.code(f);
        String::from_utf8_lossy(&names.out).into_owned()
    });
    named.collect()
}

/// The fn or instance that has its code at `at` in batch `k`, which is `b`.
fn owner<C>(g: &G, code: &Code<C>, k: usize, b: &Batch, at: u32) -> Option<CodeRef> {
    if let Some(i) = code.order.batch_of.iter().position(|x| *x as usize == k) {
        return Some(CodeRef::of_instance(i as u32));
    }
    let begins = |f: FnId| {
        let (batch, from) = code.places[f].batch()?;
        (g.fns[f].has_body() && g.fns[f].np == 0 && batch as usize == k && from <= at).then_some((from, f))
    };
    b.fns().filter_map(begins).max_by_key(|x| x.0).map(|x| CodeRef::of_fn(x.1))
}

/// The names that library `file` offers to programs. `None` if it has no table of its sections, by which they are
/// found.
fn exported(file: &[u8]) -> Option<HashSet<String>> {
    const SECTION: usize = 64;
    const SYMBOL: usize = 24;
    const DYNSYM: u64 = 11;
    let number = |at: usize, size: usize| {
        let mut bytes = [0; 8];
        bytes[..size].copy_from_slice(file.get(at..at.checked_add(size)?)?);
        Some(u64::from_le_bytes(bytes))
    };
    if file.get(..6)? != b"\x7fELF\x02\x01" {
        return None;
    }
    let (sections, count) = (number(40, 8)? as usize, number(60, 2)? as usize);
    let section = |i: usize| sections + i * SECTION;
    let symbols = (0..count).map(section).find(|at| number(at + 4, 4) == Some(DYNSYM))?;
    let (from, size) = (number(symbols + 24, 8)? as usize, number(symbols + 32, 8)? as usize);
    let strings = number(section(number(symbols + 40, 4)? as usize) + 24, 8)? as usize;

    let mut names = HashSet::new();
    for at in (from..from + size).step_by(SYMBOL) {
        let (is_local, is_defined) = (number(at + 4, 1)? >> 4 == 0, number(at + 6, 2)? != 0);
        if is_defined && !is_local {
            let name = file.get(strings + number(at, 4)? as usize..)?.split(|c| *c == 0).next()?;
            names.insert(String::from_utf8_lossy(name).into_owned());
        }
    }
    Some(names)
}
