//! Prototype: a crate that has been read once, as a file that is mapped. It holds the tables of `G` as they are after signatures, each in pages of
//! its own, so that loading is a list of `mmap`s over the start of the tables; what the program adds goes behind. Numbers of modules, types, fns,
//! symbols and tokens are those of the image, so nothing in it changes. Hash tables stay as they are and are asked when the ones of the program
//! know nothing. Bodies stay tokens. No macros, statics or closures outside of bodies yet.
use crate::{glob::*, lex::*, util::*};
use std::os::fd::AsRawFd;

/// Sections start at multiples of this: no page is larger on the machines at hand.
const ALIGN: usize = 1 << 14;
const MAGIC: u64 = 0x3130_676d_6974_7364;
/// Where the text of an image's symbols is, counted from the source.
pub const TEXT: usize = 3 << 28;
#[repr(C)]
#[derive(Clone, Copy)]
struct Head { magic: u64, nsec: u64, ntok: u64, nsym: u64, symmask: u64, namemask: u64, flags: u64, nextern: u64, sec: [(u64, u64); 48], parts: [u64; 16] }
impl Head { fn none() -> Head { unsafe { std::mem::zeroed() } } }
/// What the program finds in place: lengths of tables, below which everything is the image's.
#[derive(Clone, Copy, Default)]
pub struct Base { pub fns: u32, pub consts: u32, pub adts: u32, pub traits: u32, pub timpls: u32, pub tok: u32, pub nsym: u32, pub dr: bool }

/// The tables, in the order of the sections, with how much of each is stored.
fn tables(g: &G, nsym: usize) -> Vec<(*mut u8, usize)> {
    fn t<T: Copy>(v: &VArr<T>, n: usize) -> (*mut u8, usize) { (unsafe { (v.raw() as *mut u8).sub(128) }, 128 + n * std::mem::size_of::<T>()) }
    let nt = g.tys.len();
    vec![t(&g.modules, g.modules.len()), t(&g.globs, g.globs.len()), t(&g.adts, g.adts.len()), t(&g.variants, g.variants.len()), t(&g.fields, g.fields.len()), t(&g.fns, g.fns.len()), t(&g.consts, g.consts.len()),
        t(&g.aliases, g.aliases.len()), t(&g.traits, g.traits.len()), t(&g.atys, g.atys.len()), t(&g.titems, g.titems.len()), t(&g.timpls, g.timpls.len()), t(&g.iitems, g.iitems.len()), t(&g.bounds, g.bounds.len()), t(&g.cands, g.cands.len()),
        t(&g.tys, nt), t(&g.tylist, g.tylist.len()), t(&g.gp, nt), t(&g.lay, nt), t(&g.appoff, nt), t(&g.offs, g.offs.len()), t(&g.nds, nt), t(&g.tsym, nsym), t(&g.patsym, nsym), t(&g.syms.names, nsym)]
}
/// Moves the tokens of all chunks together and changes every position in the tables accordingly. Returns the tokens.
fn pack(g: &G) -> Vec<u32> {
    let mut out: Vec<u32> = vec![k::EOF; 1]; // position 0 means "none"
    let mut map = vec![]; // first token of a chunk, its new place
    for (i, c) in g.chunks.iter().enumerate() { let b = c.0 + i; map.push((b as u32, out.len() as u32)); out.extend((b..b + c.2).map(|p| g.tok(p as u32))); }
    out.push(k::EOF);
    let f = |p: &mut u32| if *p != 0 { let i = map.partition_point(|m| m.0 <= *p) - 1; *p = *p - map[i].0 + map[i].1; };
    for i in NBF as usize..g.fns.len() { let x = g.fns.at(i); f(&mut x.sig); f(&mut x.body); f(&mut x.igt); f(&mut x.gt); }
    for i in 0..g.consts.len() { let x = g.consts.at(i); f(&mut x.tok); f(&mut x.igt); if x.np != 0 || !x.scalar || x.kind != 0 { (x.state, x.obj) = (0, 0); } }
    for i in 0..g.adts.len() { let x = g.adts.at(i); f(&mut x.tok); f(&mut x.gt); f(&mut x.wh); }
    for i in NBT as usize..g.traits.len() { let x = g.traits.at(i); f(&mut x.tok); f(&mut x.gt); }
    for i in 0..g.atys.len() { f(&mut g.atys.at(i).tok); }
    for i in 0..g.timpls.len() { f(&mut g.timpls.at(i).tok); }
    for i in 0..g.aliases.len() { f(&mut g.aliases.at(i).tok); }
    out
}
pub fn save(g: &G, path: &str) -> std::io::Result<()> {
    if g.syms.macs.load(std::sync::atomic::Ordering::Relaxed) { return Err(std::io::Error::other("macros are not supported in images")); }
    let toks = pack(g);
    let nsym = g.syms.count();
    // Text and keys of symbols, and a table of (upper half of the hash, id + 1).
    let mut text = vec![0u8; 1];
    let mut keys = vec![0u64; nsym];
    g.syms.each(|key, id| keys[id as usize] = key);
    for id in s::NPRE..nsym as u32 {
        let l = g.lit(id);
        let n = if l[0] == b'"' { skip_str(l, 0) } else if l[0] == b'b' && l[1] == b'"' { skip_str(l, 1) } else { Ok(l.iter().position(|c| !c.is_ascii_alphanumeric() && *c != b'_').unwrap()) }.unwrap_or(0);
        g.syms.names.set(id as usize, (TEXT + text.len()) as u32);
        text.extend(&l[..n]); text.push(0);
    }
    text.resize(text.len() + 256, 0);
    let cap = (nsym * 2).next_power_of_two();
    let mut tab = vec![0u64; cap];
    for (id, key) in keys.iter().enumerate() { let h = hash(*key); let mut i = h as usize & (cap - 1); while tab[i] != 0 { i = (i + 1) & (cap - 1); } tab[i] = h >> 32 << 32 | (id as u64 + 1); }
    let (names, namemask) = g.names.dump();
    let externs: Vec<u32> = (0..g.fns.len() as u32).filter(|f| { let f = &g.fns[*f as usize]; f.body == 0 && f.tr == 0 }).collect();
    let mut h = Head { magic: MAGIC, ntok: toks.len() as u64, nsym: nsym as u64, symmask: cap as u64 - 1, namemask: namemask as u64, flags: *g.dr as u64 | (*g.hc as u64) << 1 | (*g.adtb as u64) << 2, nextern: externs.len() as u64, ..Head::none() };
    let mut types = vec![];
    for i in 0..16 { h.parts[i] = types.len() as u64; types.extend(g.tymap.dump(i)); }
    fn b<T>(v: &[T]) -> &[u8] { unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, std::mem::size_of_val(v)) } }
    let own = tables(g, nsym);
    let mut l: Vec<&[u8]> = own.iter().map(|t| unsafe { std::slice::from_raw_parts(t.0, t.1) }).collect();
    l.extend([b(&toks), &text, b(&keys), b(&tab), names, b(&types), b(&externs)]);
    let mut f = vec![0u8; ALIGN];
    for x in &l { h.sec[h.nsec as usize] = (f.len() as u64, x.len() as u64); h.nsec += 1; f.extend_from_slice(x); f.resize(f.len().next_multiple_of(ALIGN), 0); }
    f[..std::mem::size_of::<Head>()].copy_from_slice(b(std::slice::from_ref(&h)));
    if std::env::var_os("SUBT").is_some() { let n = ["modules", "globs", "adts", "variants", "fields", "fns", "consts", "aliases", "traits", "atys", "titems", "timpls", "iitems", "bounds", "cands", "tys", "tylist", "gp", "lay", "appoff", "offs", "nds", "tsym", "patsym", "names", "TOKENS", "TEXT", "KEYS", "SYMTAB", "NAMES", "TYPES", "EXTERNS"]; for (n, x) in n.iter().zip(&l) { eprintln!("  {n:9} {:9} bytes", x.len()); } }
    let tmp = format!("{path}.{}", std::process::id());
    std::fs::write(&tmp, &f)?;
    std::fs::rename(&tmp, path)
}
/// How an image comes in: 0 mapped, 1 mapped with all pages (Linux), 2 read.
pub fn load(g: &G, path: &str) -> std::io::Result<()> {
    extern "C" { fn mmap(a: *mut u8, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8; fn pread(d: i32, b: *mut u8, n: usize, o: i64) -> isize; }
    let how: u32 = std::env::var("IMG").ok().and_then(|x| x.parse().ok()).unwrap_or(0);
    let (path, at0) = place(path);
    let f = std::fs::File::open(path)?;
    let mut h = Head::none();
    let bad = |m: &str| Err(std::io::Error::other(m));
    if unsafe { pread(f.as_raw_fd(), &raw mut h as *mut u8, std::mem::size_of::<Head>(), at0 as i64) } as usize != std::mem::size_of::<Head>() || h.magic != MAGIC { return bad("not an image"); }
    // Pages that nothing writes stay those of the file. `rw`: written pages become copies.
    let map = |to: *mut u8, i: usize, rw: bool| -> std::io::Result<()> {
        let (o, n) = (h.sec[i].0 + at0, h.sec[i].1);
        if n == 0 { return Ok(()); }
        if how == 2 { let mut at = 0; while at < n { let r = unsafe { pread(f.as_raw_fd(), to.add(at as usize), (n - at) as usize, (o + at) as i64) }; if r <= 0 { return Err(std::io::Error::last_os_error()); } at += r as u64; } return Ok(()); }
        let p = unsafe { mmap(to, (n as usize).next_multiple_of(ALIGN), if rw { 3 } else { 1 }, 2 | 0x10 | if how == 1 && cfg!(target_os = "linux") { 0x8000 } else { 0 }, f.as_raw_fd(), o as i64) };
        if p as isize == -1 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
    };
    let t = tables(g, 0);
    for (i, x) in t.iter().enumerate() { map(x.0, i, true)?; }
    let n = t.len();
    map(g.toks as *mut u8, n, false)?;
    let src = g.src.as_ptr() as *mut u8;
    map(unsafe { src.add(TEXT) }, n + 1, false)?;
    let fresh = |i: usize| -> std::io::Result<*mut u8> { let p = reserve(h.sec[i].1 as usize + 2 * ALIGN); let p = unsafe { p.add(p.align_offset(ALIGN)) }; map(p, i, false)?; Ok(p) };
    let (keys, tab, names, types, ext) = (fresh(n + 2)?, fresh(n + 3)?, fresh(n + 4)?, fresh(n + 5)?, fresh(n + 6)?);
    unsafe {
        let nsym = h.nsym as usize;
        g.syms.get_mut().stand_on(std::slice::from_raw_parts(keys as *const u64, nsym), std::slice::from_raw_parts(tab as *const u64, h.symmask as usize + 1));
        g.names.get_mut().stand_on(names as *mut NameSlot, h.namemask as usize, [g.modules.len() as u32, g.traits.len() as u32, g.tys.len() as u32, 0]);
        g.tymap.stand_on(std::array::from_fn(|i| (types as *mut u64).add(h.parts[i] as usize)));
        *g.externs.get_mut() = std::slice::from_raw_parts(ext as *const u32, h.nextern as usize);
        *g.base.get_mut() = Base { fns: g.fns.len() as u32, consts: g.consts.len() as u32, adts: g.adts.len() as u32, traits: g.traits.len() as u32, timpls: g.timpls.len() as u32, tok: 0, nsym: nsym as u32, dr: h.flags & 1 != 0 };
    }
    (*g.dr.get_mut(), *g.hc.get_mut(), *g.adtb.get_mut()) = (h.flags & 1 != 0, h.flags & 2 != 0, h.flags & 4 != 0);
    Ok(())
}
/// Tokens in the image, without reading more than its head.
pub fn tokens(path: &str) -> std::io::Result<usize> {
    use std::io::{Read, Seek};
    let (path, at) = place(path);
    let mut f = std::fs::File::open(path)?; f.seek(std::io::SeekFrom::Start(at))?;
    let mut b = [0u8; 24]; f.read_exact(&mut b)?;
    if u64::from_le_bytes(b[..8].try_into().unwrap()) != MAGIC { return Err(std::io::Error::other("not an image")); }
    Ok(u64::from_le_bytes(b[16..].try_into().unwrap()) as usize)
}
#[inline]
pub fn hash(key: u64) -> u64 { let h = key.wrapping_mul(0x9E37_79B9_7F4A_7C15); h ^ h >> 29 }
/// `FILE@OFFSET`: an image within a file, such as the compiler's own.
fn place(p: &str) -> (&str, u64) { p.rsplit_once('@').and_then(|(a, b)| Some((a, b.parse().ok()?))).unwrap_or((p, 0)) }
