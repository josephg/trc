//! What a machine adds to the generator.
use super::*;

/// A register machine: masks of registers, and the encoding of each step. Register numbers are the machine's own; from
/// 32 on they are those of the vector registers, which floats live in. Arguments and results always travel in the
/// others, unless for C.
pub trait Emit: Sized {
    /// Scratch registers that hold temporaries; argument registers, also as a list; registers for locals: in a leaf
    /// those and the argument registers, in other fns those if no call is in their life, or else `CALLEE`.

    /// Argument registers that hold temporaries when `TEMPS` are taken; those of them that come last, and last for
    /// locals.
    const EXTRA: u64;
    const LAST: u64;
    const TEMPS: u64;
    const ARGS: u64;
    const NARG: usize;
    const LEAF: u64;
    const LOCALS: u64;
    const CALLEE: u64;
    /// The same for floats, and two operand scratch registers.
    const FTEMPS: u64;
    const FLOCALS: u64;
    const FCALLEE: u64;
    const FA: u32;
    const FB: u32;
    /// The register that always holds zero, if there is one, and the frame.
    const HAS_ZR: bool;
    const ZR: u32;
    const SP: u32;
    /// Operand scratch registers, never allocated; the address of an aggregate result; results; registers that glue may
    /// keep.
    const A: u32;
    const B: u32;
    const SRET: u32;
    const R0: u32;
    const R1: u32;
    const KEEP: [u32; 3];
    fn link(
        g: &G,
        cgs: &[Self],
        batches: &[Batch],
        fnpos: &VArr<crate::link::FnPlace, FnId>,
        o: crate::link::Order,
        threads: usize,
    ) -> Stretch;
    fn arg(i: usize) -> u32;
    fn temps(&self) -> u64;
    fn movi(&mut self, r: u32, v: i64);
    /// `movi`, `mov` and `mem` take vector registers too; `mov` copies bits.
    fn mov(&mut self, d: u32, s: u32);
    fn addi(&mut self, d: u32, n: u32, v: i64);
    /// 64 bits, not of vector registers.
    fn or(&mut self, d: u32, s: u32);
    /// `mixed` of `d` and `s`, which is lost.
    fn mix(&mut self, d: u32, s: u32);
    fn mem(&mut self, store: bool, k: u8, r: u32, n: u32, off: i32);
    /// The same at `n + (index << shift) + off`.
    fn memx(&mut self, store: bool, k: u8, r: u32, n: u32, ix: Option<(u32, u32)>, off: i32);
    /// Can constant `v` be stored without a register?
    fn fits(&self, k: u8, v: i64) -> bool;
    fn store_i(&mut self, k: u8, v: i64, n: u32, ix: Option<(u32, u32)>, off: i32);
    fn copy(&mut self, d: u32, doff: i32, s: u32, soff: i32, size: u32);
    /// x86-64: 16 bytes of vector register `v`.
    /// Loads or stores vector register `v` of `1 << lg` bytes, 16 or more.
    fn wide(&mut self, store: bool, lg: u8, v: u32, n: u32, off: i32);
    fn objaddr(&mut self, r: u32, o: u32);
    fn codeaddr(&mut self, r: u32, target: u32);
    /// The address of the copy that this thread has of static `o`. Leaves all registers but `r` and scratch ones as
    /// they are.
    fn threadaddr(&mut self, r: u32, o: u32);
    /// Jumps are patched later: those to labels are in `fix`, to the end in `rets`, to the panic routine in `cold`.
    fn jump(&mut self, b: &Ir, l: u32);
    fn branch(&mut self, g: &G, b: &Ir, ins: Inst);
    /// Tests a condition that is not one of floats: the flags that say that it is true, or whether it always is.
    fn test(&mut self, g: &G, b: &Ir, a: Ref) -> Result<bool, u32>;
    /// d = s if the flags say `cc`; and a constant into `d` that leaves them alone.
    fn pick(&mut self, d: u32, s: u32, cc: u32);
    fn set_const(&mut self, d: u32, v: i64);
    fn jump_end(&mut self);
    /// So many bytes that do nothing.
    fn nops(&mut self, n: u32);
    fn jump_cold(&mut self);
    /// The end of the program, as `intrinsics::abort` wants it.
    fn halt(&mut self);
    /// Calls the panic routine; in a leaf that tracks its caller the return address is pushed before. Where this code
    /// is.
    fn trap(&mut self) -> u32;
    /// How far above the stack pointer the return address is; `None` in a leaf where it is in a register.
    fn up(&self) -> Option<u32>;
    /// How the frame looks, for the unwinder: on arm64 the encoding of compact unwind info. `NONE`: it is never below
    /// that of another fn. The same for `glue_enter`, with so much more room below.
    fn word(&self) -> u32;
    fn glue_word(n: u32, room: u32) -> u32;
    fn patch(&mut self, at: usize, to: u32);
    /// `CHKIDX` and the like. `k`: the kind of the operands.
    fn check(&mut self, b: &Ir, ins: Inst, k: u8);
    /// `op::FENCE`.
    fn fence(&mut self, loads: bool);
    fn enter(&mut self);
    fn leave(&mut self);
    /// Parameter `i`, which is on the stack: a register and an offset.
    fn stack_param(&self, i: usize) -> (u32, i32);
    /// The registers that point to the caller's side of the frame if that is aligned to more than the stack is.
    const KEEPSP: u64;
    fn give(&mut self, b: &Ir, ins: Inst);
    fn value(&mut self, g: &G, b: &Ir, i: usize);
    fn fill(&mut self, g: &G, b: &Ir, i: usize);
    /// Moves arguments, `extra[at..]` or those in `fl` if `at` is `NONE`, to where the callee expects them. `ptr`,
    /// `sret`: needed after that.
    fn place(&mut self, b: &Ir, at: u32, n: usize, ptr: Ref, sret: Ref);
    fn call_to(&mut self, g: &G, target: CodeRef);
    fn call_reg(&mut self, r: u32);
    /// Makes the call `i` of a routine of the runtime (`routines::FLOOR` and so on) as an instruction, if there is one.
    fn short_routine(&mut self, _: &Ir, _i: usize, _routine: u32) -> bool {
        false
    }
    fn result(&mut self, b: &Ir, i: usize);
    /// Emits only the code in the call of `asm_` whose operands are at `x` of `b.extra`. Returns where that begins.
    fn blob(&mut self, _: &G, _: &Ir, _: usize) -> usize {
        0
    }
    /// Emits the call at `i`, one with `SIMDC`, as instructions, if there are some for it.
    fn simd(&mut self, _: &G, _: &Ir, _: usize) -> bool {
        false
    }
    /// 16 bytes, all read before the first is written.
    fn copy16(&mut self, d: u32, doff: i32, s: u32, soff: i32);
    /// Has it what `vecs.rs` needs: these three?
    const VECS: bool;
    /// Between the vector register `r` and [n + off].
    fn vec_mem(&mut self, store: bool, r: u32, bytes: u32, n: u32, off: i32);
    fn vec_mov(&mut self, d: u32, s: u32, bytes: u32);
    /// Before other code runs that does not know of the wide registers.
    fn vec_end(&mut self);
    fn tail(&mut self, target: CodeRef);
    /// Jumps, to where the result gets patched to, if flag `off` in the frame is not set.
    fn unless_flag(&mut self, off: i32) -> usize;
    /// Is `r`, of kind `k`, one of the `n` values from `v` on? The condition for that, whose last bit negates it. If
    /// `n` is not 1, `A` is then `r` - `v`.
    fn among(&mut self, k: u8, r: u32, v: i64, n: u32) -> u32;
    /// Jumps to where the result gets patched to, always or on a condition; to a label on one; its value; the lower 32
    /// bits with their sign.
    fn skip_always(&mut self) -> usize;
    fn skip_if(&mut self, cc: u32) -> usize;
    fn jump_if(&mut self, b: &Ir, l: u32, cc: u32);
    fn set_if(&mut self, d: u32, cc: u32);
    fn sext(&mut self, r: u32);
    fn count_down(&mut self, r: u32, top: u32);
    fn glue_enter(&mut self, n: u32);
    fn glue_leave(&mut self, n: u32);
    fn ret(&mut self);
    // For C, see `cabi`.
    /// r >>= n | d |= s << n; `s` may be lost.
    fn shr(&mut self, r: u32, n: u32);
    fn join(&mut self, d: u32, s: u32, n: u32);
    /// Extends a small integer that comes from C, where that leaves its upper bits open.
    fn small(&mut self, r: u32, k: u8);
}
