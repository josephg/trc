//! Operations that panic or overflow for certain because of what variables hold: `let y = 0; 1 / y`. rustc finds them
//! by propagating constants through its MIR, and denies them (`unconditional_panic`, `arithmetic_overflow`). Here each
//! operation asks, when it is written, what its operands were last set to. Only if that would fail is the body looked
//! at: was it surely that value? In doubt nothing is said.
use crate::glob::{Ty};
use crate::ir::{Op, Ref};

/// Such an operation: instruction `at`, written at token `q`, of `a` and `b`, which hold `x` and `y`; `a` is `NOREF` if
/// it does not matter.
pub struct Odd {
    at: u32,
    q: u32,
    op: Op,
    ty: Ty,
    a: Ref,
    b: Ref,
    x: i64,
    y: i64,
}

