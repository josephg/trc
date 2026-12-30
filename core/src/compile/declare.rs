//! What a crate declares: modules, items, imports and macros.
use super::makes_image;
use crate::{
    collect,
    drive::{test_named, Job},
    glob::*,
    inside, lex, link,
    load::{self, X0},
    mac, memory, project,
    stdnames::lang_items,
    subt,
};
use std::sync::atomic::Ordering::*;

/// What the compiler adds to core.
pub(super) const RUNTIME: &str = concat!(
    include_str!("../lib/intrins.rs"),
    include_str!("../lib/simd.rs"),
    "#[cfg(not(target_family = \"wasm\"))] mod pers_ { use crate::{intrinsics_::imp::*, \
                        prelude::v1::*};\n",
    include_str!("../lib/pers.rs"),
    "}\n"
);

/// What it adds to alloc.
pub(super) const BOXES: &str = include_str!("../lib/boxes.rs");

/// Finds out what the crate declares, from its tokens: modules, items, imports and macros.
pub(super) fn declare(g: &G, job: &Job, chunks: Vec<collect::Chunk>) {
    let o = job.o;
    subt("-");
    if g.syms.macs.load(Relaxed) || project::on() {
        room_for_macros(g);
    }

    g.nsym.put(g.syms.count());
    collect::collect(g, chunks);
    #[cfg(debug_assertions)]
    g.check_places();
    if g.is_core() {
        lang_items(g);
        subt("lang items");
    } else {
        own_lang_items(g);
    }
    // Files that macros name may have added some.
    g.nsym.put(g.syms.count());
    g.files.known.tell(job.assets.clone());
    // In a project there is none: who needs a file in a body reads it then, also when a library is long done.
    g.files.kept.put(makes_image(job) && job.win.no == 0);
    g.assets();
    if !o.rlib.is_empty() {
        link::check_static_libs(g);
    }
    if !o.lib {
        g.has_static.put(link::has_static_libs(g));
    }
    g.nsym.put(g.syms.count());
    g.dfn0.put(FnId::new(g.fns.len()));
    g.direct.put(if g.connect() { FnId::at(u32::MAX) } else { g.base.fns });
    if !inside() && g.crates.iter().any(|c| c.name == "test" && c.metadata == "std") {
        test_named(g);
    }
    subt("imports");
}

/// Macros put tokens where nothing is written, which need more tables; and they may name those of `core`.
fn room_for_macros(g: &G) {
    g.side.tell(g.toks.behind(lex::XMAX));
    if g.lines && g.sources.is_empty() {
        g.sources.tell(Words::over(memory::rows(lex::XMAX - X0 as usize)));
    }
    if !g.mac.core.peek() {
        let p = X0 as usize - mac::PTOKS;
        // The room for them, see `in_prelude`.
        let out = g.toks.room(p, mac::PTOKS);
        let n = mac::lex_prelude(g.src, load::MADE, out, &g.syms);
        mac::prelude(g, p as u32, n as u32);
    }
}

/// Outside of core, `#[lang = ".."]` needs a feature, with which a crate may be what core is for others.
fn own_lang_items(g: &G) {
    let traits = g.own_traits().map(|i| (i.bits(), g.traits[i].lang, g.traits[i].tok));
    let adts = g.own_adts();
    let adts = adts.map(|i| (i.bits(), g.adts[i].lang, g.adts[i].tok));
    for (i, lang, tok) in traits.chain(adts).filter_map(|x| Some((x.0, x.1.get()?, x.2))) {
        if !g.feat(Feature::LangItems) {
            fail(tok, "the attribute `lang` is for the library only");
        }
        let item = &g.lang[lang as usize];
        if item.peek() != 0 {
            fail(tok, "found duplicate lang item");
        }
        item.set(i);
    }
}
