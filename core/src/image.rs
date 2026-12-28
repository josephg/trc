//! Compiled libraries. Design: docs/design/crates.md, "Images".
//!  An image is what a compilation has in memory once the signatures of a crate are known, that is, tables, text and
//! tokens, as a file. Whoever uses the crate maps it to the same places of its own tables and goes on behind: numbers
//! and positions stay, and what is not looked at is not read. Bodies are tokens; those that are needed are compiled
//! with the program (`instances`). Hash tables stay as they are and are asked when those of the program know nothing.
//! An image holds one crate and names the image it stands on, by path and the sum of its content, and so on down to our
//! core; of these it has only what its crate changed there. So a compilation stands on a row of images: if its
//! dependencies are in several rows, `stand` makes one that has them all, from the text that is in the others.
use crate::plain::{bytes, bytes_of, list, read, Plain};
use crate::zeroed::{gaps, Zeroed};
use crate::{
    glob::*,
    ir::{op, Inst},
    lex::{s, Syms},
    load::{File, Libs, PAD, X0},
    mac::{self, MDef},
    memory::{map_shared, reserve, Stretch, PAGE},
    par,
    shared::One,
    target::{self, Target},
    util::*,
};
use std::{
    collections::HashMap,
    sync::atomic::{AtomicU64, Ordering::*},
    sync::{Arc, Mutex},
};

/// Which compiler this is.
pub const ID: u64 = {
    let s = env!("DERUST_ID").as_bytes();
    let (mut v, mut i) = (0u64, 0);
    while i < s.len() {
        v = v * 10 + (s[i] - b'0') as u64;
        i += 1;
    }
    v ^ if cfg!(target_os = "macos") {
        0
    } else if cfg!(target_os = "linux") {
        1
    } else {
        2
    }
};
pub const MAGIC: u64 = u64::from_le_bytes(*b"derust 1");
/// Sections start at multiples of this in the file and in memory: no page is larger on the machines at hand.
const ALIGN: usize = 1 << 14;
/// Below this, copying is cheaper than a mapping of its own.
const SMALL: usize = 32 << 10;
/// The sum of a file is one over those of pieces of this size.
const CHUNK: usize = 1 << 20;
/// Longest text of the names in `Info`: more is damage.
const LONG: usize = 1 << 24;

/// Lengths of the tables, and of the source, when the crate being compiled begins: what is below belongs to the
/// compiler or to crates it depends on.
#[derive(Clone, Copy, Default)]
pub struct Base {
    pub fns: FnId,
    pub consts: ConstId,
    pub adts: AdtId,
    pub aliases: AliasId,
    pub traits: TraitId,
    pub timpls: TImplId,
    pub impls: u32,
    pub tys: u32,
    pub atys: ATyId,
    pub bounds: u32,
    pub macs: u32,
    pub objs: u32,
    pub insts: u32,
    pub clos: CloId,
    pub kinsts: u32,
    // its first token, and that of its expansions
    pub tok: u32,
    pub xtok: u32,
    pub dr: bool,
}
/// A crate, as a compilation knows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Crate {
    pub id: u64,
    pub name: String,
    pub metadata: String,
    pub edition: String,
    // one behind the other, each with a 0 after it
    pub cfgs: &'static str,
    // `Opts::outer`
    pub outer: bool,
    // `Opts::remap`
    pub remap: Vec<(String, String)>,
    // (name, id)
    pub externs: Vec<(String, u64)>,
    pub root: u32,
    // symbol of `$crate`, or 0
    pub dollar: u32,
    pub tok: u32,
    pub xtok: u32,
    // other libraries it links, see `link::own_libs`
    pub libs: Vec<(String, u64)>,
    // crates of macros: name, file
    pub procs: Vec<(String, String)>,
    // see `pm::vars`
    pub vars: String,
    // see `mac::FEATS`; known when its image is made
    pub feats: u64,
    // the names of all its features
    pub named: &'static str,
    // `#![recursion_limit]`, also then
    pub limit: u32,
    // `t::params`
    pub params: u32,
}
impl Crate {
    pub fn cfgs(&self) -> std::str::SplitTerminator<'static, char> {
        self.cfgs.split_terminator('\0')
    }
    pub fn has(&self, cfg: &str) -> bool {
        self.cfgs().any(|x| x == cfg)
    }
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Sec {
    region: u32,
    _pad: u32,
    at: u64,
    off: u64,
    len: u64,
}
#[derive(Clone, Copy)]
#[repr(C)]
struct Head {
    magic: u64,
    compiler: u64,
    target: u64,
    size: u64,
    // of the images behind it in the file, see `bundle`
    tail: u64,
    // of all behind the head
    sum: u64,
    // where `Info` and the list of sections are
    info: (u64, u64),
    secs: (u64, u64),
    symtab: (u64, u64),
    keys: (u64, u64),
    names: (u64, u64),
    types: (u64, u64),
    parts: [u64; 16],
    // see pre.rs: its parts, then the tables of instances and of values of constants with parameters
    pre: [(u64, u64); 27],
    iparts: [u64; 16],
    // `G::report`
    report: u64,
    // `G::uws`
    unwind_fns: [u64; 4],
    patches: (u64, u64),
    // number in the row
    nth: u64,
    // that of the last one, up to this, which is whole: its sections, names and types are also those of all below it
    whole: u64,
    // how many below it, up to `whole`, of whose tables it has the sections as well
    covers: u64,
    // numbers of modules, traits and types
    bound: [u64; 3],
    // the first symbol of `keys`
    key0: u64,
    nsym: u64,
    text: u64,
    toks: u64,
    mactext: u64,
    xnext: u64,
    // `Syms::raws`
    raws: u64,
    flags: u64,
    // of the head up to here
    hsum: u64,
    mtime: u64,
}
crate::plain! {
    Head {
        magic compiler target size tail sum info secs symtab keys names types parts pre iparts report unwind_fns patches nth whole covers bound key0 nsym text toks mactext xnext raws flags hsum mtime
    }
    Sec { region _pad at off len }
}
const HEAD_LEN: usize = std::mem::size_of::<Head>();
/// Of the crate alone, but for `lang`.
struct Info {
    // path, or nothing for our core, and `Head::sum`
    below: Option<(String, u64)>,
    krate: Crate,
    // see `load::Lib`
    files: crate::load::Lib,
    log: &'static [(u32, u32)],
    // see `Shared::made`, two for each
    made: &'static [(u32, u32)],
    exports: &'static [(u32, u32)],
    early: &'static [(u32, u32)],
    // `Shared::renamed`
    renamed: &'static [(u32, u32)],
    // our core and how many modules it has, its prelude, `G::lang`
    lang: Vec<u32>,
    ctors: &'static [(u32, u32)],
    // `G::kdefs`
    kdefs: &'static [(u32, u32)],
    // `G::oimpls` of this crate, with 0
    oimpls: &'static [(u32, u32)],
    // `G::binders` of this crate, two for each; the library has none
    binders: &'static [(u32, u32)],
    // `Old::leads`
    leads: &'static [(u32, u32)],
    // `Old::decls` and `named`
    decls: &'static [(u32, u32)],
    named: &'static [(u32, u32)],
}

/// Eight bytes at a time, four sums side by side.
pub fn hash(t: &[u8]) -> u64 {
    let mut h = [0x243f_6a88_85a3_08d3u64, 0x1319_8a2e_0370_7344, 0xa409_3822_299f_31d0, 0x082e_fa98_ec4e_6c89];
    let w = |c: &[u8]| u64::from_le_bytes(c.try_into().unwrap());
    let mut l = t.chunks_exact(32);
    for c in &mut l {
        for i in 0..4 {
            h[i] = mix(h[i] ^ w(&c[i * 8..i * 8 + 8]), 0x9E37_79B9_7F4A_7C15);
        }
    }
    let mut last = [0u8; 32];
    last[..l.remainder().len()].copy_from_slice(l.remainder());
    for i in 0..4 {
        h[i] = mix(h[i] ^ w(&last[i * 8..i * 8 + 8]), 0xa076_1d64_78bd_642f);
    }
    h.iter()
        .fold(t.len() as u64, |a, b| mix(a ^ b, 0xe703_7ed1_a0b4_28db).rotate_left(23))
}
/// Of a file, whose head is still empty or taken as such.
fn whole_sum(f: &[u8]) -> u64 {
    let mut first = f[..CHUNK.min(f.len())].to_vec();
    first[..HEAD_LEN].fill(0);
    let l: Vec<u64> = f
        .chunks(CHUNK)
        .enumerate()
        .map(|(i, c)| hash(if i == 0 { &first } else { c }))
        .collect();
    hash(bytes(&l))
}
/// Hash of a symbol's key. Not that of `Syms`: this table is dense.
#[inline]
fn spread(key: u64) -> u64 {
    let h = key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ h >> 29
}

#[derive(Default)]
struct Out(Vec<u8>);
impl Out {
    fn n(&mut self, x: u64) {
        self.0.extend(x.to_le_bytes());
    }
    fn s(&mut self, x: &str) {
        self.n(x.len() as u64);
        self.0.extend(x.as_bytes());
    }
    /// To be used where it lies.
    fn raw<T: Plain>(&mut self, l: &[T]) {
        self.0.resize(self.0.len().next_multiple_of(8), 0);
        self.n(l.len() as u64);
        self.0.extend(bytes(l));
    }
    fn l<T>(&mut self, l: &[T], f: impl Fn(&mut Out, &T)) {
        self.n(l.len() as u64);
        for x in l {
            f(self, x);
        }
    }
}
struct In(&'static [u8]);
impl In {
    fn n(&mut self) -> Option<u64> {
        let (a, b) = self.0.split_at_checked(8)?;
        self.0 = b;
        Some(u64::from_le_bytes(a.try_into().unwrap()))
    }
    fn str(&mut self) -> Option<&'static str> {
        let n = self.n()? as usize;
        if n > LONG {
            return None;
        }
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        std::str::from_utf8(a).ok()
    }
    fn s(&mut self) -> Option<String> {
        self.str().map(String::from)
    }
    fn raw<T: Plain>(&mut self) -> Option<&'static [T]> {
        self.0 = self.0.get(self.0.as_ptr().align_offset(8)..)?;
        let n = (self.n()? as usize).checked_mul(std::mem::size_of::<T>())?;
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(list(a))
    }
    fn l<T>(&mut self, f: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = self.n()? as usize;
        if n > self.0.len() {
            return None;
        }
        (0..n).map(|_| f(self)).collect()
    }
}
impl Info {
    fn pack(&self) -> Vec<u8> {
        let mut o = Out::default();
        o.l(self.below.as_slice(), |o, x| {
            o.s(&x.0);
            o.n(x.1);
        });
        o.l(std::slice::from_ref(&self.krate), |o, c| {
            o.n(c.id);
            o.s(&c.name);
            o.s(&c.metadata);
            o.s(&c.edition);
            o.s(c.cfgs);
            o.n(c.outer as u64);
            o.l(&c.remap, |o, x| {
                o.s(&x.0);
                o.s(&x.1);
            });
            o.l(&c.externs, |o, x| {
                o.s(&x.0);
                o.n(x.1);
            });
            for x in [c.root, c.dollar, c.tok, c.xtok] {
                o.n(x as u64);
            }
            o.l(&c.libs, |o, x| {
                o.s(&x.0);
                o.n(x.1);
            });
            o.l(&c.procs, |o, x| {
                o.s(&x.0);
                o.s(&x.1);
            });
            o.s(&c.vars);
            o.n(c.feats);
            o.n(c.limit as u64);
            o.n(c.params as u64);
            o.s(c.named);
        });
        o.raw(self.files.paths);
        o.raw(self.files.files);
        o.raw(self.files.cuts);
        o.l(&self.lang, |o, x| o.n(*x as u64));
        for l in [
            self.log,
            self.made,
            self.exports,
            self.early,
            self.renamed,
            self.ctors,
            self.decls,
            self.named,
            self.leads,
            self.kdefs,
            self.oimpls,
            self.binders,
        ] {
            o.raw(l);
        }
        o.0
    }
    fn unpack(b: &'static [u8]) -> Option<Info> {
        let mut i = In(b);
        let below = i.l(|i| Some((i.s()?, i.n()?)))?.pop();
        let krate = i
            .l(|i| {
                Some(Crate {
                    id: i.n()?,
                    name: i.s()?,
                    metadata: i.s()?,
                    edition: i.s()?,
                    cfgs: i.str()?,
                    outer: i.n()? != 0,
                    remap: i.l(|i| Some((i.s()?, i.s()?)))?,
                    externs: i.l(|i| Some((i.s()?, i.n()?)))?,
                    root: i.n()? as u32,
                    dollar: i.n()? as u32,
                    tok: i.n()? as u32,
                    xtok: i.n()? as u32,
                    libs: i.l(|i| Some((i.s()?, i.n()?)))?,
                    procs: i.l(|i| Some((i.s()?, i.s()?)))?,
                    vars: i.s()?,
                    feats: i.n()?,
                    limit: i.n()? as u32,
                    params: i.n()? as u32,
                    named: i.str()?,
                })
            })?
            .pop()?;
        if krate.params > 64 {
            t::one_more(krate.params - 1);
        }
        let files = crate::load::Lib { paths: i.raw()?, files: i.raw()?, cuts: i.raw()? };
        let lang = i.l(|i| i.n().map(|x| x as u32)).filter(|l| l.len() == 3 + LANGS.len())?;
        let mut pairs = || i.raw();
        Some(Info {
            below,
            krate,
            files,
            log: pairs()?,
            made: pairs()?,
            exports: pairs()?,
            early: pairs()?,
            renamed: pairs()?,
            ctors: pairs()?,
            decls: pairs()?,
            named: pairs()?,
            leads: pairs()?,
            kdefs: pairs()?,
            oimpls: pairs()?,
            binders: pairs()?,
            lang,
        })
    }
}

/// An image that is open.
pub struct Image {
    pub path: String,
    /// Not of those that are bundled, whose tables another one has.
    file: Option<std::fs::File>,
    map: &'static [u8],
    head: Head,
    info: Info,
    below: Option<Arc<Image>>,
    /// Where the sections with its text are: the file and `Head::secs`, of itself or of the one it is bundled with.
    texts: (&'static [u8], (u64, u64)),
}
/// The symbols of an image: the first number, their keys, and a table (see `symbol`).
pub type OldSyms = (u32, &'static [u64], &'static [u64]);
/// Where the crate to be compiled may put its text and tokens.
#[derive(Clone, Copy, Default)]
pub struct Free {
    pub text: usize,
    pub toks: usize,
}

static ZEROS: [u8; ALIGN] = [0; ALIGN];
/// The tables, in the order of the regions, with how much of each is stored.
fn tables(g: &G, nsym: usize) -> Vec<Stretch> {
    each_table(g, nsym, false)
}
/// All the room that they have, in the same order.
fn rooms(g: &G) -> Vec<Stretch> {
    each_table(g, 0, true)
}
/// The first `n` rows with zeros between their fields, where whatever was in memory before is: the image would else be
/// another one each time. No other thread may read them now.
fn cleared<T: Zeroed, K: crate::keys::Key>(v: &VArr<T, K>, n: usize) -> Stretch {
    let (rows, gaps) = (v.memory(n), gaps::<T>());
    if !gaps.is_empty() {
        for row in 0..n {
            for &(at, len) in &gaps {
                let at = FRONT + row * size_of::<T>() + at;
                // Those of an image are 0, and stay in its file.
                if rows.part(at, len).iter().any(|b| *b != 0) {
                    rows.clear(at, len);
                }
            }
        }
    }
    rows
}
fn each_table(g: &G, nsym: usize, all: bool) -> Vec<Stretch> {
    macro_rules! t {
        ($v:expr, $n:expr) => {
            if all {
                $v.memory($v.cap())
            } else {
                cleared(&$v, $n)
            }
        };
    }
    let nt = g.tys.len();
    // Those of a crate without code are of no use to others.
    let old = |n: usize, base: u32| if g.old.making { n } else { base as usize };
    vec![
        t!(g.modules, g.modules.len()),
        t!(g.globs, g.globs.len()),
        t!(g.adts, g.adts.len()),
        t!(g.variants, g.variants.len()),
        t!(g.fields, g.fields.len()),
        t!(g.fns, g.fns.len()),
        t!(g.consts, g.consts.len()),
        t!(g.aliases, g.aliases.len()),
        t!(g.traits, g.traits.len()),
        t!(g.atys, g.atys.len()),
        t!(g.titems, g.titems.len()),
        t!(g.timpls, g.timpls.len()),
        t!(g.iitems, g.iitems.len()),
        t!(g.bounds, g.bounds.len()),
        t!(g.cands, g.cands.len()),
        if all {
            g.tys.memory(g.tys.cap())
        } else {
            g.clean_types(nt)
        },
        t!(g.tylist, g.tylist.len()),
        t!(g.natures, nt),
        t!(g.lay, nt),
        t!(g.found, nt),
        t!(g.offs, g.offs.len()),
        t!(g.lxi, nt),
        t!(g.lxs, g.lxs.len()),
        t!(g.shapes, g.shapes.len()),
        t!(g.clos, g.clos.len()),
        t!(g.mac.defs, g.mac.defs.len()),
        t!(g.mac.scopes, g.mac.scopes.len()),
        t!(g.tsym, nsym),
        t!(g.patsym, nsym),
        t!(g.syms.names, nsym),
        t!(g.mac.paths, nsym),
        t!(g.insts, old(g.insts.len(), g.base.insts)),
        t!(g.pbatch, old(g.pbatch.len(), g.base.insts)),
        t!(g.kinsts, old(g.kinsts.len(), g.base.kinsts)),
        t!(g.lib_impls, g.lib_impls.len()),
        t!(g.impl_links, g.timpls.len()),
        t!(g.item_links, g.titems.len()),
        t!(g.states, g.states.len()),
    ]
}
const NAMES: [&str; 42] = [
    "modules",
    "globs",
    "adts",
    "variants",
    "fields",
    "fns",
    "consts",
    "aliases",
    "traits",
    "atys",
    "titems",
    "timpls",
    "iitems",
    "bounds",
    "cands",
    "tys",
    "tylist",
    "natures",
    "lay",
    "found",
    "offs",
    "lxi",
    "lxs",
    "shapes",
    "clos",
    "macros",
    "scopes",
    "tsym",
    "patsym",
    "syms",
    "paths",
    "insts",
    "pbatch",
    "kinsts",
    "impls",
    "impl links",
    "item links",
    "states",
    "text",
    "tokens",
    "side",
    "natures",
];
/// Behind the tables: text, tokens, their side words, `Syms::blocks`.
const TEXT: usize = 38;
/// `Syms::names`, which the lexer adds to, and `G::patsym`, whose marks it reads.
const SYMS: usize = 29;
const MARKS: usize = 28;
/// `Syms::blocks`.
const BLOCKS: usize = TEXT + 3;
/// The regions that the lexer needs, which may run while the others are put in place. It reads the text of names too,
/// and makes some behind it. The last page of `BLOCKS` has the first ones of the program, which it writes.
fn for_lexer(r: usize) -> bool {
    matches!(r, SYMS | MARKS | TEXT | BLOCKS)
}
/// Unused memory between two parts of a region that is not worth a mapping more: it is all zero.
const NEAR: usize = 256 << 10;
/// The parts of a region that are used, in whole pages.
fn pages(l: impl Iterator<Item = (usize, usize)>) -> Vec<(usize, usize)> {
    let mut l: Vec<(usize, usize)> = l
        .filter(|x| x.0 < x.1)
        .map(|(s, e)| (s & !(ALIGN - 1), e.next_multiple_of(ALIGN)))
        .collect();
    l.sort_unstable();
    let mut out: Vec<(usize, usize)> = vec![];
    for (s, e) in l {
        match out.last_mut() {
            Some(x) if s <= x.1 + NEAR => x.1 = x.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

/// What the opaque types of this crate are is found again where it is needed, as is what this crate found of others:
/// the closures in there have other numbers then.
fn forget_opaques(g: &G) {
    let b = &*g.base;
    let mut below = false;
    for i in ATyId::at(0).run(g.atys.len() as u32) {
        let Some(hidden) = g.atys[i].hid.get().filter(|_| g.opaque(i)) else {
            continue;
        };
        let own = i >= b.atys;
        if own && g.told_by_const(i) || !own && hidden.base().bits() < b.tys {
            continue;
        }
        g.atys[i].hid.set(None);
        below |= !own;
    }
    // Where `reveal` keeps what it found.
    for t in (if below { 0 } else { b.tys }..g.tys.len() as u32).map(Ty::at) {
        if let Some(Tk::Proj(it, _)) = g.itself(t) {
            if g.opaque(it) && g.atys[it].hid.get().is_none() {
                g.found.row(t).put(0);
            }
        }
    }
}
/// The impls of this crate for an opaque type.
fn opaque_impls(g: &G) -> Vec<(u32, u32)> {
    if !g.aliased.load(std::sync::atomic::Ordering::Relaxed) {
        return vec![];
    }
    let is_opaque = |i: &TImplId| {
        let x = &g.timpls[*i];
        g.hasj(x.args) && matches!(g.kind(g.trargs(x.tr, &x.args)[0]), Tk::Proj(it, _) if g.opaque(it))
    };
    g.own_timpls().filter(is_opaque).map(|i| (i.bits(), 0)).collect()
}
/// Makes the crate just read into what others see of it: its constants, but for numbers, get their value where they are
/// used, and what is visible in all of it is private.
fn close(g: &G) {
    let b = &*g.base;
    // In a project nothing is read or computed again: numbers of closures and values of constants stay.
    if g.win.no != 0 {
        return;
    }
    // For consts with closures: numbers of these are not used again.
    for i in CloId::at(0).run(g.clos.len() as u32) {
        let kept = &g.clos[i].kept;
        if kept.get().is_some() {
            kept.forget();
        }
    }
    if !g.old.making {
        forget_opaques(g);
    }
    // Also those of other crates, which this one may have asked for. What has an object in an image is as it was there;
    // with code, so are all.
    let old = |o: u32| o != 0 && o < b.objs;
    if !g.old.making {
        for i in 0..b.kinsts as usize {
            let obj = &g.kinsts[i].obj;
            if obj.get() >= b.objs {
                obj.set(0);
            }
        }
    }
    for i in (0..g.consts.len()).map(ConstId::new) {
        let c = &g.consts[i];
        if c.np == 0 && (g.old.making || i < b.consts && old(c.obj.peek())) {
            continue;
        }
        if (c.state.get() != ValueIs::Unknown || c.obj.peek() != 0)
            && (c.np != 0 || !c.scalar.peek() || c.kind.is_static())
        {
            c.state.set(ValueIs::Unknown);
            c.obj.set(0);
        }
    }
    // `const { .. }` and promoted operands come back only when the body around them is read again.
    let forgotten = |i: &Inst| {
        i.op == op::ACADDR
            && (b.consts.row()..g.consts.len()).contains(&(i.a as usize))
            && matches!(g.consts[ConstId::at(i.a)].name, s::UNDERSCORE | s::REF)
    };
    // Nor do closures, see above: a body that has some names them by their numbers.
    let with_closures: std::collections::HashSet<CallableBits> = (b.clos.row()..g.clos.len())
        .filter_map(|i| g.clos[CloId::new(i)].within.peek().as_fn())
        .map(CallableBits::from)
        .collect();
    g.cbodies
        .lock()
        .unwrap()
        .retain(|(f, _), k| !with_closures.contains(f) && !k.insts.iter().any(forgotten));
    let hides = |t: Ty| {
        if t == Ty::NONE || !t.base().is_row() {
            false
        } else {
            g.nature(t.base()).has_any(Nature::HIDDEN)
        }
    };
    for t in (b.tys..g.tys.len() as u32).map(Ty::at) {
        let list = |a: List| g.list(a).iter().any(|t| hides(*t));
        let adt = |a: AdtId| g.adts[a].vis != 0;
        let h = match g.tys[t] {
            Tk::Struct(a) | Tk::Enum(a) => adt(a),
            Tk::App(a, s) => adt(a) || list(s),
            Tk::Tuple(s) => list(s),
            Tk::Array(e, n) => hides(e) || n.ty().is_some_and(hides),
            Tk::Slice(e)
            | Tk::Ptr(e)
            | Tk::FnPtr(e, _)
            | Tk::Proj(_, e)
            | Tk::FnDef(_, e)
            | Tk::Closure(_, e)
            | Tk::Dyn(_, e, _) => hides(e),
            _ => false,
        };
        let forgotten = Nature::HIDDEN.and(Nature::ASKED).and(Nature::IS_COPY).and(Nature::IS_CLONE);
        g.set_nature(t, g.nature(t).without(forgotten).and(Nature::HIDDEN.when(h)));
    }
    for i in b.fns.run((g.fns.len() - b.fns.row()) as u32) {
        let f = g.fns.at(i);
        if !f.home.is_impl() && g.list(f.params).iter().chain([&f.ret]).any(|t| hides(*t)) {
            f.vis |= LEAK;
        }
    }
    for a in g.own_adts() {
        let a = g.adts[a];
        for f in a.f0..a.f0 + a.nf {
            let f = g.fields.at(f as usize);
            if hides(f.ty) {
                f.vis |= LEAK;
            }
        }
    }
}
/// PROTOTYPE, see train.rs: what `save` and `load` do with the lists of a crate, without a file.
pub fn leave(g: &G, id: u64) {
    close(g);
    for i in g.mac.defs.len()..g.mac.list.len() {
        let mut d = g.mac.list.row(i).get().unwrap().def();
        d.items |= g.mac.makes(d.name);
        d.path = d.open != 0 && g.tok(d.open - 2) == crate::lex::kw(crate::lex::s::MACRO);
        g.mac.defs.push(d);
    }
    g.lib_impls.extend(g.impls.slice(0, g.impls.len()));
    let own = |q: u32| g.mine(q);
    let (opaque, binders) = (opaque_impls(g), own_binders(g));
    g.oimpls.lock().unwrap().extend(opaque.iter().map(|x| TImplId::at(x.0)));
    {
        let mut l = g.binders.lock().unwrap();
        l.retain(|x| !own(x.1));
        l.extend(
            binders
                .chunks(2)
                .map(|x| (Bound { tr: Asks::of_bits(x[0].0), args: Ty::of_bits(x[0].1) }, x[1].0)),
        );
    }
    let log: &'static [(u32, u32)] = g.mac.log.iter().filter(|x| own(x.0)).copied().collect::<Vec<_>>().leak();
    g.mac.logs.get_mut().push(log.split_at(log.partition_point(|x| x.0 < X0)));
    let (mut files, mut cuts, mut paths): (Vec<(&'static File, [u64; 4])>, Vec<[u64; 5]>, String) = Default::default();
    let mut nth: HashMap<usize, usize> = HashMap::new();
    for c in g.files.own() {
        let i = *nth.entry(c.file as *const File as usize).or_insert_with(|| {
            let f = c.file;
            files.push((
                f,
                [(paths.len() as u64) << 32 | f.path.len() as u64, f.s as u64, f.e as u64, f.rank.load(Relaxed) as u64],
            ));
            paths += f.path;
            files.len() - 1
        });
        cuts.push([c.s as u64, c.e as u64, c.base as u64, c.n as u64, i as u64]);
    }
    if !cuts.is_empty() {
        g.files.old.get_mut().push(One::new(Libs::new(crate::load::Lib {
            paths: paths.leak().as_bytes(),
            files: files.into_iter().map(|f| f.1).collect::<Vec<_>>().leak(),
            cuts: cuts.leak(),
        })));
    }
    let libs = crate::link::own_libs(g);
    let named = g
        .mac
        .named
        .lock()
        .unwrap()
        .iter()
        .map(|n| g.name(*n))
        .collect::<Vec<_>>()
        .join("\n");
    let c = g.crates.get_mut().last_mut().unwrap();
    c.id = id;
    c.libs = libs;
    c.feats = g.mac.feats.load(Relaxed);
    c.limit = g.mac.limit.load(Relaxed);
    c.params = t::params();
    c.named = named.leak();
}
/// The same as `G::externs`.
pub fn externs(g: &G) -> bool {
    g.externs()
}
/// Clears what the new types do not use of their words.
fn plain(g: &G) {
    const { assert!(std::mem::size_of::<Tk>() == 16) };
    let all = g.tys.memory(g.tys.len());
    for i in g.base.tys as usize..g.tys.len() {
        let n = match g.tys[Ty::at(i as u32)] {
            Tk::Prim => 1,
            Tk::Struct(_) | Tk::Enum(_) | Tk::Slice(_) | Tk::Ptr(_) | Tk::Param(_) => 2,
            Tk::Tuple(..) | Tk::Array(..) | Tk::Proj(..) | Tk::FnDef(..) | Tk::Closure(..) | Tk::FnPtr(..) => 3,
            Tk::App(..) | Tk::Val(..) | Tk::Dyn(..) => 4,
        };
        all.clear(FRONT + i * 16 + n * 4, 16 - n * 4);
    }
}
/// Writes zeros where rows of the tables have no field: anything may be there, which differs from run to run.
fn no_holes(g: &G) {
    trait Row {
        fn fields(at: &mut dyn FnMut(usize, usize));
    }
    // A field that is not listed does not compile.
    macro_rules! rows { ($($t:ident { $($f:ident)* })*) => { $(impl Row for $t { fn fields(at: &mut dyn FnMut(usize,
        usize)) {
        fn size<T, F>(_: fn(&T) -> &F) -> usize { std::mem::size_of::<F>() }
        let _ = |x: $t| { let $t { $($f: _),* } = x; };
        $(at(std::mem::offset_of!($t, $f), size(|x: &$t| &x.$f));)*
    } })* } }
    rows! {
        Module { block veiled bare name tok parent globs open }
        Adt { tail name module tok ty fields nfields kind thin state lang der derive repr variants
        nvariants gt lt np f0 nf wh b0 nb forever drop vis asks }
        Variant { name adt disc fields nfields tok kind state dflt open }
        Func { name module self_ty sig code params ret igt gt home b0 nb nig nib np has_self
        sized cabi win vari unsaf asyn inner konst track anon opaques intr inl imp forever still gives
        abi vis feat }
        Impl { module gt lt ty_tok for_tok items n id neg part uns konst }
        Clo { tok st caps inner at real kind params ret kept konst up asy within sibling lends lent }
        Konst { name module self_ty tok ty state kind unsaf val obj scalar holds igt home np b0 nb vis import tls }
        Alias { module tok ty state gt lt np bad dy }
        Trait { lang name module gt lt tok np f0 nf c0 nc t0 nt b0 ns na nb state sized auto uns konst spec }
        AType { name of tok b0 nb hid defines end gt np w0 nw rlx sized has_size stands alias }
        TImpl { tr args np b0 nb items head tok neg part konst rlx dfl par }
        KInst { c args scalar over holds val obj }
        MDef { name open at depth exported inner items path native }
    }
    fn clear<T: Row, K: Key>(v: &VArr<T, K>, base: u32) {
        let mut hole = vec![true; std::mem::size_of::<T>()];
        T::fields(&mut |at, n| hole[at..at + n].fill(false));
        let hole: Vec<usize> = (0..hole.len()).filter(|i| hole[*i]).collect();
        let all = v.memory(v.len());
        for i in base as usize..v.len() {
            for h in &hole {
                all.put(FRONT + i * std::mem::size_of::<T>() + h, &[0]);
            }
        }
    }
    let b = &*g.base;
    clear(&g.fns, b.fns.bits());
    clear(&g.consts, b.consts.bits());
    clear(&g.adts, b.adts.bits());
    clear(&g.aliases, b.aliases.bits());
    clear(&g.traits, b.traits.bits());
    clear(&g.timpls, b.timpls.bits());
    clear(&g.atys, b.atys.bits());
    clear(&g.modules, 0);
    clear(&g.variants, 0);
    clear(&g.clos, b.clos.bits());
    clear(&g.mac.defs, 0);
    clear(&g.kinsts, b.kinsts);
    clear(&g.lib_impls, b.impls);
}
/// What of `l` is in no section of the images below, `old`, and what is there but differs.
fn news<'a>(
    mut old: Vec<(Sec, &[u8])>,
    l: Vec<(u32, usize, &'a [u8])>,
    threads: usize,
) -> (Vec<(u32, usize, &'a [u8])>, Vec<(u32, usize, &'a [u8])>) {
    old.sort_unstable_by_key(|x| (x.0.region, x.0.at));
    let (mut new, mut both) = (vec![], vec![]);
    for (r, at, b) in l {
        let mut s = at;
        for (o, t) in &old[old.partition_point(|x| (x.0.region, x.0.at + x.0.len) <= (r, at as u64))..] {
            if o.region != r || o.at as usize >= at + b.len() {
                break;
            }
            let (x, y) = (s.max(o.at as usize), (at + b.len()).min((o.at + o.len) as usize));
            if x > s {
                new.push((r, s, &b[s - at..x - at]));
            }
            for x in (x..y).step_by(CHUNK) {
                let y = y.min(x + CHUNK);
                both.push((r, x, &b[x - at..y - at], &t[x - o.at as usize..y - o.at as usize]));
            }
            s = y;
        }
        if s < at + b.len() {
            new.push((r, s, &b[s - at..]));
        }
    }
    // A few words here and there.
    const W: usize = 64;
    let diff = par::map(
        threads,
        both.len(),
        |_| (),
        |_, i| {
            let (r, at, a, b) = both[i];
            let mut l: Vec<(u32, usize, &[u8])> = vec![];
            if a == b {
                return l;
            }
            let mut s = NONE as usize;
            for (k, (x, y)) in a.chunks(W).zip(b.chunks(W)).chain([(&[][..], &[][..])]).enumerate() {
                if x != y {
                    if s == NONE as usize {
                        s = k * W;
                    }
                } else if s != NONE as usize {
                    l.push((r, at + s, &a[s..a.len().min(k * W)]));
                    s = NONE as usize;
                }
            }
            l
        },
    );
    (new, diff.into_iter().flatten().collect())
}
/// The bounds with `for<..>` in the heads of items of this crate, each as two pairs. Those in bodies are left out: they
/// may not be read yet.
fn own_binders(g: &G) -> Vec<(u32, u32)> {
    let mut found: Vec<(u32, u32, u32)> = g
        .binders
        .lock()
        .unwrap()
        .iter()
        .filter(|x| g.mine(x.1))
        .map(|x| (x.0.tr.bits(), x.0.args.bits(), x.1))
        .collect();
    if crate::inside() || found.is_empty() {
        return vec![];
    }
    let written: std::collections::HashSet<(u32, u32)> = {
        let from = if g.win.no == 0 { 0 } else { g.base.bounds as usize };
        g.bounds
            .slice(from, g.bounds.len() - from)
            .iter()
            .map(|b| (b.tr.bits(), b.args.bits()))
            .collect()
    };
    found.retain(|x| written.contains(&(x.0, x.1)));
    found.sort_unstable();
    found.dedup_by_key(|x| (x.0, x.1));
    found.into_iter().flat_map(|x| [(x.0, x.1), (x.2, 0)]).collect()
}
/// The image of the crate just read, which stands on `base`. `exact`: its bytes depend on nothing but what it is made
/// from. Its bodies need not have been checked yet. Changes `G`, but nothing the rest of a compilation would notice.
/// `passing`: it is only written, and the next image goes to the same place.
pub fn save(g: &G, base: Option<&Arc<Image>>, threads: usize, exact: bool, passing: bool) -> &'static mut [u8] {
    assert!(!g.lenient.on, "a library with errors is kept");
    close(g);
    let nsym = g.syms.count();
    for i in g.mac.defs.len()..g.mac.list.len() {
        let mut d = g.mac.list.row(i).get().unwrap().def();
        d.items |= g.mac.makes(d.name);
        d.path = d.open != 0 && g.tok(d.open - 2) == crate::lex::kw(crate::lex::s::MACRO);
        g.mac.defs.push(d);
    }
    plain(g);
    if g.lib_impls.len() == g.base.impls as usize {
        g.lib_impls.extend(g.impls.slice(0, g.impls.len()));
    }
    if exact {
        no_holes(g);
    }
    // Nobody uses the real std without what is below it: with all in one file, there are few mappings to make and few
    // ends of pages to copy.
    let whole = g.old.making && base.is_some() && g.crates.last().unwrap().name == "std";
    // In a long row of joined ones there would be thousands of small pieces to put in place for each: here some have
    // those of the tables of the last ones again, 1 2 1 4 1 2 1 8 .. of them.
    let nth = base.map_or(0, |b| b.head.nth + 1);
    let first = if whole {
        0
    } else {
        let n = nth - base.map_or(0, |b| b.head.whole);
        nth + 1 - if passing && n != 0 { lowbit(n).min(COVERS) } else { 1 }
    };
    let laid = base.map_or(vec![], |b| b.laid());
    let taken = |r: usize| {
        laid.iter()
            .filter(move |x| whole && x.1.region as usize == r)
            .map(|(_, s)| (s.at as usize, (s.at + s.len) as usize))
    };
    let below = laid
        .iter()
        .filter(|(m, s)| {
            if s.region as usize >= TEXT {
                !whole
            } else {
                m.head.nth < first
            }
        })
        .map(|(m, s)| (**s, cut(m.map, (s.off, s.len))))
        .collect();
    let info = {
        let (mut files, mut cuts, mut paths): (Vec<(&'static File, [u64; 4])>, Vec<[u64; 5]>, String) =
            Default::default();
        for c in g.files.own().into_iter().filter(|c| c.base >= g.base.tok) {
            let i = files.iter().rposition(|f| std::ptr::eq(f.0, c.file)).unwrap_or_else(|| {
                files.push((
                    c.file,
                    [
                        (paths.len() as u64) << 32 | c.file.path.len() as u64,
                        c.file.s as u64,
                        c.file.e as u64,
                        c.file.rank.load(Relaxed) as u64,
                    ],
                ));
                paths += c.file.path;
                files.len() - 1
            });
            cuts.push([c.s as u64, c.e as u64, c.base as u64, c.n as u64, i as u64]);
        }
        let mut ctors: Vec<_> = g
            .ctors
            .lock()
            .unwrap()
            .iter()
            .map(|x| (x.0.bits(), x.1.bits()))
            .filter(|x| x.1 >= g.base.fns.bits())
            .collect();
        ctors.sort_unstable();
        let mut early: Vec<_> = g
            .firsts
            .lock()
            .unwrap()
            .iter()
            .filter(|x| x.0 >= g.base.consts)
            .map(|x| (x.0.bits(), x.1))
            .collect();
        early.sort_unstable();
        let place = |p: &str| {
            if crate::inside() {
                std::path::Path::new(p).file_name().unwrap().to_string_lossy().into_owned()
            } else {
                p.to_string()
            }
        }; // those of the library lie together
        Info {
            below: base.map(|b| (place(&b.path), b.head.sum)),
            krate: Crate {
                libs: crate::link::own_libs(g),
                feats: g.mac.feats.load(std::sync::atomic::Ordering::Relaxed),
                limit: g.mac.limit.load(std::sync::atomic::Ordering::Relaxed),
                params: t::params(),
                named: g
                    .mac
                    .named
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|n| g.name(*n))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .leak(),
                ..g.crates.last().unwrap().clone()
            },
            files: crate::load::Lib {
                paths: paths.leak().as_bytes(),
                files: files.into_iter().map(|f| f.1).collect::<Vec<_>>().leak(),
                cuts: cuts.leak(),
            },
            made: g
                .mac
                .made
                .iter()
                .filter(|x| x.0 >= if x.0 < X0 { g.base.tok } else { g.base.xtok })
                .flat_map(|x| [(x.0, x.1), (x.2, 0)])
                .collect::<Vec<_>>()
                .leak(),
            log: g
                .mac
                .log
                .iter()
                .filter(|x| x.0 >= if x.0 < X0 { g.base.tok } else { g.base.xtok })
                .copied()
                .collect::<Vec<_>>()
                .leak(),
            exports: g.exports.lock().unwrap()
                [base.map_or(vec![], |b| b.row()).iter().map(|m| m.info.exports.len()).sum()..]
                .iter()
                .map(|x| (x.0.bits(), x.1))
                .collect::<Vec<_>>()
                .leak(),
            early: early.leak(),
            renamed: g
                .mac
                .renamed
                .iter()
                .filter(|x| x.1 == g.root.peek())
                .copied()
                .collect::<Vec<_>>()
                .leak(),
            ctors: ctors.leak(),
            leads: g.old.leads.clone().leak(),
            kdefs: g
                .kdefs
                .lock()
                .unwrap()
                .iter()
                .filter(|x| x.0 >= g.base.consts)
                .map(|x| (x.0.bits(), x.1.bits()))
                .collect::<Vec<_>>()
                .leak(),
            oimpls: opaque_impls(g).leak(),
            binders: own_binders(g).leak(),
            decls: if whole {
                g.old.found.lock().unwrap()[0].clone().leak()
            } else {
                &[]
            },
            named: if whole {
                g.old.found.lock().unwrap()[1].clone().leak()
            } else {
                &[]
            },
            lang: [
                g.core.0,
                if g.core.0 == g.root.peek() {
                    g.modules.len() as u32 - g.core.0
                } else {
                    g.core.1
                },
                g.prel.peek(),
            ]
            .into_iter()
            .chain(*g.lang)
            .collect(),
        }
    };
    // Regions: what, where in it, content.
    let tables = tables(g, nsym);
    let sources = [g.src.memory(), g.toks.memory(), g.side.memory(), Stretch::of_atoms(g.syms.blocks)];
    let mut l: Vec<(u32, usize, &[u8])> = tables
        .iter()
        .enumerate()
        .map(|(i, t)| (i as u32, 0, t.part(0, t.len())))
        .collect();
    let (mactext, xnext) = (g.mac.text.0.load(Relaxed), g.mac.xnext.0.load(Relaxed));
    let macs = g.syms.macs.load(Relaxed);
    let text = pages(
        info.files
            .files
            .iter()
            .map(|f| (f[1] as usize, f[2] as usize + PAD))
            .chain([(base.map_or(crate::load::MADE, |b| b.head.mactext as usize), mactext + 1)])
            .chain(taken(TEXT)),
    );
    let toks = pages(
        info.files
            .cuts
            .iter()
            .map(|c| (c[2] as usize * 4, (c[2] + c[3] + 2) as usize * 4))
            .chain(if macs {
                [
                    ((X0 as usize - mac::PTOKS) * 4, X0 as usize * 4),
                    (base.map_or(X0 as usize, |b| b.head.xnext as usize) * 4, xnext * 4 + 256),
                ]
            } else {
                [(0, 0); 2]
            })
            .chain(taken(TEXT + 1)),
    );
    for s in text {
        let (at, b) = (s.0, sources[0].part(s.0, s.1 - s.0));
        l.push((TEXT as u32, at, b));
    }
    for s in &toks {
        let (at, b) = (s.0, sources[1].part(s.0, s.1 - s.0));
        l.push((TEXT as u32 + 1, at, b));
    }
    // Those of the chunks of a file are close together.
    let mut marks: Vec<(usize, usize)> = info
        .files
        .cuts
        .iter()
        .map(|c| (((c[0] >> 6) as usize + 1) * 4, ((c[1] >> 6) as usize + 1) * 4))
        .filter(|x| x.0 < x.1)
        .chain(taken(BLOCKS))
        .collect();
    marks.sort_unstable();
    marks.dedup_by(|b, a| {
        let near = b.0 <= a.1 + 4096;
        if near {
            a.1 = a.1.max(b.1);
        }
        near
    });
    for s in marks {
        let (at, b) = (s.0, sources[3].part(s.0, s.1 - s.0));
        l.push((BLOCKS as u32, at, b));
    }
    // Tokens that are not from macros have none: all zero, as memory is anyhow.
    if macs {
        for s in &toks {
            let (at, b) = (s.0, sources[2].part(s.0, s.1 - s.0));
            if !b.chunks(ALIGN).all(|c| *c == ZEROS[..c.len()]) {
                l.push((TEXT as u32 + 2, at, b));
            }
        }
    }
    let (l, patches) = news(below, l, threads);
    assert!(patches.iter().all(|p| (p.0 as usize) < TEXT), "text of another crate has changed");
    // Text ends with whole pages, so what is free begins at one.
    let ends = |i: usize| {
        info.files
            .cuts
            .iter()
            .map(|c| {
                if i == 0 {
                    c[1] as usize + PAD
                } else {
                    (c[2] + c[3]) as usize + 2
                }
            })
            .chain(info.files.files.iter().map(|f| if i == 0 { f[2] as usize + PAD } else { 0 }))
            .chain(base.map(|b| if i == 0 { b.head.text } else { b.head.toks } as usize))
            .max()
            .unwrap_or(0)
            .next_multiple_of(PAGE)
    };
    // Those that std has for itself, as for the system's structs, are nothing that others could have a value of.
    let packed = if whole {
        g.adts.slice(AdtId::at(0), g.adts.len()).iter().any(|a| {
            a.repr & (crate::attr::PACKED | crate::attr::SIMD) == crate::attr::PACKED
                && g.open(a.vis)
                && matches!(
                    g.crates
                        .iter()
                        .find(|c| c.root == g.crate_of(a.module))
                        .map(|c| c.name.as_str()),
                    Some("core" | "alloc" | "std")
                )
        })
    } else {
        g.packed.load(Relaxed)
    };
    let mut h = Head {
        magic: MAGIC,
        compiler: ID,
        target: g.target.id as u64,
        size: 0,
        tail: 0,
        sum: 0,
        info: (0, 0),
        secs: (0, 0),
        symtab: (0, 0),
        keys: (0, 0),
        names: (0, 0),
        types: (0, 0),
        parts: [0; 16],
        pre: [(0, 0); 27],
        iparts: [0; 16],
        report: g.report.load(Relaxed) as u64,
        unwind_fns: std::array::from_fn(|i| g.unwind_fns[i].load(Relaxed) as u64),
        patches: (0, 0),
        nth,
        whole: if whole { nth } else { base.map_or(0, |b| b.head.whole) },
        bound: [g.modules.len() as u64, g.traits.len() as u64, g.tys.len() as u64],
        covers: nth.saturating_sub(first),
        key0: 0,
        nsym: nsym as u64,
        text: ends(0) as u64,
        toks: ends(1) as u64, // Those of the next one begin at a page, so that only tables share pages.
        mactext: (mactext + 1).next_multiple_of(ALIGN) as u64,
        xnext: ((xnext * 4 + 256).next_multiple_of(ALIGN) / 4) as u64,
        raws: if g.core.0 != g.root.peek() {
            g.syms.raws.load(Relaxed)
        } else {
            0
        },
        flags: g.dr.peek() as u64
            | (g.hc.peek() as u64) << 1
            | (g.adtb.peek() as u64) << 2
            | (macs as u64) << 3
            | (g.mac.core.peek() as u64) << 4
            | (g.externs() as u64) << 5
            | (packed as u64) << 6
            | (g.owned.load(Relaxed) as u64) << 7
            | (g.mac.procs.peek() as u64) << 8
            | ((g.mayd.peek() && g.core.0 != g.root.peek() && !whole) as u64) << 9
            | (if g.old.making {
                g.opt.has(crate::opt::WRAP)
            } else {
                base.is_some_and(|b| b.bare())
            } as u64)
                << 11,
        hsum: 0,
        mtime: 0,
    };
    // The images whose tables are taken over. Each has its last crates again, 1 2 1 4 1 2 1 8 .. of them: so there are
    // few tables to ask, and each crate is in few.
    let over: Vec<&Image> = base.map_or(vec![], |b| {
        let n = h.nth - h.whole;
        b.tables()
            .into_iter()
            .take_while(|m| whole || m.head.nth - h.whole > n - lowbit(n))
            .collect()
    });
    h.key0 =
        over.last()
            .or(base.map(|b| &**b).as_ref())
            .map_or(0, |m| if over.is_empty() { m.head.nsym } else { m.head.key0 });
    let (keys, symtab) = symbols(&g.syms, &over, h.key0 as usize, nsym);
    let names = names(&g.names, &over);
    let mut types: Vec<u64> = vec![];
    for i in 0..16 {
        h.parts[i] = types.len() as u64;
        types.extend(g.tymap.dump(i, over.iter().map(|m| m.types()[i])));
    }
    let (mut end, mut all) = (ALIGN, vec![]);
    let mut put_at = |b, skew: usize| {
        let b: &[u8] = b;
        // What gets a mapping of its own fills whole pages, and lies in them as it does in memory.
        let n = if b.len() > SMALL { ALIGN } else { 64 };
        let at = end.next_multiple_of(n) + if b.len() > SMALL { skew } else { 0 };
        end = (at + b.len()).next_multiple_of(n);
        all.push((at, b));
        (at as u64, b.len() as u64)
    };
    let secs: Vec<Sec> = l
        .iter()
        .map(|&(region, at, b)| {
            let (off, len) = put_at(b, at % ALIGN);
            Sec { region, _pad: 0, at: at as u64, off, len }
        })
        .collect();
    let mut put = |b| put_at(b, 0);
    let mut patch: Vec<u8> = vec![];
    for (r, at, b) in &patches {
        let mut o = Out(patch);
        o.n(*r as u64);
        o.n(*at as u64);
        o.n(b.len() as u64);
        patch = o.0;
        patch.extend(*b);
    }
    let mut im: Vec<u64> = vec![];
    let (mut parts, mut kmap) = (Default::default(), vec![]);
    if g.old.making {
        for i in 0..16 {
            h.iparts[i] = im.len() as u64;
            im.extend(g.instmap.dump(i, g.instmap.below(i)));
        }
        parts = g.to_image();
        kmap = g.kmap.dump(0, g.kmap.below(0));
    }
    if let Some(r) = &g.old.new {
        if g.old.making {
            for (i, b) in parts
                .iter()
                .map(|p| &p[..])
                .chain([
                    r.code,
                    r.relocs,
                    r.parts,
                    r.rec,
                    bytes(r.files),
                    r.sigs,
                    r.isigs,
                    bytes(&im),
                    bytes(&kmap),
                    r.unw[0],
                    r.unw[1],
                    r.unw[2],
                    r.lines[0],
                    r.lines[1],
                    r.lines[2],
                    r.lines[3],
                ])
                .enumerate()
            {
                h.pre[i] = put(b);
            }
        }
    }
    let info = info.pack();
    h.info = put(&info);
    h.secs = put(bytes(&secs));
    h.symtab = put(bytes(&symtab));
    h.keys = put(bytes(&keys));
    h.names = put(bytes(&names));
    h.types = put(bytes(&types));
    h.patches = put(&patch);
    if std::env::var_os("SUBT").is_some() {
        for (i, n) in NAMES.iter().enumerate() {
            eprintln!("  {n:9} {:9} bytes", l.iter().filter(|x| x.0 as usize == i).map(|x| x.2.len()).sum::<usize>());
        }
        eprintln!(
            "  names     {:9} bytes\n  types     {:9} bytes\n  symtab    {:9} bytes\n  {} changes, {:9} bytes: {:?}",
            h.names.1,
            h.types.1,
            h.symtab.1 + h.keys.1,
            patches.len(),
            h.patches.1,
            NAMES
                .iter()
                .enumerate()
                .map(|(i, n)| (*n, patches.iter().filter(|p| p.0 as usize == i).count()))
                .filter(|x| x.1 != 0)
                .collect::<Vec<_>>()
        );
    }
    let size = end.next_multiple_of(ALIGN);
    let (f, used) = if passing { again(size) } else { (reserve(size), false) };
    let f = f.own();
    let pieces: Vec<Mutex<&mut [u8]>> = f.chunks_mut(CHUNK).map(Mutex::new).collect();
    let sums = par::map(
        threads,
        size.div_ceil(CHUNK),
        |_| (),
        |_, i| {
            let (s, e) = (i * CHUNK, ((i + 1) * CHUNK).min(size));
            // Between the pieces are zeros, as they are in new memory.
            let mut piece = pieces[i].lock().unwrap();
            let clear = |piece: &mut [u8], x: usize, y: usize| {
                if used {
                    piece[x - s..y - s].fill(0);
                }
            };
            let mut done = s;
            for &(at, b) in &all[all.partition_point(|x| x.0 + x.1.len() <= s)..] {
                if at >= e {
                    break;
                }
                let (x, y) = (at.max(s), (at + b.len()).min(e));
                if x >= y {
                    continue;
                }
                clear(&mut piece, done, x);
                piece[x - s..y - s].copy_from_slice(&b[x - at..y - at]);
                done = y;
            }
            clear(&mut piece, done, e);
            hash(&piece)
        },
    );
    (h.size, h.sum) = (size as u64, hash(bytes(&sums)));
    h.hsum = hash(&bytes_of(&h)[..HEAD_LEN - 16]);
    f[..HEAD_LEN].copy_from_slice(bytes_of(&h));
    f
}
/// Memory for an image that is given up once it is written, and whether another one was there before.
fn again(size: usize) -> (Stretch, bool) {
    static PLACE: Mutex<Stretch> = Mutex::new(Stretch::NOTHING);
    let mut l = PLACE.lock().unwrap();
    if size <= l.len() {
        return (l.cut(0, size), true);
    }
    let n = (size * 2).max(64 << 20);
    *l = crate::memory::reserve_kept(n);
    (l.cut(0, size), false)
}
/// The most crates of whose tables one image has the sections.
const COVERS: u64 = 16;
fn lowbit(n: u64) -> u64 {
    n & n.wrapping_neg()
}
/// Keys by number, from `n0` on, and a table of (upper half of the hash, number - `n0` + 1), also of the symbols of
/// `over`.
fn symbols(s: &Syms, over: &[&Image], n0: usize, n: usize) -> (Vec<u64>, Vec<u64>) {
    let mut keys = vec![0u64; n - n0];
    for m in over {
        let (a, k, _) = m.syms();
        keys[a as usize - n0..][..k.len()].copy_from_slice(k);
    }
    let (a, new) = s.new_keys();
    keys[a - n0..][..n - a].copy_from_slice(&new[..n - a]);
    let cap = (keys.len() * 2 + 2).next_power_of_two();
    let mut tab = vec![0u64; cap];
    for (id, key) in keys.iter().enumerate().filter(|k| *k.1 != 0) {
        let h = spread(*key);
        let mut i = h as usize & (cap - 1);
        while tab[i] != 0 {
            i = (i + 1) & (cap - 1);
        }
        tab[i] = h >> 32 << 32 | (id as u64 + 1);
    }
    (keys, tab)
}
/// Finds a symbol in an image.
#[inline]
pub fn symbol((n0, keys, tab): &OldSyms, key: u64) -> Option<u32> {
    let h = spread(key);
    let mut i = h as usize;
    loop {
        let e = tab[i & (tab.len() - 1)];
        if e == 0 {
            return None;
        }
        let id = e as u32 - 1;
        if e >> 32 == h >> 32 && keys[id as usize] == key {
            return Some(n0 + id);
        }
        i += 1;
    }
}
/// The new names and those of `over`, of which the first counts.
fn names(n: &Names, over: &[&Image]) -> Vec<NameSlot> {
    let all = || {
        n.new_ones()
            .chain(
                over.iter()
                    .flat_map(|m| list::<NameSlot>(cut(m.map, m.head.names)).iter().copied()),
            )
            .filter(|e| e.ty.is_some() || e.val.is_some())
    };
    let c = (all().count() * 2 + 2).next_power_of_two();
    let mut v = vec![NameSlot::NONE; c];
    for e in all() {
        let mut i = Names::home(e.key, e.sym()) & (c - 1);
        while v[i].key != 0 && v[i].key != e.key {
            i = (i + 1) & (c - 1);
        }
        if v[i].key == 0 {
            v[i] = e;
        }
    }
    v
}
/// Is there something at `path` that is written into, not replaced: a device or a pipe?
pub fn special(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| !m.is_file() && !m.is_dir())
}
/// Writes an image so that nobody sees half of one, and notes the time of the file in it: as long as that and the size
/// are right, `open` trusts it. With `plain` it does not, so that the bytes are always the same, and `open` has to read
/// all.
pub fn write(path: &str, b: &mut [u8], plain: bool) -> std::io::Result<()> {
    if special(path) {
        return std::fs::write(path, b);
    }
    static N: AtomicU64 = AtomicU64::new(0);
    b[HEAD_LEN - 8..HEAD_LEN].fill(0);
    let tmp = format!("{path}.{}-{}", std::process::id(), N.fetch_add(1, Relaxed));
    let r = (|| {
        let f = std::fs::File::create(&tmp)?;
        // Whole pages of zeros, of which the tokens of a large crate have many, become holes.
        let part = |i: usize| -> std::io::Result<Vec<(usize, usize)>> {
            let (mut at, mut holes) = (i * CHUNK, vec![]);
            // Each page is compared once, as a whole: byte by byte this took more than a third of the instructions for
            // a small crate.
            let pages: Vec<(usize, bool)> = b[at..b.len().min(at + CHUNK)]
                .chunks(ALIGN)
                .map(|c| (c.len(), *c == ZEROS))
                .collect();
            for l in pages.chunk_by(|x, y| x.1 == y.1) {
                let n = l.iter().map(|page| page.0).sum::<usize>();
                if !l[0].1 {
                    std::os::unix::fs::FileExt::write_all_at(&f, &b[at..at + n], at as u64)?;
                } else {
                    holes.push((at, n));
                }
                at += n;
            }
            Ok(holes)
        };
        let holes =
            par::map(if b.len() > 16 << 20 { par::size() } else { 1 }, b.len().div_ceil(CHUNK), |_| (), |_, i| part(i))
                .into_iter()
                .collect::<std::io::Result<Vec<_>>>()?
                .concat();
        f.set_len(b.len() as u64)?;
        crate::system::punch(&f, &holes);
        // The time that the file has already: that of files is some milliseconds behind the clock, and with a later one
        // cargo takes what is made next from this library for older than it.
        let t = f.metadata()?.modified()?;
        let ns = if plain {
            0
        } else {
            t.duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
        };
        std::os::unix::fs::FileExt::write_all_at(&f, &ns.to_le_bytes(), HEAD_LEN as u64 - 8)?;
        f.set_modified(t)?;
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}
/// Directories to look in for images that others stand on: `-L`.
pub static DIRS: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Those that are open, by their sum.
static OPEN: Mutex<Vec<(u64, Arc<Image>)>> = Mutex::new(vec![]);
/// Files are read again, as others may be there now.
pub fn forget() {
    OPEN.lock().unwrap().clear();
    GONE.lock().unwrap().clear();
}
/// The file at `path` gets another name: what stands on the image is to note that one, so it is opened again there.
pub fn renamed(path: &str) {
    OPEN.lock().unwrap().retain(|m| m.1.path != path);
}
/// Those that others stand on and that `below` did not find.
pub static LOST: Mutex<Vec<String>> = Mutex::new(vec![]);
/// The sums of those that `below` did not find, and what is wrong with the file at the bottom that is to blame. Without
/// it each image of a row looks for the next one in several places, so that a hundred levels down it never ends.
static GONE: Mutex<Vec<(u64, String)>> = Mutex::new(vec![]);
/// The image that the one at `path` stands on: where it was, next to that one, or in one of `DIRS`. Another with the
/// same path is not it, even if made from the same text. Else what is wrong, with a file that may be further below.
fn below(path: &str, (at, sum): &(String, u64), target: &'static Target) -> Result<Arc<Image>, String> {
    if let Some(m) = OPEN.lock().unwrap().iter().find(|m| m.0 == *sum) {
        return Ok(m.1.clone());
    }
    let failed = GONE.lock().unwrap().len();
    if let Some(x) = GONE.lock().unwrap().iter().find(|x| x.0 == *sum) {
        return Err(x.1.clone());
    }
    let name = std::path::Path::new(at).file_name().ok_or(at.clone())?;
    let next_to = std::path::Path::new(path).parent().ok_or(at.clone())?;
    let dirs: Vec<std::path::PathBuf> = std::iter::once(next_to.to_path_buf())
        .chain(DIRS.lock().unwrap().iter().map(|d| d.into()))
        .collect();
    let mut unread = None;
    let found = std::iter::once(at.into())
        .chain(dirs.into_iter().map(|d| d.join(name)))
        .find_map(|p| match open(p.to_str()?, target) {
            Ok(m) => Some(m).filter(|m| m.head.sum == *sum),
            Err(e) => {
                // It is there, but the system has no more memory or files for us.
                if e.starts_with("cannot read") && p.exists() {
                    unread = Some(e);
                }
                None
            }
        });
    found.ok_or_else(|| {
        LOST.lock().unwrap().push(at.clone());
        let mut gone = GONE.lock().unwrap();
        // What failed since is below this one.
        let bottom = gone.get(failed).map(|x| x.1.clone()).or(unread);
        let bottom =
            bottom.unwrap_or_else(|| format!("it needs `{at}`, which has changed or is missing: compile it again"));
        gone.push((*sum, bottom.clone()));
        bottom
    })
}
/// Opens an image. Damage is found here: what comes later believes all it reads.
pub fn open(path: &str, target: &'static Target) -> Result<Arc<Image>, String> {
    let bad = |m: &str| format!("cannot use `{path}`: {m}");
    let io = |e: std::io::Error| format!("cannot read `{path}`: {e}");
    let file = std::fs::File::open(path).map_err(io)?;
    let md = file.metadata().map_err(io)?;
    if !md.is_file() {
        return Err(bad("not a regular file"));
    }
    let left = md.len();
    if left < ALIGN as u64 {
        return Err(bad("it is not a library made by derust"));
    }
    let mut head = [0; HEAD_LEN];
    {
        use std::os::unix::fs::FileExt;
        file.read_exact_at(&mut head, 0).map_err(io)?;
    }
    let h: Head = read(&head);
    if h.magic != MAGIC {
        return Err(bad("it is not a library made by derust"));
    }
    if h.compiler != ID {
        return Err(bad("it was made by another version of derust"));
    }
    if h.hsum != hash(&bytes_of(&h)[..HEAD_LEN - 16]) {
        return Err(bad("the file is damaged"));
    }
    if h.target != target.id as u64 {
        return Err(bad(&format!(
            "it is for the target `{}`, not `{}`",
            target::TARGETS.iter().find(|t| t.id as u64 == h.target).map_or("?", |t| t.name),
            target.name
        )));
    }
    let size = h.size.saturating_add(h.tail);
    if left != size {
        return Err(bad("the file is damaged"));
    }
    let time = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos() as u64);
    // `cargo check` sets the time of a library back to when the call began that made it. Who damages a file makes it
    // newer.
    let sure = h.mtime.checked_sub(time).is_some_and(|d| d < 600_000_000_000);
    if sure {
        if let Some(m) = OPEN.lock().unwrap().iter().find(|m| m.0 == h.sum) {
            return Ok(m.1.clone());
        }
    }
    let map = map_shared(&file, 0, size as usize).map_err(io)?;
    if !sure && whole_sum(map) != h.sum {
        return Err(bad("the file is damaged"));
    }
    if h.tail != 0 {
        bundled(path, map, &h).ok_or_else(|| bad("the file is damaged"))?;
    }
    let info = Info::unpack(cut(map, h.info)).ok_or_else(|| bad("the file is damaged"))?;
    let below = match &info.below {
        None => None,
        Some(b) => Some(below(path, b, target).map_err(|gone| bad(&gone))?),
    };
    if h.nth != below.as_ref().map_or(0, |b| b.head.nth + 1) {
        return Err(bad("the file is damaged"));
    }
    let m = Arc::new(Image {
        path: path.into(),
        file: Some(file),
        map,
        head: h,
        info,
        below,
        texts: (map, h.secs),
    });
    let mut open = OPEN.lock().unwrap();
    open.push((h.sum, m.clone()));
    // Each keeps its file open, for `map_over`.
    if open.len() == 100 {
        crate::system::allow_files();
    }
    Ok(m)
}
/// Opens those that lie behind the one with head `h` in the file, from the lowest on. Only `open` for that one asks for
/// them.
#[cold]
fn bundled(path: &str, map: &'static [u8], h: &Head) -> Option<()> {
    let (mut at, mut below) = (h.size as usize, None::<Arc<Image>>);
    while at < map.len() {
        let x = read::<Head>(map.get(at..at + HEAD_LEN)?);
        let m = map.get(at..at + x.size as usize)?;
        if x.size == 0 || x.nth != below.as_ref().map_or(0, |b| b.head.nth + 1) {
            return None;
        }
        let i = Arc::new(Image {
            path: path.into(),
            file: None,
            map: m,
            head: x,
            info: Info::unpack(cut(m, x.info))?,
            below,
            texts: (map, h.secs),
        });
        OPEN.lock().unwrap().push((x.sum, i.clone()));
        (at, below) = (at + m.len(), Some(i));
    }
    Some(())
}
/// Makes one file of the image `top`, which is whole, and those that it stands on: it has all their tables, so only
/// their code and `Info` are put behind it.
pub fn bundle(top: &[u8], base: &Image, threads: usize) -> &'static mut [u8] {
    let mut h = read::<Head>(top);
    // What goes where: the heads, then where a piece begins, and it.
    let (mut heads, mut l, mut end) = (vec![], vec![(0, top)], top.len());
    for m in base.row() {
        let (mut x, s) = (m.head, end);
        (x.secs, x.symtab, x.keys, x.names, x.types, x.patches) = Default::default();
        end += HEAD_LEN;
        for r in x.pre.iter_mut().chain([&mut x.info]) {
            let b = cut(m.map, *r);
            end = s + (end - s).next_multiple_of(if b.len() > SMALL { ALIGN } else { 64 });
            r.0 = (end - s) as u64;
            // One without content is in nobody's way: behind another one that begins where it does, the search below
            // would skip that.
            if !b.is_empty() {
                l.push((end, b));
            }
            end += b.len();
        }
        end = end.next_multiple_of(ALIGN);
        x.size = (end - s) as u64;
        heads.push((s, x));
    }
    h.tail = end as u64 - h.size;
    for (s, x) in &heads {
        l.push((*s, bytes_of(x)));
    }
    l.sort_unstable_by_key(|x| x.0);
    debug_assert!(l.is_sorted_by_key(|x| x.0 + x.1.len()));
    let f = reserve(end).own();
    let pieces: Vec<Mutex<&mut [u8]>> = f.chunks_mut(CHUNK).map(Mutex::new).collect();
    let sums = par::map(
        threads,
        end.div_ceil(CHUNK),
        |_| (),
        |_, i| {
            let (s, e) = (i * CHUNK, ((i + 1) * CHUNK).min(end));
            let mut piece = pieces[i].lock().unwrap();
            for &(at, b) in &l[l.partition_point(|x| x.0 + x.1.len() <= s)..] {
                if at >= e {
                    break;
                }
                let (x, y) = (at.max(s), (at + b.len()).min(e));
                if x < y {
                    piece[x - s..y - s].copy_from_slice(&b[x - at..y - at]);
                }
            }
            if i == 0 {
                piece[..HEAD_LEN].fill(0);
            }
            hash(&piece)
        },
    );
    h.sum = hash(bytes(&sums));
    h.hsum = hash(&bytes_of(&h)[..HEAD_LEN - 16]);
    f[..HEAD_LEN].copy_from_slice(bytes_of(&h));
    f
}
fn cut(map: &'static [u8], x: (u64, u64)) -> &'static [u8] {
    &map[x.0 as usize..(x.0 + x.1) as usize]
}
impl Image {
    /// The one it holds.
    pub fn krate(&self) -> &Crate {
        &self.info.krate
    }
    /// How many crates there are, with those below.
    pub fn count(&self) -> usize {
        self.head.nth as usize + 1
    }
    /// Is it the next one above `m`?
    pub fn is_on(&self, m: &Image) -> bool {
        self.below.as_ref().is_some_and(|b| b.head.sum == m.head.sum)
    }
    /// This one and all below it, from the lowest on.
    pub fn row(&self) -> Vec<&Image> {
        let mut l: Vec<&Image> = std::iter::successors(Some(self), |m| m.below.as_deref()).collect();
        l.reverse();
        l
    }
    /// This one and all below it, from this one on.
    pub fn down(self: &Arc<Image>) -> impl Iterator<Item = &Arc<Image>> {
        std::iter::successors(Some(self), |m| m.below.as_ref())
    }
    /// How long the text of its crate is.
    pub fn size(&self) -> u64 {
        self.info.files.files.iter().map(|f| f[2] - f[1]).sum()
    }
    /// The sections that together are all there is in the row.
    fn laid(&self) -> Vec<(&Image, &Sec)> {
        let (mut l, mut next) = (vec![], self.head.nth);
        for m in self.top().into_iter().rev() {
            let tables = m.head.nth == next;
            if tables {
                next = next.wrapping_sub(m.head.covers + 1);
            }
            l.extend(
                m.secs()
                    .iter()
                    .rev()
                    .filter(|s| tables || s.region as usize >= TEXT)
                    .map(|s| (m, s)),
            );
        }
        l.reverse();
        l
    }
    /// Those from the last whole one on, below which nobody needs to look.
    fn top(&self) -> Vec<&Image> {
        self.row().split_off(self.head.whole as usize)
    }
    /// Those whose tables have all symbols, names and types, from this one on.
    fn tables(&self) -> Vec<&Image> {
        let mut l = vec![self];
        for m in self.top().iter().rev() {
            let x = l.last().unwrap().head.nth - self.head.whole;
            if x != 0 && m.head.nth - self.head.whole == x - lowbit(x) {
                l.push(m);
            }
        }
        l
    }
    fn secs(&self) -> &'static [Sec] {
        list(cut(self.map, self.head.secs))
    }
    fn syms(&self) -> OldSyms {
        (self.head.key0 as u32, list(cut(self.map, self.head.keys)), list(cut(self.map, self.head.symtab)))
    }
    fn types(&self) -> [Slots; 16] {
        let t = list(cut(self.map, self.head.types));
        self.head.parts.map(|at| Slots::written(&t[at as usize..]))
    }
    pub fn free(&self) -> Free {
        Free { text: self.head.text as usize, toks: self.head.toks as usize }
    }
    /// What the hash of the names in it is worth: how many there are.
    pub fn nsym(&self) -> usize {
        self.head.nsym as usize
    }
    /// The text of all files of the crate, and the path of its root.
    pub fn sources(&self) -> (String, HashMap<String, &'static [u8]>) {
        let l = &self.info.files;
        let (map, secs) = (self.texts.0, list::<Sec>(cut(self.texts.0, self.texts.1)));
        let text = |s: u64, e: u64| {
            let x = secs
                .iter()
                .find(|x| x.region as usize == TEXT && x.at <= s && e <= x.at + x.len)
                .unwrap();
            &map[(x.off + s - x.at) as usize..(x.off + e - x.at) as usize]
        };
        (
            l.path(0).to_string(),
            (0..l.files.len())
                .map(|i| (l.path(i).to_string(), text(l.files[i][1], l.files[i][2])))
                .collect(),
        )
    }
    /// Does the method name `drop` belong to `Drop` in it?
    pub fn drops(&self) -> bool {
        self.head.flags >> 9 & 1 != 0
    }
    /// Is its code made for programs without checks for overflow and `ub_checks()`?
    pub fn bare(&self) -> bool {
        self.head.flags >> 11 & 1 != 0
    }
    /// What the lexer needs of it: afterwards it may run while another thread does `load`.
    pub fn load_syms(&self, g: &G) -> std::io::Result<()> {
        self.regions(g, for_lexer)?;
        g.mac.text.0.store(self.head.mactext as usize, Relaxed);
        g.syms.get_mut().stand_on(
            self.head.nsym as usize,
            self.tables().iter().map(|m| m.syms()).collect(),
            g.patsym.shared(),
        );
        g.syms.raws.store(self.head.raws, Relaxed);
        Ok(())
    }
    /// Puts the regions that `which` names in place, also of what is below.
    fn regions(&self, g: &G, which: impl Fn(usize) -> bool) -> std::io::Result<()> {
        let mut to = rooms(g);
        to.extend([
            g.src.memory(),
            g.toks.memory(),
            g.toks.behind(crate::lex::XMAX).memory(),
            Stretch::of_atoms(g.syms.blocks),
        ]);
        for (m, s) in self.laid().into_iter().filter(|x| which(x.1.region as usize)) {
            let (to, at, n) = (to[s.region as usize], s.at as usize, s.len as usize);
            // The first page may be in part that of the image below.
            let own = if n <= SMALL {
                n
            } else {
                (ALIGN - s.at as usize % ALIGN) % ALIGN
            };
            to.put(at, &m.map[s.off as usize..][..own]);
            if own < n {
                to.map(at + own, m.file.as_ref().unwrap(), s.off + own as u64, n - own)?;
            }
        }
        let mut l = In(cut(self.map, self.head.patches));
        while let Some(r) = l.n() {
            let (at, n) = (l.n().unwrap() as usize, l.n().unwrap() as usize);
            let (a, b) = l.0.split_at(n);
            l.0 = b;
            if which(r as usize) {
                to[r as usize].put(at, a);
            }
        }
        Ok(())
    }
    /// The code that lies in the images of the library.
    pub fn load_code(&self, g: &G) {
        let row = self.row();
        for m in row.iter().filter(|m| m.head.pre[1].1 != 0) {
            let (p, im) = (m.head.pre.map(|x| cut(m.map, x)), list::<AtomicU64>(cut(m.map, m.head.pre[18])));
            g.take(
                std::array::from_fn(|i| p[i]),
                crate::pre::Raw {
                    code: p[11],
                    relocs: p[12],
                    parts: p[13],
                    rec: p[14],
                    files: list(p[15]),
                    sigs: p[16],
                    isigs: p[17],
                    unw: [p[20], p[21], p[22]],
                    lines: [p[23], p[24], p[25], p[26]],
                },
            );
            // In a project the first of all has done that.
            if g.win.no == 0 {
                g.instmap
                    .stand_on(std::iter::once(m.head.iparts.map(|at| Slots::written(&im[at as usize..]))));
                g.kmap.stand_on(std::iter::once([Slots::written(list(p[19]))]));
            }
            (g.old.get_mut().nsym, g.old.get_mut().modules) = (m.head.nsym as u32, m.head.bound[0] as u32);
            g.report.store(m.head.report as u32, Relaxed);
            for (x, i) in g.unwind_fns.iter().zip(m.head.unwind_fns) {
                x.store(i as u32, Relaxed);
            }
        }
        for i in row.iter().map(|m| &m.info) {
            if !i.decls.is_empty() {
                let o = g.old.get_mut();
                (o.decls, o.named) =
                    (i.decls.to_vec(), i.named.iter().map(|x| (LinkedBits::of_bits(x.0), x.1)).collect());
            }
            if !i.leads.is_empty() {
                g.old.get_mut().leads = i.leads.to_vec();
            }
        }
    }
    /// Puts the rest of it in place, and of what is below. The tables of `g` are still empty.
    pub fn load(&self, g: &G) -> std::io::Result<()> {
        let h = &self.head;
        let row = self.row();
        self.regions(g, |r| !for_lexer(r))?;
        let tables = self.tables();
        if h.flags & 8 != 0 {
            g.syms.macs.store(true, Relaxed);
        }
        self.load_code(g);
        g.names.get_mut().stand_on(
            tables
                .iter()
                .map(|m| {
                    let table = Table::over(list(cut(m.map, m.head.names)));
                    (table, m.head.bound.map(|b| b as u32))
                })
                .collect(),
        );
        g.tymap.stand_on(tables.iter().map(|m| m.types()));
        for (flag, cell) in [(1, &g.dr), (2, &g.hc), (4, &g.adtb), (16, &g.mac.core), (32, &g.has_externs)] {
            cell.put(h.flags & flag != 0);
        }
        g.mayd.put(g.mayd.peek() | (h.flags & 512 != 0));
        g.mac.list.set_len(g.mac.defs.len());
        g.mac.xnext.0.store(h.xnext as usize, Relaxed);
        g.packed.store(h.flags & 64 != 0, Relaxed);
        g.owned.store(h.flags & 128 != 0, Relaxed);
        g.mac.procs.put(h.flags & 256 != 0);
        let l = &self.info.lang;
        *g.core.get_mut() = (l[0], l[1]);
        g.prel.put(l[2]);
        g.lang.get_mut().copy_from_slice(&l[3..]);
        let (mut exports, mut ctors) = (g.exports.lock().unwrap(), g.ctors.lock().unwrap());
        // By position: expansions are behind all text.
        let log = g.mac.logs.get_mut();
        for m in &row {
            log.push(m.info.log.split_at(m.info.log.partition_point(|x| x.0 < X0)));
        }
        // The same for these, so that they need no sorting in each program.
        let halves: Vec<_> = row
            .iter()
            .map(|m| {
                let l = m.info.made.as_chunks::<2>().0;
                l.split_at(l.partition_point(|x| x[0].0 < X0))
            })
            .collect();
        let made = g.mac.made.get_mut();
        made.reserve(halves.iter().map(|h| h.0.len() + h.1.len()).sum::<usize>() + 64);
        for l in halves.iter().map(|h| h.0).chain(halves.iter().map(|h| h.1)) {
            made.extend(l.iter().map(|x| (x[0].0, x[0].1, x[1].0)));
        }
        debug_assert!(made.is_sorted(), "each program would sort these again");
        for m in row {
            let i = &m.info;
            exports.extend(i.exports.iter().map(|x| (LinkedBits::of_bits(x.0), x.1)));
            g.firsts.lock().unwrap().extend(i.early.iter().map(|x| (ConstId::at(x.0), x.1)));
            g.mac.renamed.get_mut().extend(i.renamed);
            if !i.decls.is_empty() {
                let o = g.old.get_mut();
                (o.decls, o.named) =
                    (i.decls.to_vec(), i.named.iter().map(|x| (LinkedBits::of_bits(x.0), x.1)).collect());
            }
            if !i.leads.is_empty() {
                g.old.get_mut().leads = i.leads.to_vec();
            }
            ctors.extend(i.ctors.iter().map(|x| (Def::of_bits(x.0), FnId::at(x.1))));
            if !i.oimpls.is_empty() {
                g.oimpls.lock().unwrap().extend(i.oimpls.iter().map(|x| TImplId::at(x.0)));
                g.aliased.store(true, Relaxed);
            }
            if !i.binders.is_empty() {
                g.binders.lock().unwrap().extend(
                    i.binders
                        .chunks(2)
                        .map(|x| (Bound { tr: Asks::of_bits(x[0].0), args: Ty::of_bits(x[0].1) }, x[1].0)),
                );
            }
            if !i.kdefs.is_empty() {
                g.kdefs
                    .lock()
                    .unwrap()
                    .extend(i.kdefs.iter().map(|x| (ConstId::at(x.0), ATyId::at(x.1))));
                g.aliased.store(true, Relaxed);
            }
            g.crates.get_mut().push(i.krate.clone());
            if !i.files.cuts.is_empty() {
                g.files.old.get_mut().push(One::new(Libs::new(i.files)));
            }
        }
        Ok(())
    }
}
impl G {
    /// Are there fns declared in `extern` blocks?
    fn externs(&self) -> bool {
        self.has_externs.peek()
            || self.own_fns().any(|f| {
                let x = &self.fns[f];
                !x.has_body() && x.home.is_own() && self.meant(f).is_none()
            })
    }
    /// The crate that has the token at `q`, or whose macros made it.
    pub fn crate_at(&self, q: u32) -> &Crate {
        let q = if crate::mac::in_prelude(q) { 0 } else { q };
        let l = &*self.crates;
        if self.win.no != 0 {
            let no = self.crate_of_token(q);
            if let Some(c) = (no != 0).then(|| self.crate_number(no)).flatten() {
                return c;
            }
        }
        l.iter()
            .rfind(|c| {
                (self.win.no == 0 || crate::shared::crate_of_row(c.root) == 0)
                    && if q >= X0 { c.xtok <= q } else { c.tok <= q }
            })
            .unwrap_or(&l[0])
    }
}
thread_local! {
    /// The root of the crate whose code this thread compiles, if that is not the one being compiled: `cfg` in its
    /// bodies asks for this.
    static AWAY: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
/// `f()`, for a crate that reads something of its own, whatever this thread was doing.
pub fn at_home<R>(f: impl FnOnce() -> R) -> R {
    struct Back(u32, bool);
    impl Drop for Back {
        fn drop(&mut self) {
            AWAY.set(self.0);
            crate::glob::show(self.1);
        }
    }
    let _back = Back(AWAY.replace(0), crate::glob::show(false));
    f()
}
/// The next work of this thread is for the crate that is compiled.
pub fn come_back() {
    AWAY.set(0);
}
pub fn away() -> u32 {
    AWAY.get()
}
/// `f()`, on behalf of the crate with module `m`. It checks a body, for which opaque types stay what they are.
pub fn within<R>(g: &G, m: u32, f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            crate::glob::show(self.0);
        }
    }
    let _back = Back(crate::glob::show(false));
    in_text_of(g, m, f)
}
/// `f()`, which reads text of the crate with module `m`: a `cfg` there asks for the features of that crate.
pub fn in_text_of<R>(g: &G, m: u32, f: impl FnOnce() -> R) -> R {
    struct Back(u32);
    impl Drop for Back {
        fn drop(&mut self) {
            AWAY.set(self.0);
        }
    }
    let r = g.crate_of(m);
    let _back = Back(AWAY.replace(if r == g.root.peek() { 0 } else { r }));
    f()
}
