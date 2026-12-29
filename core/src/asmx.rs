//! `asm!` in a body: `builtin # asm(..)`, which the macro of the library makes. The operands are read, get registers,
//! and the text becomes code at once. Values go through a block of memory: it is filled first, then there is a call of
//! the intrinsic `asm_(block, code)`, for which `Emit::simd` puts the code between loads and stores of the registers,
//! and after it the places take what came out. So for all passes in between it is a call that knows the address of the
//! block.
use super::*;
use crate::{
    target::Arch,
};

/// A `global_asm!` with several names: the first of the fns that stand for it, which has the code, and where in that
/// the labels are.
#[derive(Clone)]
pub struct Entries {
    first: FnId,
    at: std::sync::Arc<std::collections::HashMap<String, u32>>,
}

