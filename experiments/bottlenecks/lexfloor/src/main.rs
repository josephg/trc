//! Lexer floor: core's lexer, ablations of it, and a mispredict-avoiding batch design producing the same
//! tokens. usage: lexfloor file.rs [reps]     (aarch64 macOS; counts via thread_selfcounts)
#![allow(dead_code)]
#[path = "../../../../core/src/lex.rs"] mod lex;
#[path = "../../../../core/src/prof.rs"] mod prof;
#[path = "../../../../core/src/util.rs"] mod util;
use lex::{k, key_of, s, tok, Syms, NKW};
use std::arch::aarch64::*;
use util::*;

/// Bitmaps of one 64-byte block: identifier bytes, whitespace, newline, '/', quotes.
#[inline(always)]
unsafe fn classify(p: *const u8) -> (u64, u64, u64, u64, u64) {
    const LO: [u8; 16] = [5, 7, 7, 7, 7, 7, 7, 7, 7, 7, 6, 2, 2, 2, 2, 10];
    const HI: [u8; 16] = [0, 0, 0, 1, 2, 12, 2, 4, 0, 0, 0, 0, 0, 0, 0, 0];
    let v = vld1q_u8_x4(p);
    let (lo, hi, m) = (vld1q_u8(LO.as_ptr()), vld1q_u8(HI.as_ptr()), vdupq_n_u8(15));
    let bit = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
    let id = |x| vtstq_u8(vqtbl1q_u8(lo, vandq_u8(x, m)), vqtbl1q_u8(hi, vshrq_n_u8::<4>(x)));
    let ws = |x| vcleq_u8(vsubq_u8(x, vdupq_n_u8(1)), vdupq_n_u8(31));
    let eq = |x, c| vceqq_u8(x, vdupq_n_u8(c));
    let q = |x| vorrq_u8(eq(x, b'"'), eq(x, b'\''));
    let mask = |a, b, c, d| {
        let s = vpaddq_u8(vpaddq_u8(vandq_u8(a, bit), vandq_u8(b, bit)), vpaddq_u8(vandq_u8(c, bit), vandq_u8(d, bit)));
        vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(s, s)))
    };
    (mask(id(v.0), id(v.1), id(v.2), id(v.3)), mask(ws(v.0), ws(v.1), ws(v.2), ws(v.3)), mask(eq(v.0, 10), eq(v.1, 10), eq(v.2, 10), eq(v.3, 10)),
     mask(eq(v.0, b'/'), eq(v.1, b'/'), eq(v.2, b'/'), eq(v.3, b'/')), mask(q(v.0), q(v.1), q(v.2), q(v.3)))
}

// Kind of a byte pair: ROW[c] (0 = identifier byte, 1..=6 brackets) and COL[d] index KIND, giving kind | length << 6.
const R3: u16 = 1 << 15; // may be a three-character operator
const fn build() -> ([u8; 256], [u8; 256], [u16; 256]) {
    let mut row = [0u8; 256]; let mut col = [0u8; 256]; let mut kd = [0u16; 256];
    let cs = b"(){}[],;:.#@=*/%+-&^|<>!\"'";
    let one = [k::LP, k::RP, k::LC, k::RC, k::LB, k::RB, k::COMMA, k::SEMI, k::COLON, k::DOT, k::HASH, k::AT, k::EQ, k::STAR, k::SLASH, k::PCT, k::PLUS, k::MINUS, k::AND, k::XOR, k::OR, k::LT, k::GT, k::BANG, k::STR, k::CHAR];
    let ds = b"=>&|<:."; let mut i = 0; while i < 7 { col[ds[i] as usize] = i as u8 + 1; i += 1; }
    let mut r = 0;
    while r < cs.len() { row[cs[r] as usize] = r as u8 + 1; let mut d = 0; while d < 8 { kd[(r + 1) * 8 + d] = one[r] as u16 | 1 << 6; d += 1; } r += 1; }
    macro_rules! two { ($c:literal, $d:literal, $k:ident) => { kd[row[$c as usize] as usize * 8 + col[$d as usize] as usize] = k::$k as u16 | 2 << 6; } }
    two!(b'=', b'=', EQEQ); two!(b'!', b'=', NE); two!(b'+', b'=', ADDEQ); two!(b'*', b'=', MULEQ); two!(b'%', b'=', REMEQ); two!(b'^', b'=', XOREQ); two!(b'&', b'=', ANDEQ); two!(b'|', b'=', OREQ); two!(b'-', b'=', SUBEQ); two!(b'<', b'=', LE); two!(b'>', b'=', GE); two!(b'/', b'=', DIVEQ);
    two!(b'&', b'&', ANDAND); two!(b'|', b'|', OROR); two!(b':', b':', PATH); two!(b'-', b'>', ARROW); two!(b'=', b'>', FATARROW);
    two!(b'<', b'<', SHL); two!(b'>', b'>', SHR); two!(b'.', b'.', DOT2);
    let q = [(b'<', b'<'), (b'>', b'>'), (b'.', b'.')]; let mut i = 0; while i < 3 { kd[row[q[i].0 as usize] as usize * 8 + col[q[i].1 as usize] as usize] |= R3; i += 1; }
    (row, col, kd)
}
static T: ([u8; 256], [u8; 256], [u16; 256]) = build();

const W: usize = 64; // blocks per window
struct Buf { offs: Vec<u32>, idx: Vec<u32>, runs: Vec<(u32, u32)>, ends: Vec<u32>, br: Vec<u32>, ids: Vec<(u32, u32, u64)>, nums: Vec<(u32, u32, u64)>, strs: Vec<u32> }
fn wordc(c: u8) -> bool { c.is_ascii_alphanumeric() || c == b'_' }

/// Slow path for a block holding a slash or quote: (bits to erase, starts to keep, position up to which text is consumed).
#[inline(never)]
fn special(src: &[u8], base: usize, mut from: usize, nl: u64, m0: u64, strs: &mut Vec<u32>) -> (u64, u64, usize) {
    let (mut kill, mut keep) = (0u64, 0u64);
    let hi = |b: usize| if b >= 64 { 0 } else { !0u64 << b };
    loop {
        let m = m0 & hi(from);
        if m == 0 { return (kill, keep, base); }
        let b = m.trailing_zeros() as usize; let p = base + b; let (c, d) = (src[p], src[p + 1]);
        let byte = p > 0 && src[p - 1] == b'b' && !(p > 1 && wordc(src[p - 2]));
        let mut start = b;
        let end = if c == b'/' && d == b'/' {
            let n = nl & hi(b);
            if n != 0 { base + n.trailing_zeros() as usize } else { let mut q = base + 64; loop { if q + 192 > src.len() { break src.len() - 256; } let n = unsafe { classify(src.as_ptr().add(q)).2 }; if n != 0 { break q + n.trailing_zeros() as usize; } q += 64; } }
        } else if c == b'/' && d == b'*' { let (mut dep, mut q) = (1, p + 2); while dep > 0 { if src[q] == b'*' && src[q + 1] == b'/' { dep -= 1; q += 2 } else if src[q] == b'/' && src[q + 1] == b'*' { dep += 1; q += 2 } else { q += 1 } } q }
        else if c == b'/' { from = b + 1; continue; }
        else {
            strs.push((p - byte as usize) as u32); if !byte { keep |= 1 << b; start = b + 1; }
            if c == b'"' { let mut q = p + 1; loop { match src[q] { b'"' => break q + 1, b'\\' => q += 2, _ => q += 1 } } }
            else if !byte && wordc(d) && !d.is_ascii_digit() && src[p + 2] != b'\'' { let mut q = p + 1; while wordc(src[q]) { q += 1; } q }
            else { lex::char_lit(src, p + 1).ok().unwrap().1 + 1 }
        };
        kill |= hi(start) & !hi(end - base);
        if end - base >= 64 { return (kill, keep, end); }
        from = end - base;
    }
}

#[inline(never)]
fn batch<const STAGE: u32>(src: &[u8], len: usize, out: *mut u32, syms: &Syms, bf: &mut Buf) -> usize { unsafe {
    let sp = src.as_ptr();
    let (mut n, mut nruns, mut nends, mut skip) = (0usize, 0usize, 0usize, 0u32);
    let mut prev = 0u64; let mut consumed = 0usize; let mut stack = vec![0u32; 65536]; let mut depth = 1usize; let mut bad = 0u32;
    let (offs, idx, runs, ends, br, ids, nums) = (bf.offs.as_mut_ptr(), bf.idx.as_mut_ptr(), bf.runs.as_mut_ptr(), bf.ends.as_mut_ptr(), bf.br.as_mut_ptr(), bf.ids.as_mut_ptr(), bf.nums.as_mut_ptr());
    let mut base = 0;
    while base < len {
        // 1. Bitmaps to offsets of token starts and of identifier ends.
        let stop = (base + W * 64).min(len); let mut m = 0usize;
        bf.strs.clear();
        while base < stop {
            let (mut id, ws, nl, sl, qu) = classify(sp.add(base));
            let mut alive = !0u64; let mut keep = 0;
            if consumed > base { alive = if consumed - base >= 64 { 0 } else { !0 << (consumed - base) }; }
            if base + 64 > len { alive &= !0 >> (base + 64 - len); }
            if (sl | qu) & alive != 0 { let (kl, kp, c) = special(src, base, consumed.saturating_sub(base), nl, sl | qu, &mut bf.strs); alive &= !kl; keep = kp; consumed = consumed.max(c); }
            id &= alive;
            let run = id << 1 | prev; prev = id >> 63;
            let mut st = !ws & !(id & run) & alive | keep;
            let mut en = !id & run;
            let (c, e) = (st.count_ones() as usize, en.count_ones() as usize);
            let mut p = offs.add(m); let b32 = base as u32;
            macro_rules! put8 { ($p:expr, $b:expr) => { for i in 0..8 { *$p.add(i) = b32 + $b.trailing_zeros(); $b &= $b.wrapping_sub(1); } } }
            put8!(p, st); if c > 8 { p = p.add(8); put8!(p, st); if c > 16 { p = p.add(8); while st != 0 { *p = b32 + st.trailing_zeros(); p = p.add(1); st &= st - 1; } } }
            let mut p = ends.add(nends);
            put8!(p, en); if e > 8 { p = p.add(8); while en != 0 { *p = b32 + en.trailing_zeros(); p = p.add(1); en &= en - 1; } }
            m += c; nends += e; base += 64;
        }
        if STAGE < 2 { n += m; nends = 0; continue; }
        // 2. Every token: kind from its first two bytes, without branching on the kind.
        let mut nb = 0usize;
        for i in 0..m {
            let o = *offs.add(i); let c = *sp.add(o as usize); let d = *sp.add(o as usize + 1);
            let r = *T.0.get_unchecked(c as usize); let mut kd = *T.2.get_unchecked(r as usize * 8 + *T.1.get_unchecked(d as usize) as usize);
            let live = (o >= skip) as usize;
            if kd & R3 != 0 && live != 0 { kd &= !R3; if *sp.add(o as usize + 2) == b'=' { kd = match c { b'<' => k::SHLEQ, b'>' => k::SHREQ, _ => k::DOT2EQ } as u16 | 3 << 6; } }
            *out.add(n) = kd as u32 & 63; *idx.add(i) = n as u32;
            *runs.add(nruns) = (n as u32, o); nruns += (r == 0) as usize;
            *br.add(nb) = n as u32; nb += (r.wrapping_sub(1) < 6) as usize & live;
            skip = if live != 0 { o + (kd as u32 >> 6) } else { skip };
            n += live;
        }
        if STAGE < 3 { nruns = 0; nends = 0; continue; }
        // 3. Identifier runs whose end is known: key, then split into names and numbers.
        let have = nruns.min(nends); let (mut ni, mut nn) = (0usize, 0usize);
        for i in 0..have {
            let (t, o) = *runs.add(i); let l = *ends.add(i) - o;
            let w = (sp.add(o as usize) as *const u64).read_unaligned();
            let key = if l <= 8 { w & (!0u64 >> (64 - 8 * l)) } else { key_of(src, o as usize, l as usize) };
            let dg = (w as u8 <= b'9') as usize;
            *ids.add(ni) = (t, o, key); ni += 1 - dg; *nums.add(nn) = (t, o | l.min(15) << 28, key); nn += dg;
        }
        for i in have..nruns { *runs.add(i - have) = *runs.add(i); } for i in have..nends { *ends.add(i - have) = *ends.add(i); }
        nruns -= have; nends -= have;
        if STAGE < 4 { continue; }
        // 4. Names.
        for i in 0..ni { let (t, o, key) = *ids.add(i); let id = syms.intern(key, o); *out.add(t as usize) = id << 6 | (k::IDENT + (id < NKW) as u32); }
        if STAGE < 5 { continue; }
        // 5. Numbers: up to seven plain digits are converted without a loop.
        for i in 0..nn {
            let (t, ol, key) = *nums.add(i); let l = ol >> 28; let o = (ol & 0xfff_ffff) as usize;
            let mask = !0u64 >> (64 - 8 * l.clamp(1, 8)); let x = key ^ 0x3030_3030_3030_3030 & mask;
            let plain = x & 0xf0f0_f0f0_f0f0_f0f0 == 0 && x.wrapping_add(0x0606_0606_0606_0606 & mask) & 0xf0f0_f0f0_f0f0_f0f0 == 0;
            *out.add(t as usize) = if l < 8 && plain {
                let y = x << (64 - 8 * l); let y = (y.wrapping_mul(10)).wrapping_add(y >> 8);
                let v = ((y & 0xff_0000_00ff).wrapping_mul(0x000F_4240_0000_0064).wrapping_add((y >> 16 & 0xff_0000_00ff).wrapping_mul(0x0000_2710_0000_0001))) >> 32;
                tok(k::INT, v as u32)
            } else { let mut e = o; while wordc(src[e]) { e += 1; } tok(k::INTBIG, syms.intern(key_of(src, o, e - o), o as u32)) };
        }
        // 6. Strings, characters, lifetimes (rare).
        for &o in &bf.strs {
            let p = o as usize; let j = std::slice::from_raw_parts(offs, m).partition_point(|x| *x < o); if j == m { panic!("literal at window edge") }
            let isb = src[p] == b'b'; let q = p + isb as usize;
            *out.add(*idx.add(j) as usize) = if src[q] == b'"' { let mut e = q + 1; loop { match src[e] { b'"' => break, b'\\' => e += 2, _ => e += 1 } } tok(if isb { k::BSTR } else { k::STR }, syms.intern(key_of(src, p, e + 1 - p) | 1 << 63, o)) }
                else if !isb && wordc(src[p + 1]) && !src[p + 1].is_ascii_digit() && src[p + 2] != b'\'' { let mut e = p + 1; while wordc(src[e]) { e += 1; } tok(k::LIFE, syms.intern(key_of(src, p + 1, e - p - 1), o + 1)) }
                else { tok(if isb { k::BYTE } else { k::CHAR }, lex::char_lit(src, q + 1).ok().unwrap().0) };
        }
        // 7. Brackets: every one writes its opener.
        for i in 0..nb {
            let t = *br.add(i); let kd = *out.add(t as usize) & 63; let close = (kd >= k::RP) as usize;
            stack[depth] = t; let o = stack[depth - close]; let ok = kd - 3 * close as u32;
            bad |= (*out.add(o as usize) & 63) ^ ok; *out.add(o as usize) = ok | (t - o) << 6;
            depth = depth + 1 - 2 * close;
        }
    }
    if STAGE < 5 { return n; }
    assert!(bad == 0 && depth == 1, "brackets {bad} {depth}");
    *out.add(n) = k::EOF; n
} }

#[inline(always)]
unsafe fn classify3(p: *const u8) -> (u64, u64, u64) { let x = classify(p); (x.0, x.1, x.2) }
/// One pass like core's, but with a single unpredictable branch per token (name or number against the rest):
/// punctuation, pairs and brackets go through one table and one unconditional bracket step.
#[inline(never)]
fn hybrid(src: &[u8], len: usize, out: *mut u32, syms: &Syms) -> usize { unsafe {
    const OPEN: u32 = 1 << 9; const CLOSE: u32 = 1 << 10; const ODD: u32 = 1 << 11; // kind | two << 8 | flags
    static K2: [u32; 256] = { let mut t = [0u32; 256]; let mut i = 0; while i < 256 { let k0 = T.2[i] as u32; let r = i / 8; let two = (k0 >> 6 & 7 == 2) as u32;
        t[i] = k0 & 63 | two << 8 | if r == 1 || r == 3 || r == 5 { OPEN } else if r == 2 || r == 4 || r == 6 { CLOSE } else { 0 } | if k0 as u16 & R3 != 0 || r == 15 || r == 25 || r == 26 || r == 0 { ODD } else { 0 }; i += 1; } t };
    let sp = src.as_ptr(); let mut n = 0usize; let mut stack = vec![0u32; 65536]; let mut depth = 1usize; let mut bad = 0u32;
    let mut base = 0usize; let mut prev = 0u64; let mut from = 0usize; // text before `from` is consumed
    while base < len {
        let (id, ws, nl) = classify3(sp.add(base));
        let mut st = !ws & !(id & (id << 1 | prev)); prev = id >> 63;
        if from > base { if from - base >= 64 { base += 64; continue; } st &= !0 << (from - base); }
        if base + 64 > len { st &= !0 >> (base + 64 - len); }
        while st != 0 {
            let off = st.trailing_zeros() as usize; let o = base + off; let p = sp.add(o); let c = *p;
            let r = *T.0.get_unchecked(c as usize) as usize;
            if r == 0 {
                st &= st - 1;
                let mut l = (!(id >> off)).trailing_zeros() as usize;
                if off + l >= 64 { l = 64 - off; while wordc(*p.add(l)) { l += 1; } }
                if c > b'9' {
                    // Key of up to 16 bytes without a branch on the length.
                    let w = (p as *const u64).read_unaligned(); let w2 = (p.add(8) as *const u64).read_unaligned();
                    let m1 = if l >= 8 { !0 } else { !(!0u64 << (8 * l as u32 & 63)) }; let l2 = l.saturating_sub(8); let m2 = if l2 >= 8 { !0 } else { !(!0u64 << (8 * l2 as u32 & 63)) };
                    let h = mix(w ^ 0xa076_1d64_78bd_642f ^ l as u64, (w2 & m2) ^ 0xe703_7ed1_a0b4_28db) | 1 << 63;
                    let mut key = if l <= 8 { w & m1 } else { h };
                    if l > 16 { key = key_of(src, o, l); }
                    if c == b'b' && l == 1 && matches!(*p.add(1), b'"' | b'\'') { let (t, e) = literal(src, o, syms); *out.add(n) = t; n += 1; from = e; if e - base >= 64 { st = 0; } else { st &= !0 << (e - base); } continue; }
                    let i = syms.intern(key, o as u32); *out.add(n) = i << 6 | (k::IDENT + (i < NKW) as u32);
                } else {
                    let mut v = 0u64; let mut q = 0; while q < l && (*p.add(q)).is_ascii_digit() { v = v.wrapping_mul(10).wrapping_add((*p.add(q) - b'0') as u64); q += 1; }
                    *out.add(n) = if q == l && l < 8 { tok(k::INT, v as u32) } else { tok(k::INTBIG, syms.intern(key_of(src, o, l), o as u32)) };
                }
                n += 1;
                continue;
            }
            let d = *p.add(1); let x = *K2.get_unchecked(r * 8 + *T.1.get_unchecked(d as usize) as usize);
            if x & ODD != 0 {
                if c == b'/' && (d == b'/' || d == b'*') {
                    if d == b'/' { let m = nl & !0 << off; if m != 0 { st &= !0 << m.trailing_zeros(); continue; } let mut q = base + 64; loop { let m = classify3(sp.add(q)).2; if m != 0 { from = q + m.trailing_zeros() as usize; break; } q += 64; if q >= len { from = len; break; } } st = 0; continue; }
                    let (mut dep, mut q) = (1, o + 2); while dep > 0 { if src[q] == b'*' && src[q + 1] == b'/' { dep -= 1; q += 2 } else if src[q] == b'/' && src[q + 1] == b'*' { dep += 1; q += 2 } else { q += 1 } }
                    from = q; if q - base >= 64 { st = 0; } else { st &= !0 << (q - base); } continue;
                }
                if c == b'"' || c == b'\'' { let (t, e) = literal(src, o, syms); *out.add(n) = t; n += 1; from = e; if e - base >= 64 { st = 0; } else { st &= !0 << (e - base); } continue; }
                if x >> 8 & 1 != 0 && *p.add(2) == b'=' && c != b'/' { *out.add(n) = match c { b'<' => k::SHLEQ, b'>' => k::SHREQ, _ => k::DOT2EQ }; n += 1; from = o + 3; if off + 3 >= 64 { st = 0; } else { st &= !0 << (off + 3); } continue; }
            }
            let kd = x & 63; let two = (x >> 8 & 1) as u64; let close = (x >> 10 & 1) as usize; let open = (x >> 9 & 1) as usize;
            st &= st - 1; st &= st.wrapping_sub(two); if off as u64 + two == 64 { from = o + 2; }
            *out.add(n) = kd; *stack.get_unchecked_mut(depth) = n as u32;
            let q = *stack.get_unchecked(depth - close); let ok = kd - 3 * close as u32;
            bad |= (*out.add(q as usize) & 63) ^ ok; *out.add(q as usize) = ok | (n as u32 - q) << 6;
            depth = depth + open - close; n += 1;
        }
        base += 64;
    }
    assert!(bad == 0 && depth == 1); *out.add(n) = k::EOF; n
} }
/// String, byte string, character, byte or lifetime at `o`: (token, end).
#[cold] #[inline(never)]
fn literal(src: &[u8], o: usize, syms: &Syms) -> (u32, usize) {
    let isb = src[o] == b'b'; let q = o + isb as usize;
    if src[q] == b'"' { let mut e = q + 1; loop { match src[e] { b'"' => break, b'\\' => e += 2, _ => e += 1 } } (tok(if isb { k::BSTR } else { k::STR }, syms.intern(key_of(src, o, e + 1 - o) | 1 << 63, o as u32)), e + 1) }
    else if !isb && wordc(src[o + 1]) && !src[o + 1].is_ascii_digit() && src[o + 2] != b'\'' { let mut e = o + 1; while wordc(src[e]) { e += 1; } (tok(k::LIFE, syms.intern(key_of(src, o + 1, e - o - 1), o as u32 + 1)), e) }
    else { let (v, e) = lex::char_lit(src, q + 1).ok().unwrap(); (tok(if isb { k::BYTE } else { k::CHAR }, v), e + 1) }
}

/// Like `batch`, but operator pairs and line comments are resolved in the bitmaps, so nothing per token
/// depends on the token before it.
#[inline(never)]
/// Unfinished: its tokens differ from core's (bracket distances), so it is not run.
#[allow(dead_code)]
fn batch2<const STAGE: u32>(src: &[u8], len: usize, out: *mut u32, syms: &Syms, bf: &mut Buf) -> usize { unsafe {
    // First characters of pairs, by (byte & 63): 1 = may precede '=', 2 = doubles, 4 = precedes '>'. Bytes that share
    // the low bits are told apart by the kind tables ('|' and '<' collide on purpose: both double and take '=').
    static PAIR: [u8; 64] = { let mut t = [0u8; 64]; let e = b"=!+*%^&|-<>/"; let mut i = 0; while i < e.len() { t[(e[i] & 63) as usize] |= 1; i += 1; } let e = b"&|:<>."; i = 0; while i < e.len() { t[(e[i] & 63) as usize] |= 2; i += 1; } t[b'-' as usize & 63] |= 4; t[b'=' as usize & 63] |= 4; t };
    let sp = src.as_ptr();
    let (mut n, mut nruns, mut nends) = (0usize, 0usize, 0usize);
    let (mut prev, mut incom, mut psec) = (0u64, 0u64, 0u64); let mut consumed = 0usize; let mut stack = vec![0u32; 65536]; let mut depth = 1usize; let mut bad = 0u32;
    let (offs, runs, ends, br, ids, nums) = (bf.offs.as_mut_ptr(), bf.runs.as_mut_ptr(), bf.ends.as_mut_ptr(), bf.br.as_mut_ptr(), bf.ids.as_mut_ptr(), bf.nums.as_mut_ptr());
    let mut base = 0;
    const LO: [u8; 16] = [5, 7, 7, 7, 7, 7, 7, 7, 7, 7, 6, 2, 2, 2, 2, 10]; const HI: [u8; 16] = [0, 0, 0, 1, 2, 12, 2, 4, 0, 0, 0, 0, 0, 0, 0, 0];
    let (lo, hi, m15, m63) = (vld1q_u8(LO.as_ptr()), vld1q_u8(HI.as_ptr()), vdupq_n_u8(15), vdupq_n_u8(63)); let pt = vld1q_u8_x4(PAIR.as_ptr());
    let bit = vreinterpretq_u8_u64(vdupq_n_u64(0x8040_2010_0804_0201));
    let mask = |a, b, c, d| { let s = vpaddq_u8(vpaddq_u8(vandq_u8(a, bit), vandq_u8(b, bit)), vpaddq_u8(vandq_u8(c, bit), vandq_u8(d, bit))); vgetq_lane_u64::<0>(vreinterpretq_u64_u8(vpaddq_u8(s, s))) };
    let id1 = |x| vtstq_u8(vqtbl1q_u8(lo, vandq_u8(x, m15)), vqtbl1q_u8(hi, vshrq_n_u8::<4>(x)));
    let eq = |x, c| vceqq_u8(x, vdupq_n_u8(c));
    let mut last = vdupq_n_u8(b' ');
    while base < len {
        let stop = (base + W * 64).min(len); let mut m = 0usize;
        bf.strs.clear();
        while base < stop {
            let v = vld1q_u8_x4(sp.add(base));
            let (p0, p1, p2, p3) = (vextq_u8::<15>(last, v.0), vextq_u8::<15>(v.0, v.1), vextq_u8::<15>(v.1, v.2), vextq_u8::<15>(v.2, v.3)); last = v.3;
            let (i0, i1, i2, i3) = (id1(v.0), id1(v.1), id1(v.2), id1(v.3));
            let mut id = mask(i0, i1, i2, i3);
            let ws = mask(vcleq_u8(v.0, vdupq_n_u8(32)), vcleq_u8(v.1, vdupq_n_u8(32)), vcleq_u8(v.2, vdupq_n_u8(32)), vcleq_u8(v.3, vdupq_n_u8(32)));
            let nl = mask(eq(v.0, 10), eq(v.1, 10), eq(v.2, 10), eq(v.3, 10));
            // Second character of an operator pair.
            let sec = |x, p, i| { let c = vandq_u8(vqtbl4q_u8(pt, vandq_u8(p, m63)), vcgtq_u8(p, vdupq_n_u8(32))); let c = vbicq_u8(c, id1(p)); let _ = i;
                vorrq_u8(vorrq_u8(vandq_u8(vtstq_u8(c, vdupq_n_u8(1)), eq(x, b'=')), vandq_u8(vtstq_u8(c, vdupq_n_u8(2)), vceqq_u8(x, p))), vandq_u8(vtstq_u8(c, vdupq_n_u8(4)), eq(x, b'>'))) };
            let mut se = mask(sec(v.0, p0, i0), sec(v.1, p1, i1), sec(v.2, p2, i2), sec(v.3, p3, i3));
            // Quotes, "/*", and "//" by its first byte.
            let od = |x, p| vorrq_u8(vceqq_u8(vandq_u8(x, vdupq_n_u8(0xfa)), vdupq_n_u8(0x22)), vandq_u8(eq(x, b'*'), eq(p, b'/')));
            let mut odd = mask(od(v.0, p0), od(v.1, p1), od(v.2, p2), od(v.3, p3));
            let ss = |x, p| vandq_u8(eq(x, b'/'), eq(p, b'/'));
            let com = mask(ss(v.0, p0), ss(v.1, p1), ss(v.2, p2), ss(v.3, p3));
            // `(x & 0xfa) == 0x22` is `"`, `'`, `&` and `#`-like bytes: keep the quotes only.
            if odd != 0 { let z = |x| vbicq_u8(vdupq_n_u8(255), vorrq_u8(eq(x, b'#'), eq(x, b'&'))); odd &= mask(z(v.0), z(v.1), z(v.2), z(v.3)); }
            let mut alive = !0u64; let mut keep = 0;
            if consumed > base { alive = if consumed - base >= 64 { 0 } else { !0 << (consumed - base) }; }
            if base + 64 > len { alive &= !0 >> (base + 64 - len); }
            // First line comment of the block: erase [start, newline) arithmetically.
            let c1 = (com >> 1 | incom) & alive; let x = c1 & c1.wrapping_neg(); let e = nl & x.wrapping_neg(); let e1 = e & e.wrapping_neg();
            let mut kill = e1.wrapping_sub(x); 
            // A comment whose first slash ended the previous block arrives as bit 0 of `com`.
            if (com & 1 != 0 && base > 0 && incom == 0) || (c1 & !kill & e1.wrapping_neg() != 0) || odd & !kill & alive != 0 {
                if incom != 0 { consumed = consumed.max(if e1 == 0 { base + 64 } else { base + e1.trailing_zeros() as usize }); }
                kill = 0;
                let sl = mask(eq(v.0, b'/'), eq(v.1, b'/'), eq(v.2, b'/'), eq(v.3, b'/')); let q = odd & !mask(vandq_u8(eq(v.0, b'*'), eq(p0, b'/')), vandq_u8(eq(v.1, b'*'), eq(p1, b'/')), vandq_u8(eq(v.2, b'*'), eq(p2, b'/')), vandq_u8(eq(v.3, b'*'), eq(p3, b'/')));
                let (kl, kp, c) = special(src, base, consumed.saturating_sub(base), nl, sl | q, &mut bf.strs); kill |= kl; keep = kp; if consumed > base { kill |= if consumed - base >= 64 { !0 } else { !(!0 << (consumed - base)) }; } consumed = consumed.max(c); incom = 0;
            } else if x != 0 && e == 0 {
                incom = 1; if src[base + 63] == b'/' && x >> 63 != 0 && src[base + 64] != b'/' { incom = 0; }
            } else { incom = 0; }
            alive &= !kill;
            id &= alive;
            let run = id << 1 | prev; prev = id >> 63;
            // Adjacent pair marks (`<<=`, `..=`, `===`): settle left to right.
            if se & (se << 1 | psec) & alive != 0 { let mut y = se & alive; let mut okk = 0u64; let mut lastp = if psec != 0 { 0i32 } else { -9 }; while y != 0 { let b = y.trailing_zeros() as i32; y &= y - 1; if b == lastp + 1 { let c = src[base + b as usize]; let a = src[base + b as usize - 1]; if !(c == b'=' && b >= 1 && matches!(a, b'<' | b'>' | b'.') && src[base + b as usize - 2] == a) { continue; } okk |= 1 << b; continue; } okk |= 1 << b; lastp = b; } se = okk; }
            psec = se >> 63;
            let mut st = !ws & !(id & run) & alive & !se | keep;
            let mut en = !id & run;
            let (c, e) = (st.count_ones() as usize, en.count_ones() as usize);
            let mut p = offs.add(m); let b32 = base as u32;
            macro_rules! put8 { ($p:expr, $b:expr) => { for i in 0..8 { *$p.add(i) = b32 + $b.trailing_zeros(); $b &= $b.wrapping_sub(1); } } }
            put8!(p, st); if c > 8 { p = p.add(8); put8!(p, st); if c > 16 { p = p.add(8); while st != 0 { *p = b32 + st.trailing_zeros(); p = p.add(1); st &= st - 1; } } }
            let mut p = ends.add(nends);
            put8!(p, en); if e > 8 { p = p.add(8); while en != 0 { *p = b32 + en.trailing_zeros(); p = p.add(1); en &= en - 1; } }
            m += c; nends += e; base += 64;
        }
        if STAGE < 2 { n += m; nends = 0; continue; }
        // Kinds.
        let mut nb = 0usize; let ob = out.add(n);
        for i in 0..m {
            let o = *offs.add(i); let c = *sp.add(o as usize); let d = *sp.add(o as usize + 1);
            let r = *T.0.get_unchecked(c as usize); let kd = *T.2.get_unchecked(r as usize * 8 + *T.1.get_unchecked(d as usize) as usize);
            *ob.add(i) = kd as u32 & 63;
            if kd & R3 != 0 && *sp.add(o as usize + 2) == b'=' { *ob.add(i) = match c { b'<' => k::SHLEQ, b'>' => k::SHREQ, _ => k::DOT2EQ }; }
            *runs.add(nruns) = ((n + i) as u32, o); nruns += (r == 0) as usize;
            *br.add(nb) = (n + i) as u32; nb += (r.wrapping_sub(1) < 6) as usize;
        }
        let first = n; n += m;
        if STAGE < 3 { nruns = 0; nends = 0; continue; }
        // Keys.
        let have = nruns.min(nends); let (mut ni, mut nn) = (0usize, 0usize);
        for i in 0..have {
            let (t, o) = *runs.add(i); let l = (*ends.add(i) - o) as usize; let q = sp.add(o as usize);
            let w = (q as *const u64).read_unaligned(); let w2 = (q.add(8) as *const u64).read_unaligned();
            static M: [u64; 17] = { let mut t = [!0u64; 17]; let mut i = 0; while i < 8 { t[i] = (1 << (8 * i)) - 1; i += 1; } t };
            let ls = l.min(16); let h = mix(w ^ 0xa076_1d64_78bd_642f ^ l as u64, (w2 & *M.get_unchecked(ls.saturating_sub(8))) ^ 0xe703_7ed1_a0b4_28db) | 1 << 63;
            let mut key = if l <= 8 { w & *M.get_unchecked(ls) } else { h }; if l > 16 { key = key_of(src, o as usize, l); }
            let dg = (w as u8 <= b'9') as usize;
            *ids.add(ni) = (t, o, key); ni += 1 - dg; *nums.add(nn) = (t, o | (l.min(15) as u32) << 28, key); nn += dg;
        }
        for i in have..nruns { *runs.add(i - have) = *runs.add(i); } for i in have..nends { *ends.add(i - have) = *ends.add(i); }
        nruns -= have; nends -= have;
        if STAGE < 4 { continue; }
        for i in 0..ni { let (t, o, key) = *ids.add(i); let id = syms.intern(key, o); *out.add(t as usize) = id << 6 | (k::IDENT + (id < NKW) as u32); }
        if STAGE < 5 { continue; }
        for i in 0..nn {
            let (t, ol, key) = *nums.add(i); let l = ol >> 28; let o = (ol & 0xfff_ffff) as usize;
            let mask = !0u64 >> (64 - 8 * l.clamp(1, 8)); let x = key ^ 0x3030_3030_3030_3030 & mask;
            let plain = x & 0xf0f0_f0f0_f0f0_f0f0 == 0 && x.wrapping_add(0x0606_0606_0606_0606 & mask) & 0xf0f0_f0f0_f0f0_f0f0 == 0;
            *out.add(t as usize) = if l < 8 && plain {
                let y = x << (64 - 8 * l); let y = (y.wrapping_mul(10)).wrapping_add(y >> 8);
                tok(k::INT, ((y & 0xff_0000_00ff).wrapping_mul(0x000F_4240_0000_0064).wrapping_add((y >> 16 & 0xff_0000_00ff).wrapping_mul(0x0000_2710_0000_0001)) >> 32) as u32)
            } else { let mut e = o; while wordc(src[e]) { e += 1; } tok(k::INTBIG, syms.intern(key_of(src, o, e - o), o as u32)) };
        }
        for &o in &bf.strs { let j = std::slice::from_raw_parts(offs, m).partition_point(|x| *x < o); assert!(j < m); *out.add(first + j) = literal(src, o as usize, syms).0; }
        for i in 0..nb {
            let t = *br.add(i); let kd = *out.add(t as usize) & 63; let close = (kd >= k::RP) as usize;
            stack[depth] = t; let o = stack[depth - close]; let ok = kd - 3 * close as u32;
            bad |= (*out.add(o as usize) & 63) ^ ok; *out.add(o as usize) = ok | (t - o) << 6;
            depth = depth + 1 - 2 * close;
        }
    }
    if STAGE < 5 { return n; }
    assert!(bad == 0 && depth == 1, "brackets {bad} {depth}");
    *out.add(n) = k::EOF; n
} }

/// Text of the name behind a symbol-valued token, to compare tables that number symbols differently.
fn text<'a>(src: &'a [u8], sy: &Syms, t: u32) -> &'a [u8] {
    let i = t >> 6; if i < s::NPRE { return lex::PRE[i as usize].as_bytes(); }
    let o = sy.names.raw_get(i) as usize; let mut e = o;
    if matches!(t & 63, k::STR | k::BSTR) { while src[e] != b'"' { e += 1; } e += 1; while src[e] != b'"' { if src[e] == b'\\' { e += 1; } e += 1; } } else { while wordc(src[e]) { e += 1; } }
    &src[o..e]
}
fn check(src: &[u8], ntok: usize, out: *mut u32, sy: &Syms, n2: usize, out2: *mut u32, sz: &Syms, name: &str) {
    let len = src.len() - 512;
    let mut pos = vec![]; lex::lex(src, 0, len, out, sy, Some(&mut pos), None).ok().unwrap();
    for i in 0..ntok.min(n2) { let (x, y) = unsafe { (*out.add(i), *out2.add(i)) };
        let named = matches!(x & 63, k::IDENT | k::KW | k::STR | k::BSTR | k::LIFE | k::INTBIG);
        if !(x & 63 == y & 63 && if named { text(src, sy, x) == text(src, sz, y) } else { x == y }) { let p = pos[i] as usize; panic!("token {i} differs: {} {} vs {} {} near {:?}", x & 63, x >> 6, y & 63, y >> 6, String::from_utf8_lossy(&src[p.saturating_sub(20)..p + 30])); } }
    assert_eq!(ntok, n2, "token counts differ");
    eprintln!("{name}: identical tokens");
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let reps: usize = a.get(2).map_or(7, |x| x.parse().unwrap());
    let mut v = std::fs::read(&a[1]).unwrap(); let len = v.len(); v.resize(len + 512, 0); let src: &[u8] = &v;
    let out = reserve((len + 4096) * 4) as *mut u32; let out2 = reserve((len + 4096) * 4) as *mut u32;
    let cap = W * 64 * 2 + 256;
    let mut bf = Buf { offs: Vec::with_capacity(cap), idx: Vec::with_capacity(cap), runs: Vec::with_capacity(cap), ends: Vec::with_capacity(cap), br: Vec::with_capacity(cap), ids: Vec::with_capacity(cap), nums: Vec::with_capacity(cap), strs: vec![] };
    let mut res: Vec<(&str, Vec<(u64, u64)>)> = vec![]; let mut ntok = 0;
    let mut keys: Vec<(u64, u32)> = vec![]; // recorded names, to time interning alone
    for r in 0..reps + 1 {
        macro_rules! run { ($n:literal, $e:expr) => {{ let s = prof::snap(); let x = $e; let e = prof::snap(); std::hint::black_box(&x); let v = (e.cp - s.cp + e.ce - s.ce, e.ip - s.ip + e.ie - s.ie); if r > 0 { match res.iter_mut().find(|x| x.0 == $n) { Some(x) => x.1.push(v), None => res.push(($n, vec![v])) } } x }}; }
        run!("read bytes", unsafe { let mut s = vdupq_n_u8(0); let mut i = 0; while i < len { let x = vld1q_u8_x4(src.as_ptr().add(i)); s = veorq_u8(s, veorq_u8(veorq_u8(x.0, x.1), veorq_u8(x.2, x.3))); i += 64; } vaddvq_u8(s) });
        run!("classify, 5 bitmaps", unsafe { let mut s = 0u64; let mut i = 0; while i < len { let x = classify(src.as_ptr().add(i)); s ^= x.0 ^ x.1 ^ x.2 ^ x.3 ^ x.4; i += 64; } s });
        let sy = Syms::new(len, 1);
        ntok = run!("core lexer", lex::lex(src, 0, len, out, &sy, None, None).ok().unwrap());
        run!("core lexer, table warm", lex::lex(src, 0, len, out, &sy, None, None).ok().unwrap());
        if r == 0 { let mut pos = vec![]; lex::lex(src, 0, len, out, &sy, Some(&mut pos), None).ok().unwrap(); for i in 0..ntok { let t = unsafe { *out.add(i) }; if t & 63 == k::IDENT || t & 63 == k::KW { let p = pos[i] as usize; let mut e = p; while wordc(src[e]) { e += 1; } keys.push((key_of(src, p, e - p), p as u32)); } } }
        run!("intern alone, table warm", { let mut s = 0; for &(k, o) in &keys { s ^= sy.intern(k, o); } s });
        run!("write tokens", unsafe { for i in 0..ntok / 4 { vst1q_u32(out2.add(i * 4), vdupq_n_u32(i as u32)); } });
        let sz = Syms::new(len, 1);
        let n2 = run!("batch lexer", batch::<9>(src, len, out2, &sz, &mut bf));
        run!("batch lexer, table warm", batch::<9>(src, len, out2, &sz, &mut bf));
        let sh = Syms::new(len, 1); let n3 = run!("hybrid lexer", hybrid(src, len, out2, &sh)); run!("hybrid lexer, table warm", hybrid(src, len, out2, &sh));
        if r == 0 { check(src, ntok, out, &sy, n3, out2, &sh, "hybrid"); }
        run!(" ..1 offsets", batch::<1>(src, len, out2, &sz, &mut bf));
        run!(" ..2 kinds", batch::<2>(src, len, out2, &sz, &mut bf));
        run!(" ..3 keys", batch::<3>(src, len, out2, &sz, &mut bf));
        run!(" ..4 names", batch::<4>(src, len, out2, &sz, &mut bf));
        batch::<9>(src, len, out2, &sz, &mut bf);
        if r == 0 {
            check(src, ntok, out, &sy, n2, out2, &sz, "batch");
            eprintln!("batch lexer output identical ({ntok} tokens, {} names, {} symbols)", keys.len(), sy.count());
        }
    }
    // The core lexer on short pieces, over and over: branch history learnt, everything in L1.
    let sy = Syms::new(len, 1);
    for want in [1usize << 10, 1 << 11, 1 << 12, 1 << 13, 1 << 14, 1 << 16, 1 << 18] {
        let (mut cy, mut ins, mut t) = (0, 0, 0);
        for piece in 0..12usize {
            let find = |mut p: usize| { while p < len && &src[p..p + 3] != b"\n}\n" { p += 1; } (p + 3).min(len) };
            let b = find(len / 13 * piece); let e = find(b + want); if e >= len { continue; }
            let rounds = (1 << 21) / want + 8;
            let mut go = |n: usize| { let mut x = 0; for _ in 0..n { let mut l = lex::Loose::default(); x = lex::lex(src, b, e, out, &sy, None, Some(&mut l)).ok().expect("piece"); } x };
            go(rounds / 2); let s = prof::snap(); let n = go(rounds); let f = prof::snap();
            cy += (f.cp - s.cp + f.ce - s.ce) / rounds as u64; ins += (f.ip - s.ip + f.ie - s.ie) / rounds as u64; t += n as u64;
        }
        println!("core lexer, {want:6}-byte pieces repeated: {:.2} cycles {:.2} instructions per token", cy as f64 / t as f64, ins as f64 / t as f64);
    }
    println!("{len} bytes, {ntok} tokens; per token: min cycles, median cycles, instructions ({reps} runs)");
    for (n, mut v) in res { v.sort(); let t = ntok as f64; println!("{n:26} {:6.2} {:6.2} {:6.2}   {:.2} cyc/byte", v[0].0 as f64 / t, v[v.len() / 2].0 as f64 / t, v[0].1 as f64 / t, v[0].0 as f64 / len as f64); }
}
