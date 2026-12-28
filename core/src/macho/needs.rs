//! What a program needs from elsewhere: names, the libraries that have them, and code of static ones.
use super::commands::lc;
use crate::{cg::Gen, glob::*, keys::FnId, link::*, objs::*, undefined, util::VArr};

/// An import is its number in `names` everywhere.
pub(super) struct Needs<'g> {
    pub names: Vec<&'g str>,
    pub numbers: Numbers,
    /// Those that may be missing when the program starts.
    pub weak: Vec<usize>,
    /// The libraries that the loader is to find.
    pub libs: Vec<String>,
    /// The statics from `extern` blocks: (object, import).
    pub statics: Vec<(usize, usize)>,
    /// What ends the program when nobody catches a panic.
    pub end: usize,
    /// What descriptors of thread statics name. The loader puts another fn there, which finds the copy of a thread.
    pub bootstrap: Option<usize>,
    pub panics: Option<Panics>,
    /// The statics of which each thread has a copy.
    pub thread_statics: Vec<usize>,
    pub c_objects: Objects,
}

impl<'g> Needs<'g> {
    pub fn find<C: Gen>(
        g: &'g G,
        cgs: &[C],
        fnpos: &VArr<FnPlace, FnId>,
        o: &mut Order,
        code_objects: &[(u32, CodeRef)],
    ) -> Needs<'g> {
        // From here on `names` only grows.
        let mut externs = externs(g, o, false);
        drop_dead_imports(g, cgs, o, fnpos, code_objects, &mut externs);
        let (mut names, exit, numbers) = imports(g, &externs);
        let end = end_import(g, &mut names, exit);
        let strong = names.len();
        let statics = extern_statics(g, cgs, o, &mut names);
        let weak = weak_imports(g, &statics, strong);
        let thread_statics = thread_statics(g, o);
        let bootstrap = (!thread_statics.is_empty()).then(|| {
            names.push("_tlv_bootstrap");
            names.len() - 1
        });
        let panics = Panics::new(g, cgs, o, &mut names);
        let mut native = native_libs(g, &install_name);
        let of_rust = names.len();
        let c_objects = Objects::load(
            g,
            &native.archives,
            std::mem::take(&mut o.c_files),
            &mut names,
            largest_align(g, &thread_statics),
            &|_| true,
        );

        // Only the loader could tell of a name whether it is there, so few are asked for.
        let unsure_fns = externs.iter().filter(|f| !fn_exists(g, **f)).map(|f| numbers.of(*f));
        let unsure_statics = {
            let cells = g.cells_here().lock().unwrap();
            let is_unsure = |object: usize| cells.iter().any(|x| x.0 as usize == object && !static_exists(g, x.1));
            statics.iter().filter(|x| is_unsure(x.0)).map(|x| x.1).collect::<Vec<_>>()
        };
        let unsure_of_c = (of_rust..names.len()).filter(|i| !is_common(names[*i]));
        let is_open = |i: &usize| !weak.contains(i) && !c_objects.local.contains_key(i) && !names[*i].contains('@');
        let mut open: Vec<&str> = vec![];
        for i in unsure_fns.chain(unsure_statics).chain(unsure_of_c).filter(is_open) {
            number_in(&mut open, names[i]);
        }
        if !open.is_empty() {
            let whole = undefined::Code { cgs, order: o, places: fnpos };
            undefined::check(g, &whole, open, &mut native);
        }
        Needs {
            names,
            numbers,
            weak,
            libs: native.dynamic,
            statics,
            end,
            bootstrap,
            panics,
            thread_statics,
            c_objects,
        }
    }
}

/// The install name of a library: of all its architectures, which have the same.
fn install_name(file: &[u8]) -> Option<String> {
    let number = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().unwrap()));
    // Several files in one, whose header is big-endian.
    if number(0)? == 0xcafe_babe_u32.swap_bytes() {
        let first = number(16)?.swap_bytes() as usize;
        return file.get(first..).filter(|_| first != 0).and_then(install_name);
    }
    if number(0)? != 0xfeed_facf {
        return None;
    }
    let mut at = 32;
    for _ in 0..number(16)? {
        let size = number(at + 4)? as usize;
        if number(at)? == lc::ID_DYLIB {
            let name = file.get(at + number(at + 8)? as usize..at + size)?;
            return Some(String::from_utf8_lossy(name.split(|c| *c == 0).next()?).into());
        }
        at += size;
    }
    None
}
