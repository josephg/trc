//! The code, with its numbers as short as they can be.
use crate::{cg::Gen, link::Batch, memory::Stretch, wasm::Wasm};

/// The room that code has for the number of a fn or type, and for an address.
pub(super) const INDEX_ROOM: u32 = 4;
pub(super) const ADDRESS_ROOM: u32 = 5;

/// Where each batch would be if nothing was made shorter.
pub(super) fn long_bases(all: &[Batch]) -> Vec<usize> {
    let mut at = 0;
    let next = |b: &Batch| {
        let base = at;
        at += b.size();
        base
    };
    all.iter().map(next).collect()
}

/// Writes the fns of `b` to `to`, if there is one, with the numbers that `value` tells in as few bytes as they need,
/// and says how many bytes that is.
pub(super) fn shrink(c: &Wasm, b: &Batch, to: Option<(Stretch, usize)>, value: impl Fn(u32) -> (u32, u32)) -> usize {
    let old = |at: u32| c.code().byte(at as usize);
    let unsigned = |v: u32| (32 - (v | 1).leading_zeros()).div_ceil(7);
    // What an address needs, as a signed number.
    let short = |v: u32, n: u32| {
        if n == INDEX_ROOM {
            unsigned(v)
        } else {
            (33 - (v ^ (v as i32 >> 31) as u32).leading_zeros()).div_ceil(7)
        }
    };
    let relocs = &c.relocs()[b.first_reloc as usize..b.end_reloc as usize];
    let x = c.fns.partition_point(|f| f.at < b.start);
    let y = x + c.fns[x..].iter().take_while(|f| f.at < b.end).count();
    // How much is written, and the next relocation.
    let (mut n, mut r) = (0, 0);
    for i in x..y {
        let (start, end) = (c.fns[i].at, if i + 1 < y { c.fns[i + 1].at } else { b.end });
        let first = r;
        let mut less = 0;
        while r < relocs.len() && relocs[r].at < end {
            let (v, z) = value(relocs[r].target);
            less += z - short(v, z);
            r += 1;
        }
        // The size is in front of the body, as a number that is made shorter too.
        let mut body = start;
        while old(body) > 127 {
            body += 1;
        }
        body += 1;
        let size = end - body - less;
        if let Some((to, begin)) = to {
            let mut at = begin + n;
            number(to, &mut at, size, unsigned(size));
            let mut from = body;
            for r in &relocs[first..r] {
                let (v, z) = value(r.target);
                to.put(at, c.code().part(from as usize, r.at as usize));
                at += (r.at - from) as usize;
                number(to, &mut at, v, short(v, z));
                from = r.at + z;
            }
            to.put(at, c.code().part(from as usize, end as usize));
        }
        n += (unsigned(size) + size) as usize;
    }
    n
}

/// `v` in `n` bytes.
pub(super) fn number(to: Stretch, at: &mut usize, v: u32, n: u32) {
    for j in 0..n {
        to.put(*at, &[(v as i32 >> (7 * j)) as u8 & 127 | ((j + 1 != n) as u8) << 7]);
        *at += 1;
    }
}
