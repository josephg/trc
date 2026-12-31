//! wasm32: calls of `simd_*` intrinsics and of LLVM's names in core_arch that are one instruction of `simd128` or
//! `relaxed-simd`, as neon.rs has them for arm64. Vectors are in memory here as well: operands are loaded onto the
//! stack, and the result is stored. What has no line here is a call of the fn in lib/simd.rs.
use crate::{
    glob::*,
    ir::*,
    neon::*,
    wasm::{od, wt, Opd, Wasm, I32},
};

/// The kinds of the operands (v: 16 bytes; h: 8, into the lower half; n: a number; s: a number that all lanes are) in
/// the order of the instruction, each with its place, and its number.
type Row = (&'static [(char, usize)], u32);
const V: &[(char, usize)] = &[('v', 0)];
const VV: &[(char, usize)] = &[('v', 0), ('v', 1)];
const VVV: &[(char, usize)] = &[('v', 0), ('v', 1), ('v', 2)];
const H: &[(char, usize)] = &[('h', 0)];
const N: &[(char, usize)] = &[('n', 0)];
const VS: &[(char, usize)] = &[('v', 0), ('s', 1)];
/// An instruction of the first memory, not of vectors.
const PLAIN: u32 = 1 << 16;
const SEL: &[(char, usize)] = &[('v', 1), ('v', 2), ('v', 0)];

/// A name of LLVM's.
fn llvm(n: &str) -> Option<Row> {
    let n = n.strip_prefix("llvm.")?;
    let Some(n) = n.strip_prefix("wasm.") else {
        return Some((
            if n.starts_with('n') { V } else { VV },
            match n {
                "maximum.v4f32" => 233,
                "minimum.v4f32" => 232,
                "maximum.v2f64" => 245,
                "minimum.v2f64" => 244,
                "nearbyint.v4f32" => 106,
                "nearbyint.v2f64" => 148,
                _ => return None,
            },
        ));
    };
    let (n, lg) = match n.rsplit_once('.') {
        Some((h, "v16i8")) => (h, 0),
        Some((h, "v8i16")) => (h, 1),
        Some((h, "v4i32" | "v4f32")) => (h, 2),
        Some((h, "v2i64" | "v2f64")) => (h, 3),
        _ => (n, 0),
    };
    Some(match n {
        "anytrue" => (V, 83),
        "alltrue" => (V, 99 + 32 * lg),
        "bitmask" => (V, 100 + 32 * lg),
        "bitselect" => (VVV, 82),
        "swizzle" => (VV, 14),
        "avgr.unsigned" => (VV, 123 + 32 * lg),
        "q15mulr.sat.signed" => (VV, 130),
        "dot" => (VV, 186),
        "extadd.pairwise.signed" => (V, 122 + 2 * lg),
        "extadd.pairwise.unsigned" => (V, 123 + 2 * lg),
        "relaxed.swizzle" => (VV, 0x100),
        "relaxed.trunc.signed" => (V, 0x101),
        "relaxed.trunc.unsigned" => (V, 0x102),
        "relaxed.trunc.signed.zero" => (V, 0x103),
        "relaxed.trunc.unsigned.zero" => (V, 0x104),
        "relaxed.madd" => (VVV, 0x101 + 2 * lg),
        "relaxed.nmadd" => (VVV, 0x102 + 2 * lg),
        "relaxed.laneselect" => (VVV, 0x109 + lg),
        "relaxed.min" => (VV, 0x109 + 2 * lg),
        "relaxed.max" => (VV, 0x10a + 2 * lg),
        "memory.size.i32" => (&[], PLAIN | 0x3f),
        "memory.grow.i32" => (&[('n', 1)], PLAIN | 0x40),
        "relaxed.q15mulr.signed" => (VV, 0x111),
        "relaxed.dot.i8x16.i7x16.signed" => (VV, 0x112),
        "relaxed.dot.i8x16.i7x16.add.signed" => (VVV, 0x113),
        _ => return None,
    })
}
/// Has a call of LLVM's `n` code here?
pub fn knows(n: &str) -> bool {
    llvm(n).is_some()
}

/// Of a vector: the size of its lanes as a power of two, are they signed, have they a point, its size.
fn shape(g: &G, t: Ty) -> Option<(u32, bool, bool, u32)> {
    let (e, n) = g.vector(t)?;
    let k = g.layout(e).kind;
    let z = n << (k & 3);
    if k == 0 || z != g.layout(t).size {
        return None;
    }
    Some((k as u32 & 3, k & 4 != 0, k & FL != 0, z))
}
fn row(g: &G, name: &str, ps: &[Ty], ret: Ty) -> Option<Row> {
    if name == "simd_splat" {
        let (lg, _, fl, z) = shape(g, ret)?;
        return (z == 16).then_some((N, if fl { 17 + lg } else { 15 + lg }));
    }
    let (lg, sg, fl, z) = shape(g, *ps.first()?)?;
    let i = lg as usize;
    if matches!(name, "simd_cast" | "simd_as") {
        let (l2, s2, f2, z2) = shape(g, ret)?;
        if z2 != 16 {
            return None;
        }
        if z == 8 {
            return Some((
                H,
                match (fl, f2) {
                    (false, false) if l2 == lg + 1 => 135 + 32 * lg + 2 * !sg as u32,
                    (false, true) if (lg, l2) == (2, 3) => 254 + !sg as u32,
                    (true, true) if (lg, l2) == (2, 3) => 95,
                    _ => return None,
                },
            ));
        }
        // The same number of lanes, so the same size, and from and to 32 bits.
        return (z == 16 && lg == 2 && l2 == 2 && fl != f2)
            .then_some((V, if fl { 248 + !s2 as u32 } else { 250 + !sg as u32 }));
    }
    if name == "simd_select" {
        let r = shape(g, ret)?;
        return (z == 16 && !fl && r.3 == 16 && r.0 == lg).then_some((SEL, 82));
    }
    if z != 16 {
        return None;
    }
    let int = |l: [u32; 4]| if fl || l[i] == 0 { None } else { Some(l[i]) };
    let any = |l: [u32; 4], f: [u32; 2]| if fl { Some(f[i - 2]) } else { int(l) };
    let of = |s: [u32; 4], u: [u32; 4]| int(if sg { s } else { u });
    let cmp = |n: u32, f: u32| {
        if fl {
            Some([65, 71][i - 2] + f)
        } else if lg == 3 {
            let l = [214, 215, 216, 217, 218, 219];
            if n > 1 && !sg {
                None
            } else {
                Some(l[if n < 2 { n } else { n / 2 + 1 } as usize])
            }
        } else {
            Some(35 + 10 * lg + n + (n > 1 && !sg) as u32)
        }
    };
    Some(match name {
        "simd_add" => (VV, any([110, 142, 174, 206], [228, 240])?),
        "simd_sub" => (VV, any([113, 145, 177, 209], [229, 241])?),
        "simd_mul" => (VV, any([0, 149, 181, 213], [230, 242])?),
        "simd_div" if fl => (VV, [231, 243][i - 2]),
        "simd_neg" => (V, any([97, 129, 161, 193], [225, 237])?),
        "simd_fabs" if fl => (V, [224, 236][i - 2]),
        "simd_fsqrt" if fl => (V, [227, 239][i - 2]),
        "simd_ceil" if fl => (V, [103, 116][i - 2]),
        "simd_floor" if fl => (V, [104, 117][i - 2]),
        "simd_trunc" if fl => (V, [105, 122][i - 2]),
        "simd_round_ties_even" if fl => (V, [106, 148][i - 2]),
        "simd_saturating_add" => (VV, of([111, 143, 0, 0], [112, 144, 0, 0])?),
        "simd_saturating_sub" => (VV, of([114, 146, 0, 0], [115, 147, 0, 0])?),
        "simd_and" if !fl => (VV, 78),
        "simd_or" if !fl => (VV, 80),
        "simd_xor" if !fl => (VV, 81),
        "simd_ctpop" => (V, int([98, 0, 0, 0])?),
        "simd_shl" => (VS, int([107, 139, 171, 203])?),
        "simd_shr" => (VS, of([108, 140, 172, 204], [109, 141, 173, 205])?),
        "simd_eq" => (VV, cmp(0, 0)?),
        "simd_ne" => (VV, cmp(1, 1)?),
        "simd_lt" => (VV, cmp(2, 2)?),
        "simd_gt" => (VV, cmp(4, 3)?),
        "simd_le" => (VV, cmp(6, 4)?),
        "simd_ge" => (VV, cmp(8, 5)?),
        "simd_reduce_any" => (V, int([83; 4])?),
        "simd_reduce_all" => (V, int([99, 131, 163, 195])?),
        "simd_bitmask" if g.layout(g.inner(ret)).kind != 0 => (V, int([100, 132, 164, 196])?),
        _ => return None,
    })
}

impl Wasm {
    fn v(&mut self, o: u32) {
        self.op(0xfd);
        self.leb(o);
    }
    /// `v` with a place in memory: no promise about how it is aligned.
    fn vat(&mut self, o: u32, off: i32) {
        self.v(o);
        self.op(0);
        self.leb(off as u32);
    }
    /// The call at `i`, if it is one of those; else nothing has been done.
    #[cold]
    #[inline(never)]
    pub fn simd(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        let ins = b.insts[i];
        let x = ins.b as usize;
        let n = (b.extra[x] & NARGS) as usize;
        let f = if ins.a & GENF == 0 {
            FnId::at(ins.a)
        } else {
            b.gcalls[(ins.a & !GENF) as usize].0.expect_fn()
        };
        let (ps, ret, ..) = crate::cabi::callee(g, b, ins.a);
        let fun = &g.fns[f];
        let name = g.name(fun.name);
        let fits = ps.len() == n && (!fun.has_body() || name.starts_with("simd_"));
        if fits && self.simd1(g, b, i, name, g.llvm_name(fun), &ps, ret).is_some() {
            return true;
        }
        if *crate::instances::DUMP && name.starts_with("simd_") {
            eprintln!("in Rust: {} {:?}", name, ps.iter().map(|t| g.tyname(*t)).collect::<Vec<_>>());
        }
        if !fun.has_body() {
            crate::fail::unsupported(fun.sig, format!("unsupported: intrinsic `{}` with these operands", g.llvm_name(fun).unwrap_or(name)));
        }
        false
    }
    #[allow(clippy::too_many_arguments)]
    fn simd1(&mut self, g: &G, b: &Ir, i: usize, name: &str, of: Option<&str>, ps: &[Ty], ret: Ty) -> Option<()> {
        let x = b.insts[i].b as usize;
        let n = ps.len();
        let sret = b.extra[x + 1];
        let k = g.layout(g.inner(ret)).kind;
        let args: Vec<(Ref, u8)> = (0..n)
            .map(|j| {
                (
                    b.extra[x + 2 + j],
                    if b.insts[i].op() == op::CALLG && b.extra[x + 2 + n + j] != NONE {
                        let t = g.inner(res(g, b.ltres, Ty::of_bits(b.extra[x + 2 + n + j])));
                        g.layout(t).kind
                    } else {
                        0
                    },
                )
            })
            .collect();
        let size = |t: Ty| shape(g, t).map(|s| s.3);
        // First what it is; from then on there is no way back.
        let (mut ops, mut code): (Vec<(char, usize)>, u32) = (vec![], 0);
        let (mut lane, mut mask) = (None, None);
        match name {
            "simd_extract" | "simd_extract_dyn" => {
                size(ps[0])?;
                if k == 0 {
                    return None;
                }
                lane = Some(constant(g, b, args[1].0)?);
            }
            "simd_insert" | "simd_insert_dyn" => {
                let (lg, _, fl, z) = shape(g, ps[0])?;
                if z != 16 {
                    return None;
                }
                lane = Some(constant(g, b, args[1].0)?);
                ops = vec![('v', 0), ('n', 2)];
                code = if fl { 28 + 2 * lg } else { [23, 26, 28, 30][lg as usize] };
            }
            "simd_shuffle" => {
                let ((e, n), (_, m), idx) = (g.vector(ps[0])?, g.vector(ret)?, bytes(g, b, args[2].0, i)?);
                let (z, sx, sr) = (g.layout(e).size, size(ps[0])?, size(ret)?);
                if !matches!(sx, 8 | 16) || !matches!(sr, 8 | 16) {
                    return None;
                }
                let mut l = [0u8; 16];
                for i in 0..m * z {
                    let j = u32::from_le_bytes(idx[(i / z * 4) as usize..][..4].try_into().unwrap());
                    if j >= 2 * n {
                        return None;
                    }
                    l[i as usize] = (j / n * 16 + j % n * z + i % z) as u8;
                }
                let c = if sx == 16 { 'v' } else { 'h' };
                (ops, code, mask) = (vec![(c, 0), (c, 1)], 13, Some(l));
            }
            _ => {
                let (o, c) = match of {
                    Some(n) => llvm(n)?,
                    None => row(g, name, ps, ret)?,
                };
                if o.len() > n {
                    return None;
                }
                (ops, code) = (o.to_vec(), c);
            }
        }
        // The number for a shift is the same for all lanes: known, or read from the first of them.
        let shift = if let Some(&(_, j)) = ops.iter().find(|o| o.0 == 's') {
            let z = g.layout(g.vector(ps[j])?.0).size;
            let v = lanes(g, b, args[j].0, i, z as usize);
            if v.is_none() {
                splat(b, g, args[j].0, i)?;
            }
            Some((j, z, v))
        } else {
            None
        };
        if k == 0 && !g.is_unit(ret) && (sret == NOREF || !matches!(size(ret)?, 8 | 16)) {
            return None;
        }
        // What is pending on the stack, from the first of the operands on, goes to locals.
        if let Some(p) = args
            .iter()
            .map(|a| a.0)
            .chain([sret])
            .filter(|r| self.pending(b, *r))
            .map(|r| self.st.iter().position(|t| *t == r).unwrap())
            .min()
        {
            self.spill(p);
        }
        let to = if k == 0 {
            let d = self.at(b, sret);
            self.get(d.0);
            d.1
        } else {
            0
        };
        for (j, &(r, _)) in args.iter().enumerate() {
            if lane.is_none()
                && !ops
                    .iter()
                    .any(|o| o.1 == j && (o.0 != 's' || shift.is_some_and(|s| s.2.is_none())))
            {
                self.drop1(b, r);
            }
        }
        let push = |s: &mut Self, c: char, j: usize| {
            let (r, load) = args[j];
            if c == 'n' {
                let nk = g.layout(g.inner(ps[j])).kind;
                let o = s.push(b, Opd { r, ty: wt(nk), load, more: 0, off: 0 }, false);
                debug_assert!(o == 0);
                return;
            }
            let o = s.push(b, od(r, I32), true);
            s.vat(if c == 'v' { 0 } else { 93 }, o);
        };
        if let (Some(l), true) = (lane, k != 0) {
            let o = self.push(b, od(args[0].0, I32), true);
            self.drop1(b, args[1].0);
            self.mem(false, k, o + ((l as i32) << (k & 3)));
        } else {
            for &(c, j) in &ops {
                if c != 's' {
                    push(self, c, j);
                }
            }
            if lane.is_some() {
                self.drop1(b, args[1].0);
            }
            match shift {
                Some((_, _, Some(v))) => self.i32(v as i32),
                Some((j, z, None)) => {
                    let o = self.push(b, od(args[j].0, I32), true);
                    self.mem(false, z.trailing_zeros().min(2) as u8, o);
                }
                None => {}
            }
            if code & PLAIN != 0 {
                self.op(code as u8);
                self.op(0);
            } else {
                self.v(code);
            }
            if let Some(l) = mask {
                for b in l {
                    self.op(b);
                }
            }
            if let Some(l) = lane {
                self.op(l as u8);
            }
            // `i64.extend_i32_u`: a mask of bits may go into a `u64`.
            if k != 0 && wt(k) == 1 {
                self.op(0xad);
            }
        }
        if k == 0 {
            if g.is_unit(ret) {
                return Some(());
            }
            if size(ret) == Some(16) {
                self.vat(11, to);
            } else {
                self.vat(91, to);
                self.op(0);
            }
        } else if b.extra[x] & GRET != 0 {
            let (h, l) = (!self.home[ri(sret)], self.local(wt(k)));
            self.set(l);
            self.get(self.fp);
            self.get(l);
            self.mem(true, k, h);
            self.free(l, wt(k));
        } else {
            self.out(b, i, wt(k), 0);
        }
        Some(())
    }
}
