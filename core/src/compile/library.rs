//! The image of a library, for those that will use it.
use crate::{
    cg::Gen,
    drive::Job,
    fx,
    glob::*,
    image::{self, Crate},
    instances::instances,
    link, load, pre,
    report::{report, Errors},
    stdnames::{flat_preludes, names_that_drop},
    subt,
};
use std::sync::{atomic::AtomicUsize, Mutex};

pub(super) fn makes_image(job: &Job) -> bool {
    job.o.lib && (job.trusted() || !(job.o.rlib.is_empty() && job.o.rmeta.is_empty()))
}

/// The image of a library, for those that will use it.
pub(super) fn library<C: Gen + 'static>(g: &G, job: &Job, threads: usize) -> &'static mut [u8] {
    let files = g.files.list();
    // Those of the attributes too: on another image they are given with the text.
    let libs = link::own_libs(g);
    let c = g.crates.get_mut().last_mut().unwrap();
    c.id = crate_id(g, c, &libs, &files);
    if g.is_core() || g.all_of_std() {
        names_that_drop(g);
    }
    if g.all_of_std() {
        flat_preludes(g);
    }
    if g.old.making {
        let errs = pre::make(g, threads, C::new(1 << 28, 1 << 20), |c, from| code_of_library(g, c, from, threads));
        if std::env::var_os("PRE").is_some() {
            eprintln!("{} instances, {} not made:", g.insts.len(), errs.len());
            for e in &errs {
                report(g, e);
            }
        }
    }
    if g.core_tells == crate::opts::CoreTells::Counts {
        eprint!("{}", g.core_tally.told());
    }
    fx::opaque::ends(g);
    let base = job.base.as_ref();
    let mut lib = image::save(g, base, threads, job.trusted() || job.o.repro, job.trusted());
    subt("image");
    if let (true, Some(b)) = (g.all_of_std(), base) {
        lib = image::bundle(lib, b, threads);
    }
    // What opaque types are is forgotten: these bodies are read again.
    *g.reading.lock().unwrap() = Default::default();
    g.lint.forget_bodies();
    g.lates.lock().unwrap().clear();
    lib
}

/// Makes the code of all instances after `from` in `c`, and says which cannot be made.
fn code_of_library<C: Gen>(g: &G, c: C, from: usize, threads: usize) -> (C, Vec<CompileError>) {
    let (l, errs) = (Mutex::new(vec![(0, c)]), Errors::default());
    l.lock().unwrap().extend((1..threads).map(|w| (w, C::new(1 << 28, 1 << 18))));
    instances(g, &l, &g.pbatch, &AtomicUsize::new(from), false, &errs);
    let mut l = l.into_inner().unwrap();
    l.sort_unstable_by_key(|x| x.0);
    let mut l = l.into_iter().map(|x| x.1);
    let mut c = l.next().unwrap();
    // All into one: an image has the code of one worker.
    let by: Vec<[u32; 4]> = std::iter::once([0; 4]).chain(l.map(|x| c.absorb(x))).collect();
    g.pbatch.set_len(g.insts.len());
    for i in from..g.insts.len() {
        let b = g.pbatch.at(i);
        let [at, r, u, p] = by[b.worker as usize - g.old.parts.len()];
        *b = link::Batch {
            worker: g.old.parts.len() as u32,
            start: b.start + at,
            end: b.end + at,
            first_reloc: b.first_reloc + r,
            end_reloc: b.end_reloc + r,
            first_frame: b.first_frame + u,
            end_frame: b.end_frame + u,
            first_site: b.first_site + p,
            end_site: b.end_site + p,
            ..*b
        };
    }
    let errs = std::mem::take(&mut *errs.list());
    (c, errs)
}

/// What tells a crate from others: all that it is made from. Not in which image, or by how many threads.
fn crate_id(g: &G, c: &Crate, libs: &[(String, link::LibKind)], files: &[&load::File]) -> u64 {
    let mut b: Vec<u8> = image::ID.to_le_bytes().to_vec();
    let mut s = |x: &str| {
        b.extend(x.len().to_le_bytes());
        b.extend(x.as_bytes());
    };
    for x in [g.target.name, &c.name, &c.metadata, &c.edition] {
        s(x);
    }
    for x in &c.remap {
        s(&x.0);
        s(&x.1);
    }
    for x in c.cfgs() {
        s(x);
    }
    s(if c.outer { "outer" } else { "" });
    for (n, k) in libs {
        s(n);
        s(&k.number().to_string());
    }
    s("");
    for (n, id) in &c.externs {
        s(n);
        s(&id.to_string());
    }
    // A set of libraries lies where other projects find it: the macros that it asks must be those of this one.
    for (n, p) in &c.procs {
        s(n);
        s(p);
        s(&std::fs::read(p).map_or(0, |b| image::hash(&b)).to_string());
    }
    for f in files {
        s(&f.path);
        s(&image::hash(&g.src[f.s..f.e]).to_string());
    }
    image::hash(&b)
}
