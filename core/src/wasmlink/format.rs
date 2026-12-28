//! The numbers of the format, and how it writes numbers and lists.

/// Memory is counted in these.
pub(super) const PAGE: usize = 65536;

/// FnNumbers of the sections, in their order.
pub(super) mod sect {
    pub const TYPE: u8 = 1;
    pub const IMPORT: u8 = 2;
    pub const FUNCTION: u8 = 3;
    pub const TABLE: u8 = 4;
    pub const MEMORY: u8 = 5;
    pub const GLOBAL: u8 = 6;
    pub const EXPORT: u8 = 7;
    pub const ELEMENT: u8 = 9;
    pub const CODE: u8 = 10;
    pub const DATA: u8 = 11;
}

/// What is imported or exported.
pub(super) mod kind {
    pub const FN: u8 = 0;
    pub const MEMORY: u8 = 2;
    pub const GLOBAL: u8 = 3;
}

pub(super) mod op {
    pub const UNREACHABLE: u8 = 0;
    pub const IF: u8 = 0x04;
    pub const END: u8 = 0x0b;
    pub const CALL: u8 = 0x10;
    pub const LOCAL_GET: u8 = 0x20;
    pub const LOCAL_SET: u8 = 0x21;
    pub const GLOBAL_GET: u8 = 0x23;
    pub const MEMORY_SIZE: u8 = 0x3f;
    pub const MEMORY_GROW: u8 = 0x40;
    pub const I32_CONST: u8 = 0x41;
    pub const I64_CONST: u8 = 0x42;
    /// Followed by one of the next two.
    pub const MORE: u8 = 0xfc;
    pub const MEMORY_COPY: u8 = 10;
    pub const MEMORY_FILL: u8 = 11;
}

/// The type `i32`; `i64`, `f32` and `f64` are the numbers below it, in the order of `wasm::I32` and the others.
pub(super) const TYPE_I32: u8 = 0x7f;
pub(super) const TYPE_FN_REF: u8 = 0x70;
/// Begins the type of a fn.
pub(super) const TYPE_FN: u8 = 0x60;
/// An `if` that has no value.
pub(super) const NO_VALUE: u8 = 0x40;

/// Appends `v` as a number without a sign.
pub(super) fn leb(o: &mut Vec<u8>, mut v: usize) {
    while v > 127 {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8);
}

/// Appends `i32.const v`.
pub(super) fn i32_const(o: &mut Vec<u8>, v: usize) {
    o.push(op::I32_CONST);
    let mut v = v as i64;
    while !(-64..64).contains(&v) {
        o.push(v as u8 | 128);
        v >>= 7;
    }
    o.push(v as u8 & 127);
}

/// Appends section `id`, a list of `n` things that `body` has.
pub(super) fn section(o: &mut Vec<u8>, id: u8, n: usize, body: &[u8]) {
    let mut count = vec![];
    leb(&mut count, n);
    o.push(id);
    leb(o, count.len() + body.len());
    o.extend(&count);
    o.extend(body);
}

pub(super) fn str(o: &mut Vec<u8>, s: &str) {
    leb(o, s.len());
    o.extend(s.as_bytes());
}
