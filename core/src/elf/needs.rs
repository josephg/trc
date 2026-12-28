//! What a program needs from elsewhere: names, the libraries that have them, and code of static ones.
use super::{format::*, system::*, versions::Versions};
use crate::{cg::Gen, glob::*, keys::FnId, link::*, objs::*, undefined, util::VArr};

/// An import that the program has code for, as the library of the system has none: see `Part`.
pub(super) struct Stub {
    /// The import that stands for the fn, and the one that it jumps to.
    pub import: usize,
    pub to: usize,
    /// What comes before the jump.
    pub before: &'static [u8],
}

/// An import is its number in `names` everywhere.
pub(super) struct Needs<'g> {
    pub names: Vec<&'g str>,
    pub numbers: Numbers,
    /// Those that may be missing when the program starts.
    pub weak: Vec<usize>,
    pub versions: Versions<'g>,
    /// The libraries that the loader is to find.
    pub libs: Vec<String>,
    /// The statics from `extern` blocks: (object, import).
    pub statics: Vec<(usize, usize)>,
    /// Those of `Os::vars` and `Os::start`, and `exit`.
    pub vars: Vec<usize>,
    pub start: usize,
    pub exit: usize,
    /// What ends the program when nobody catches a panic.
    pub end: usize,
    pub parts: Vec<Stub>,
    pub panics: Option<Panics>,
    /// The statics of which each thread has a copy.
    pub thread_statics: Vec<usize>,
    pub c_objects: Objects,
}

impl<'g> Needs<'g> {
    pub fn find<C: Gen>(
        g: &'g G,
        os: &Os,
        cgs: &[C],
        fnpos: &VArr<FnPlace, FnId>,
        o: &mut Order,
        code_objects: &[(u32, CodeRef)],
    ) -> Needs<'g> {
        let is_freebsd = g.target.os == "freebsd";
        // From here on `names` only grows.
        let mut externs = externs(g, o, false);
        drop_dead_imports(g, cgs, o, fnpos, code_objects, &mut externs);
        let (mut names, exit, numbers) = imports(g, &externs);
        let end = end_import(g, &mut names, exit);
        let strong = names.len();
        let statics = extern_statics(g, cgs, o, &mut names);
        let mut weak = weak_imports(g, &statics, strong);

        let mut native = native_libs(g, &soname);
        let thread_statics = thread_statics(g, o);
        let c_objects = Objects::load(
            g,
            &native.archives,
            std::mem::take(&mut o.c_files),
            &mut names,
            largest_align(g, &thread_statics),
            &|n| version(os.libs, n).is_some(),
        );

        let vars: Vec<usize> = os.vars.iter().map(|n| number_in(&mut names, n)).collect();
        let start = number_in(&mut names, os.start);
        let panics = Panics::new(g, cgs, o, &mut names);

        let mut parts = vec![];
        for import in 0..names.len() {
            if let Some(p) = os.parts.iter().find(|p| p.0 == names[import]) {
                parts.push(Stub { import, to: number_in(&mut names, p.1), before: p.2 });
            }
        }

        // Where the unwinder is, for a program that names it itself. Else it is opened when something panics.
        if names.iter().any(|n| n.starts_with("_Unwind_")) && !native.dynamic.iter().any(|l| l == "libgcc_s.so.1") {
            native.dynamic.push("libgcc_s.so.1".into());
        }
        if is_freebsd {
            libraries_for_freebsd(os, &names, &mut native.dynamic);
        }
        weak.extend((0..names.len()).filter(|i| names[*i].ends_with('@')));
        let versions = Versions::new(os, &mut names, &weak);
        // A name without a version that nobody else has, either.
        let is_there = |n: &str| {
            os.vars.contains(&n) || os.parts.iter().any(|p| p.0 == n) || is_freebsd && more_of_freebsd(n).is_some()
        };
        let is_open = |i: &usize| {
            versions.of[*i].is_none() && !weak.contains(i) && !c_objects.local.contains_key(i) && !is_there(names[*i])
        };
        let open: Vec<&str> = (0..names.len()).filter(is_open).map(|i| names[i]).collect();
        if !open.is_empty() {
            let whole = undefined::Code { cgs, order: o, places: fnpos };
            undefined::check(g, &whole, open, &mut native);
        }
        Needs {
            names,
            numbers,
            weak,
            versions,
            libs: native.dynamic,
            statics,
            vars,
            start,
            exit,
            end,
            parts,
            panics,
            thread_statics,
            c_objects,
        }
    }
}

/// The name by which a library `file` wants to be loaded (`DT_SONAME`): empty if it has none, `None` if it is no
/// library for x86-64.
fn soname(file: &[u8]) -> Option<String> {
    let word = |at: usize| Some(u64::from_le_bytes(file.get(at..at + 8)?.try_into().unwrap()) as usize);
    if file.get(..6)? != b"\x7fELF\x02\x01" || file.get(18..20)? != EM_X86_64.to_le_bytes() {
        return None;
    }

    struct Segment {
        kind: u32,
        offset: usize,
        address: usize,
        size: usize,
    }
    let (first, count) = (word(32)?, word(56)? & 0xffff);
    let segments: Vec<Segment> = (0..count)
        .map(|i| {
            let at = first + i * PROGRAM_HEADER;
            Some(Segment {
                kind: word(at)? as u32,
                offset: word(at + 8)?,
                address: word(at + 16)?,
                size: word(at + 32)?,
            })
        })
        .collect::<Option<_>>()?;

    let dynamic = segments.iter().find(|s| s.kind == pt::DYNAMIC)?;
    let entry = |what: u64| {
        let mut entries = (0..dynamic.size / 16).map(|i| dynamic.offset + i * 16);
        entries.find(|at| word(*at) == Some(what as usize)).and_then(|at| word(at + 8))
    };
    let Some(name) = entry(dt::SONAME) else {
        return Some(String::new());
    };

    // The table of strings is given by its address: which part of the file is loaded there?
    let strings = entry(dt::STRTAB)?;
    let loaded = |s: &&Segment| s.kind == pt::LOAD && (s.address..s.address + s.size).contains(&strings);
    let from = segments.iter().find(loaded)?;
    let name = file
        .get(strings - from.address + from.offset + name..)?
        .split(|c| *c == 0)
        .next()?;
    Some(String::from_utf8_lossy(name).into())
}
