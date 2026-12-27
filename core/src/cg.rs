//! Code generation for register machines: one forward pass over the IR that selects, allocates and encodes at once.
//!
//! Locals get a register for their whole life (linear scan over ranges gathered while the IR was
//! built) or live in the frame. Temporaries live in scratch registers and never cross a label or a
//! call: the builder already turned those that would into locals. So register state at every label
//! is empty and there is nothing to merge.
//!  This file walks the IR and places values; `Emit` is what a machine adds to it: its registers and how each step is
//! encoded.
use crate::{glob::*, ir::*, lines::Lines, link::Batch, nudge::*, places::*, unwind::*, util::VArr};

/// Growable raw code buffer in reserved memory. Positions are in bytes.
pub struct Code {
    pub p: *mut u8,
    pub n: usize,
    cap: usize,
    // bytes before this may be nonzero
    hi: usize,
    /// Bytes that are lent, see `settle`, or 0.
    lent: usize,
}
unsafe impl Send for Code {}
unsafe impl Sync for Code {}
impl Code {
    /// Room for the header in front lets the linker build the image around the code (see `macho::link`).
    /// `sure`: bytes of code to expect at least.
    pub fn new(cap: usize, sure: usize) -> Self {
        let all = crate::macho::HEADER_ROOM + cap;
        let lent = if crate::project::on() { all } else { 0 };
        let p = if lent != 0 {
            crate::util::lend(all)
        } else {
            crate::util::reserve_sure(all, sure)
        };
        Code { p: unsafe { p.add(crate::macho::HEADER_ROOM) }, n: 0, cap, hi: 0, lent }
    }
    /// That of an image: nobody adds to it.
    pub fn old(b: &'static [u8]) -> Self {
        Code { p: b.as_ptr() as *mut u8, n: b.len(), cap: 0, hi: 0, lent: 0 }
    }
    pub fn bytes(&self) -> usize {
        self.cap
    }
    /// Nothing is added any more: it goes where it takes no more room than it needs, for good.
    pub fn settle(&mut self) {
        if self.lent != 0 {
            let p = crate::shared::keep_code(unsafe { std::slice::from_raw_parts(self.p, self.n) });
            self.leave();
            (self.p, self.cap) = (p, self.n);
        }
    }
    fn leave(&mut self) {
        let n = std::mem::take(&mut self.lent);
        if n != 0 {
            crate::util::hand_back(unsafe { self.p.sub(crate::macho::HEADER_ROOM) }, n);
        }
    }
    /// Gives what is behind the first `at` bytes, and erases it there, as well as what abandoned attempts left after
    /// the end.
    pub fn cut_tail(&self, at: usize) -> Vec<u8> {
        unsafe {
            let t = std::slice::from_raw_parts(self.p.add(at), self.n - at).to_vec();
            std::ptr::write_bytes(self.p.add(at), 0, self.hi.max(self.n) - at);
            t
        }
    }
    /// Appends `b`.
    pub fn put(&mut self, b: &[u8]) {
        if self.n + b.len() + 16384 >= self.cap {
            fail(0, "program too large");
        }
        // SAFETY: there is room for it, and nobody else has this memory.
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), self.p.add(self.n), b.len()) };
        self.n += b.len();
    }
    #[inline(always)]
    pub fn w(&mut self, x: u32) {
        unsafe {
            *(self.p.add(self.n) as *mut u32) = x;
        }
        self.n += 4;
    }
    #[inline(always)]
    pub fn at(&mut self, i: usize) -> &mut u32 {
        debug_assert!(i < self.n);
        unsafe { &mut *(self.p.add(i) as *mut u32) }
    }
}
impl Drop for Code {
    fn drop(&mut self) {
        self.leave();
    }
}
/// `Gen::absorb` but for the frames.
pub fn absorb(
    code: &mut Code,
    relocs: &mut Vec<Reloc>,
    sites: &mut Sites,
    (c, r, s): (&Code, Vec<Reloc>, &Sites),
) -> [u32; 4] {
    code.n = code.n.next_multiple_of(16);
    let at = code.n as u32;
    if code.n + c.n >= code.cap {
        fail(0, "program too large");
    }
    unsafe {
        std::ptr::copy_nonoverlapping(c.p, code.p.add(code.n), c.n);
    }
    code.n += c.n;
    let l = [at, relocs.len() as u32, 0, sites.count()];
    relocs.extend(r.into_iter().map(|r| Reloc { at: r.at + at, ..r }));
    sites.absorb(s, at);
    l
}
/// The operator without a check for overflow.
pub const fn wraps(o: u8) -> u8 {
    match o {
        op::ADD => op::WADD,
        op::SUB => op::WSUB,
        op::MUL => op::WMUL,
        op::NEG => op::WNEG,
        o => o,
    }
}
/// What the driver and the linkers need of a code generator.
pub trait Gen: Send + Sync + Sized {
    fn new(cap: usize, sure: usize) -> Self;
    /// Stands for what is compiled in an image.
    fn old(r: &crate::pre::Raw) -> Self;
    /// What `Raw` has for wasm.
    fn raw_sigs(&self) -> (&[u8], &[u8]) {
        (&[], &[])
    }
    fn code(&self) -> &Code;
    /// Nothing is added any more.
    fn settle(&mut self) {}
    /// A batch begins here; what the code of it needs of its place: see `nudge.rs`.
    fn begin(&mut self) {}
    fn need(&self) -> [u32; 2] {
        [0; 2]
    }
    fn relocs(&self) -> &Vec<Reloc>;
    fn sites(&self) -> &Sites;
    fn unw(&self) -> &Unw;
    fn lines(&self) -> &Lines {
        &crate::lines::NO_LINES
    }
    /// What comes is another instance: with `-g`, no line of the last one holds for it.
    fn apart(&mut self) {}
    fn stats(&self) -> &Stats;
    /// Appends what `o` has made; how far its code, relocations, frames and `Sites` move with that.
    fn absorb(&mut self, o: Self) -> [u32; 4];
    /// Instantiation depth of what is compiled next.
    fn depth(&mut self, d: u32);
    /// Is what is compiled next for any processor, and not only for that of the program (`G::isa`)?
    fn for_any(&mut self, _: bool) {}
    /// What is compiled next has this name.
    fn named(&mut self, _: CodeRef) {}
    fn func(&mut self, g: &G, b: &Ir, is_main: bool) -> (u32, u32);
    fn glue(&mut self, g: &G, t: Ty);
    /// See `FMOVED`.
    fn moved(&mut self, g: &G, t: Ty);
    /// See `FADDR`.
    fn same(&mut self, g: &G, t: Ty);
    fn clone_glue(&mut self, g: &G, t: Ty);
    /// Routine `n` of the runtime.
    fn routine(&mut self, g: &G, n: u32);
    /// The signature of the fn at `at`, where the code needs it.
    fn sig_at(&self, _at: u32) -> u64 {
        0
    }
    /// Writes the program.
    fn link(
        g: &G,
        cgs: &[Self],
        batches: &[Batch],
        fnpos: &VArr<crate::link::FnPlace, FnId>,
        o: crate::link::Order,
        threads: usize,
    ) -> (*mut u8, usize);
}
#[derive(Clone, Copy)]
pub struct Reloc {
    pub at: u32,
    /// See `RelocTarget`.
    pub target: u32,
}
impl Reloc {
    #[inline(always)]
    pub fn refers_to(&self) -> RelocTarget {
        RelocTarget::of(self.target)
    }
}
/// `Reloc::target`, taken apart: the kind is in the top 2 bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelocTarget {
    /// Calls a fn or an instance.
    Code(CodeRef),
    /// Takes the address of an object.
    Object(usize),
    /// Calls code that the linker makes, one of `ROUTINE_PANIC` and those behind it. wasm has others, see `RSIG`.
    Routine(u32),
    /// Takes the address of a fn or an instance.
    Address(CodeRef),
}
impl RelocTarget {
    #[inline(always)]
    pub fn of(target: u32) -> RelocTarget {
        let x = target & 0x3fff_ffff;
        match target >> 30 {
            0 => RelocTarget::Code(CodeRef::from_bits(x)),
            1 => RelocTarget::Object(x as usize),
            2 => RelocTarget::Routine(x),
            _ => RelocTarget::Address(CodeRef::from_bits(x)),
        }
    }
    #[inline(always)]
    pub fn bits(self) -> u32 {
        match self {
            RelocTarget::Code(x) => x.bits(),
            RelocTarget::Object(x) => ROBJ | x as u32,
            RelocTarget::Routine(x) => RPANIC | x,
            RelocTarget::Address(x) => RADDR | x.bits(),
        }
    }
}
/// What a failing check calls, `panic::locate`, `intrinsics_::attempt`.
pub const ROUTINE_PANIC: u32 = 0;
pub const ROUTINE_LOCATE: u32 = 1;
pub const ROUTINE_TRY: u32 = 2;
pub const ROBJ: u32 = 1 << 30;
pub const RPANIC: u32 = 2 << 30;
/// See `Cg::measures`.
pub const SOME_CODE: CodeRef = CodeRef::routine(0);
pub const RADDR: u32 = 3 << 30;

/// Among the relocations of a routine: the signature of an indirect call on wasm. There is no form for it in the table,
/// and no need: only `rt_flush` and `rt_report` have one, and on wasm the library says what a panic says.
pub const INDIRECT: u32 = NONE - 1;
/// Appends the code of routine `n`; its signature.
pub fn append(g: &G, n: u32, code: &mut Code, relocs: &mut Vec<Reloc>, depth: u32) -> u64 {
    let (b, sig, rel) = crate::routines::CODE[g.target.arch as usize][n as usize];
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), code.p.add(code.n), b.len());
    }
    for &(at, t) in rel {
        relocs.push(Reloc {
            at: code.n as u32 + at,
            target: if t == NONE {
                RPANIC
            } else if t == INDIRECT {
                unreachable!("a routine with an indirect call is not for wasm")
            } else {
                g.instance_code(FRT.nth(t).into(), g.intern_tuple(&[t::UNIT]), depth).bits()
            },
        });
    }
    code.n += b.len();
    sig
}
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
    ) -> (*mut u8, usize);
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

#[derive(Clone, Copy, PartialEq)]
pub enum Lk {
    Dead,
    Reg,
    Slot,
    Addr,
} // Addr: base register `r` (31 = frame) + off, not yet computed
#[derive(Clone, Copy)]
pub struct Loc {
    pub k: Lk,
    pub own: bool,
    pub r: u8,
    pub off: i32,
}
/// Whoever reads a temporary more often than its uses were counted would get whatever is in the register by now.
#[cold]
#[inline(never)]
pub fn used_up(t: usize) -> ! {
    panic!("%{t} is read more often than it has uses")
}
pub const DEADL: Loc = Loc { k: Lk::Dead, own: false, r: 0, off: 0 };

#[derive(Default)]
pub struct Stats {
    pub insts: usize,
    pub bytes: usize,
    pub spills: usize,
    pub locals: usize,
    pub reglocals: usize,
}

/// A comparison with 0 that was left out: the call `taker` gets the vector at `of` in place of what it would have made.
pub struct Signs {
    pub taker: usize,
    pub of: Ref,
}
pub struct Cg<I> {
    pub code: Code,
    pub relocs: Vec<Reloc>,

    /// The last call with `SIMDC` that left a vector in the first register: which, the end of its code, and where it
    /// wrote it.
    pub vlast: (usize, usize, Ref),
    /// x86-64: see `only_signs`.
    pub signs: Option<Signs>,
    /// x86-64: here AVX is certain and may be in use, so 16 bytes are done in its form too, see `x64::vexed`. Only
    /// while the code of an instruction is made.
    pub vex: bool,
    pub vecs: crate::vecs::Vecs,
    pub home: Vec<i32>, // per local: register, or !frame offset; i32::MAX if unused
    pub kinds: Vec<u8>,
    pub loc: Vec<Loc>,
    pub free: u64,
    pub owner: [u32; 64],
    pub labpos: Vec<u32>,
    pub nudge: Nudge,
    pub fix: Vec<(u32, u32)>, // (branch word, label)
    pub cold: Vec<Site>,
    /// The instruction whose code is being made; the operands of a check, where they are.
    pub cur: u32,
    pub opnds: (Opnd, Opnd),
    pub sites: Sites,
    pub lines: Lines,
    pub unw: Unw,
    /// What is due from where on, and the steps.
    pub rows: Vec<(u32, u32)>,
    pub steps: Vec<Act>,
    /// The coroutine whose body this is.
    pub fut: Ty,
    /// Per node its step, or `NONE - 1`; what is due now; what else is while a value is dropped in pieces, the last
    /// piece first.
    pub nodes: Vec<u32>,
    pub now: u32,
    pub left: Vec<u32>,
    /// In a leaf: a check has made a frame.
    pub stubs: bool,
    /// Which of `Ir::at` comes next.
    pub nat: usize,
    pub keys: Vec<(u32, u32)>,
    pub rets: Vec<u32>,
    pub frame: u32,
    pub spill_base: u32,
    pub spill_cap: u32,
    pub nspill: u32,
    pub slots_free: Vec<u32>,
    pub lazy: u64, // registers used as the base of a lazy address that does not own them
    pub saved: u64,
    pub overflow: bool,
    pub leaf: bool, // calls nothing
    pub start: u32,
    pub tracks: bool,  // where the code of the fn begins; it tells the place of its caller
    pub aligns: u32,   // of the locals in the frame, or-ed
    pub uses: Vec<u8>, // uses left of each temporary
    pub live_lazy: Vec<u32>,
    /// What of `EXTRA` this fn has.
    pub modes: bool,
    pub extra: u64,
    /// How many registers it saves for them.
    pub more: u32,
    pub ix: Option<(u32, u32)>, // index register and shift for the load or store that comes next
    pub stats: Stats,
    pub fl: Vec<(Ref, i32, u8)>, // flattened arguments of a generic call: operand, or address + offset with a load kind

    /// See `features::isa`.
    pub isa_bits: u32,
    /// See `Gen::for_any`.
    pub any: bool,
    /// See `Gen::named`.
    pub me: Option<CodeRef>,
    /// Only its size is asked for, see `max::Measure`: whatever it calls is `SOME_CODE`, and nothing is made for it.
    /// Who measures what depends on the threads, and the program may not.
    pub measures: bool,
    /// Of a body that `max` has made: locals in memory that are not in the frame, but at the address that is in their
    /// place there.
    elsewhere: Vec<usize>,
    /// See `pre::quiet`.
    quiet: bool,
    pub insts: crate::neon::Rows,
    // direct-mapped (fn, args tuple) -> what is called, or `CodeRef::NONE`
    pub icache: Vec<(CallableBits, u32, CodeRef)>,
    pub busy: u64,  // registers that hold a local at some time
    pub depth: u32, // instantiation depth of the function being compiled

    /// What they have to be aligned to.
    pub out_align: u32,
    pub out: u32, // bytes of stack arguments that calls of C fns need

    /// Moves between registers when the arguments of a C fn are placed: to, from.
    pub then: Vec<(u32, u32)>,
    /// This is a fn with the convention of Windows.
    pub win: bool,
    pub csig: Option<crate::cabi::CFn>, // of the C fn being called
    pub vregs: Option<u32>,             // a call of a variadic fn: how many vector registers it uses
    isa: std::marker::PhantomData<I>,
}
impl<I: Send + Sync> Gen for Cg<I>
where
    Cg<I>: Emit,
{
    fn new(cap: usize, sure: usize) -> Self {
        Cg {
            then: vec![],
            win: false,
            out_align: 16,
            vlast: (0, 0, NOREF),
            signs: None,
            vex: false,
            vecs: Default::default(),
            insts: Default::default(),
            modes: false,
            extra: 0,
            more: 0,
            ix: None,
            aligns: 0,
            code: Code::new(cap, sure),
            relocs: vec![],
            home: vec![],
            kinds: vec![],
            loc: vec![],
            free: 0,
            owner: [0; 64],
            labpos: vec![],
            nudge: Nudge::new(if Self::HAS_ZR { 4 } else { 1 }),
            fix: vec![],
            cold: vec![],
            cur: 0,
            opnds: (Opnd::No, Opnd::No),
            sites: Default::default(),
            lines: Default::default(),
            unw: Default::default(),
            rows: vec![],
            steps: vec![],
            fut: Ty::NONE,
            nodes: vec![],
            now: NONE,
            left: vec![],
            stubs: false,
            nat: 0,
            keys: vec![],
            rets: vec![],
            frame: 0,
            spill_base: 0,
            spill_cap: 0,
            nspill: 0,
            slots_free: vec![],
            lazy: 0,
            saved: 0,
            overflow: false,
            leaf: false,
            start: 0,
            tracks: false,
            uses: vec![],
            live_lazy: vec![],
            stats: Stats::default(),
            fl: vec![],
            icache: vec![(FCLONE.into(), 0, CodeRef::NONE); 1024],
            isa_bits: 0,
            any: false,
            me: None,
            measures: false,
            elsewhere: vec![],
            quiet: false,
            busy: 0,
            depth: 0,
            out: 0,
            csig: None,
            vregs: None,
            isa: std::marker::PhantomData,
        }
    }
    fn link(
        g: &G,
        cgs: &[Self],
        batches: &[Batch],
        fnpos: &VArr<crate::link::FnPlace, FnId>,
        o: crate::link::Order,
        threads: usize,
    ) -> (*mut u8, usize) {
        <Self as Emit>::link(g, cgs, batches, fnpos, o, threads)
    }
    fn old(r: &crate::pre::Raw) -> Self {
        let mut x = Self::new(0, 0);
        (x.code, x.relocs, x.sites, x.lines, x.unw) = (
            Code::old(r.code),
            crate::pre::lent(crate::pre::list(r.relocs)),
            Sites::lent(r),
            Lines::lent(r),
            Unw::lent(r),
        );
        x
    }
    fn settle(&mut self) {
        self.code.settle();
    }
    fn code(&self) -> &Code {
        &self.code
    }
    fn begin(&mut self) {
        self.nudge.begin(self.code.n as u32);
    }
    fn need(&self) -> [u32; 2] {
        self.nudge.need()
    }
    fn relocs(&self) -> &Vec<Reloc> {
        &self.relocs
    }
    fn sites(&self) -> &Sites {
        &self.sites
    }
    fn lines(&self) -> &Lines {
        &self.lines
    }
    fn apart(&mut self) {
        self.lines.end(self.code.n as u32);
    }
    fn unw(&self) -> &Unw {
        &self.unw
    }
    fn absorb(&mut self, o: Self) -> [u32; 4] {
        let mut l = absorb(&mut self.code, &mut self.relocs, &mut self.sites, (&o.code, o.relocs, &o.sites));
        l[2] = self.unw.frs.len() as u32;
        self.unw.absorb(o.unw, l[0]);
        self.lines.absorb(&o.lines, l[0]);
        l
    }
    fn stats(&self) -> &Stats {
        &self.stats
    }
    fn named(&mut self, me: CodeRef) {
        self.me = Some(me);
    }
    fn for_any(&mut self, any: bool) {
        self.any = any;
    }
    fn depth(&mut self, d: u32) {
        self.depth = d;
        // Then a fn may mean another instance: see `pre::LAX`.
        let q = crate::pre::quiet();
        if q != self.quiet {
            self.quiet = q;
            self.icache.fill((FCLONE.into(), 0, CodeRef::NONE));
        }
    }
    fn func(&mut self, g: &G, b: &Ir, is_main: bool) -> (u32, u32) {
        if g.opt.has(crate::opt::PIPELINE) {
            if let Some(r) = crate::max::func(self, g, b, is_main) {
                return r;
            }
        }
        let (n0, r0) = (self.code.n, self.relocs.len());
        if n0 + b.insts.len() * 96 + 16384 >= self.code.cap {
            fail(0, "program too large");
        }
        if b.lib & crate::pre::NAKED != 0 {
            self.start = n0 as u32;
            for i in b.insts {
                if matches!(i.op, op::CALL | op::CALLG) && b.extra[i.b as usize] & SIMDC != 0 {
                    self.start = self.blob(g, b, i.b as usize) as u32;
                }
            }
            self.sites.none(self.start);
            self.unw.note(self.start, NONE);
            return (self.start, self.code.n as u32);
        }
        let mut cap = 0;
        (self.out, self.out_align) = (0, 16);
        self.more = 0;
        self.nudge.pads.clear();
        loop {
            self.overflow = false;
            self.spill_cap = cap;
            self.go(g, b, is_main);
            if self.overflow {
                cap = self.nspill + 8;
                // This time in registers, if some are left.
                self.more = if self.more == 0 && self.modes { self.nspill } else { 0 };
            } else if !self.nudge.again(&self.relocs[r0..]) {
                break;
            }
            self.sites.raw.clear();
            if g.lines {
                self.lines.undo();
            }
            self.code.hi = self.code.hi.max(self.code.n);
            self.code.n = n0;
            self.relocs.truncate(r0);
        }
        if !self.sites.raw.is_empty() || b.track {
            self.track(g, b);
        } else {
            self.sites.none(self.start);
        }
        let w = self.word();
        self.unw.note(n0 as u32, w);
        if g.unwind && w != NONE && (b.stop != 0 || !self.rows.is_empty()) {
            self.wrote(g, b.stop, self.start);
        }
        self.stats.insts += b.insts.len();
        self.stats.bytes += self.code.n - n0;
        (n0 as u32, self.code.n as u32)
    }
    /// The code that drops a value of type `t`: its own `drop`, then its fields.
    fn glue(&mut self, g: &G, t: Ty) {
        let [me, x, _] = Self::KEEP;
        let start = self.code.n as u32;
        if g.lines {
            self.lines.glue(g, start);
        }
        self.unw.note(start, Self::glue_word(2, 0));
        self.glue_enter(2);
        self.mov(me, Self::arg(0));
        self.rows.clear();
        self.steps.clear();
        let (rows, own) = (g.unwind, Seat { r: me, off: vec![0] });
        if let Tk::Array(e, n) = g.tys[t] {
            let (target, o) = g.drop_target(e, self.depth + 1);
            self.movi(x, g.count(n) as i64);
            if rows {
                let s = self.step(
                    Do::Rest(Seat { r: x, off: vec![0] }, g.layout(e).size, target),
                    own.at(o as i32),
                    None,
                    vec![],
                    NONE,
                );
                self.row(s);
            }
            let top = self.code.n as u32;
            self.addi(Self::arg(0), me, o as i64);
            self.bl_drop(g, e, target);
            self.addi(me, me, g.layout(e).size as i64);
            self.count_down(x, top);
            self.glue_leave(2);
            self.ret();
            if rows {
                self.wrote(g, kind::ROWS, start);
            }
            return;
        }
        let (l, al) = (g.drop_fields(t), g.packed_to(t));
        // The steps for these fields, the first of them on top.
        let due = |s: &mut Self, f: &[(u32, u32, Ty)], only: &Only, up: u32| {
            f.iter().rev().fold(up, |up, x| {
                let (target, o) = g.drop_at(x.2, al, s.depth + 1);
                s.step(Do::Drop(target), own.at(g.field_off(t, x.1) as i32 + o as i32), None, only.clone(), up)
            })
        };
        if let Some(a) = g.adt(t).filter(|a| a.drop.is_some()) {
            if rows {
                let mut up = NONE;
                for f in l.chunk_by(|x, y| x.0 == y.0) {
                    if let Some(only) = Self::variant(g, t, f[0].0, &own, &vec![]) {
                        up = due(self, f, &only, up);
                    }
                }
                self.row(up);
            }
            let f = g.own_drop(a, t, self.depth + 1);
            self.bl(g, f);
            self.row(NONE);
        }
        let fields = |s: &mut Self, f: &[(u32, u32, Ty)]| {
            // While field `i` is dropped, those behind it are due: `after[i]`, one chain for all of them.
            let mut after = vec![NONE; if rows { f.len() } else { 0 }];
            for i in (1..after.len()).rev() {
                after[i - 1] = due(s, &f[i..i + 1], &vec![], after[i]);
            }
            for (i, x) in f.iter().enumerate() {
                if rows {
                    s.row(after[i]);
                }
                let (target, o) = g.drop_at(x.2, al, s.depth + 1);
                s.addi(Self::arg(0), me, g.field_off(t, x.1) as i64 + o as i64);
                if i + 1 < f.len() {
                    s.bl_drop(g, x.2, target);
                } else {
                    s.glue_leave(2);
                    s.tail(target);
                }
            }
        };
        if l.is_empty() || l[0].0 != NONE {
            if !l.is_empty() {
                let e = g.enc(t);
                if e.one == NONE {
                    self.tag(e.kind, x, me, e.off as i32);
                }
            }
            for f in l.chunk_by(|x, y| x.0 == y.0) {
                let is = g.is_variant(t, f[0].0);
                if is == Is::Never {
                    continue;
                }
                let at = self.unless(x, is);
                fields(self, f);
                if let Some(at) = at {
                    let n = self.code.n as u32;
                    self.patch(at, n);
                }
            }
            self.glue_leave(2);
            self.ret();
        } else {
            fields(self, &l);
        }
        if rows {
            self.wrote(g, kind::ROWS, start);
        }
    }
    fn same(&mut self, g: &G, t: Ty) {
        if g.layout(g.inner(t)).kind != 0 {
            self.mov(Self::R0, Self::arg(0));
        } else {
            self.mem(true, KPTR, Self::arg(0), Self::SRET, 0);
        }
        self.ret();
    }
    fn routine(&mut self, g: &G, n: u32) {
        self.unw
            .note(self.code.n as u32, crate::routines::FRAME[g.target.arch as usize][n as usize]);
        self.sites
            .routine(n, self.code.n as u32, crate::routines::UP[g.target.arch as usize][n as usize]);
        append(g, n, &mut self.code, &mut self.relocs, self.depth);
    }
    fn moved(&mut self, g: &G, t: Ty) {
        let l = g.layout(t);
        let z = up(l.size as u64, 4) as i64;
        if g.lines {
            let n = self.code.n as u32;
            self.lines.glue(g, n);
        }
        self.unw.note(self.code.n as u32, Self::glue_word(2, z as u32));
        self.glue_enter(2);
        self.addi(Self::SP, Self::SP, -z);
        self.copy(Self::SP, 0, Self::arg(0), 0, l.size);
        let (target, o) = g.drop_target(t, self.depth + 1);
        self.addi(Self::arg(0), Self::SP, o as i64);
        self.bl_drop(g, t, target);
        self.addi(Self::SP, Self::SP, z);
        self.glue_leave(2);
        self.ret();
    }
    /// The code of `clone` for a type that does not define it itself: the bits, then what the fields do.
    fn clone_glue(&mut self, g: &G, t: Ty) {
        let [me, to, x] = Self::KEEP;
        let from = Self::arg(0);
        let a = g.inner(t);
        if g.flat(t) {
            let (l, t) = (g.layout(t), a);
            let l = Layout { kind: g.layout(t).kind, ..l };
            if g.is_fat(t) {
                self.mem(false, KPTR, Self::R1, from, 8);
                self.mem(false, KPTR, Self::R0, from, 0);
            } else if l.kind != 0 {
                self.mem(false, l.kind, Self::R0, from, 0);
            } else if !g.is_unit(t) {
                self.mov(Self::A, Self::SRET);
                self.copy(Self::A, 0, from, 0, l.size);
            }
            self.ret();
            return;
        }
        let start = self.code.n as u32;
        let al = g.packed_to(t);
        // A field that is not aligned enough is copied. The room for that is there from the beginning: the frame has
        // one size.
        let copy = |t: Ty| {
            if g.layout(t).lg > al {
                up(g.layout(t).size as u64, 4) as i64
            } else {
                0
            }
        };
        let room = if al == u8::MAX {
            0
        } else if let Tk::Array(e, _) = g.tys[t] {
            copy(e)
        } else {
            g.clone_fields(t).iter().map(|f| copy(f.2)).max().unwrap_or(0)
        };
        // What travels in registers is made in the frame.
        let regs = a != t && !g.by_addr(a);
        let below = room + regs as i64 * 16;
        self.unw.note(start, Self::glue_word(3, below as u32));
        self.glue_enter(3);
        self.rows.clear();
        self.steps.clear();
        if below != 0 {
            self.addi(Self::SP, Self::SP, -below);
        }
        if regs {
            self.mov(me, from);
            self.addi(to, Self::SP, room);
        } else {
            self.mov(me, from);
            self.mov(to, Self::SRET);
        }
        let one = |s: &mut Self, t: Ty, o: i64| {
            let args = g.intern_tuple(&[t]);
            let target = s.callee(g, FCLONE.into(), args);
            if copy(t) != 0 {
                s.copy(Self::SP, 0, me, o as i32, g.layout(t).size);
                s.addi(from, Self::SP, 0);
            } else {
                s.addi(from, me, o);
            }
            s.addi(Self::SRET, to, o);
            s.bl(g, target);
            let t = g.inner(t);
            let k = g.layout(t).kind;
            if k != 0 {
                s.addi(Self::R1, to, o);
                s.mem(true, k, Self::R0, Self::R1, 0);
            } else if mods(t) != 0 {
                s.addi(Self::B, to, o);
                s.mem(true, KPTR, Self::R0, Self::B, 0);
                s.mem(true, KPTR, Self::R1, Self::B, 8);
            }
        };
        if let Tk::Array(e, n) = g.tys[t] {
            self.movi(x, g.count(n) as i64);
            if g.unwind && g.needs_drop(e) {
                let (f, o) = g.drop_target(e, self.depth + 1);
                let s = self.step(
                    Do::Made(Seat { r: x, off: vec![0] }, g.layout(e).size, g.count(n) as u32, f),
                    Seat { r: to, off: vec![o as i32] },
                    None,
                    vec![],
                    NONE,
                );
                self.row(s);
            }
            let top = self.code.n as u32;
            one(self, e, 0);
            for r in [me, to] {
                self.addi(r, r, g.layout(e).size as i64);
            }
            self.count_down(x, top);
        } else {
            self.copy(to, 0, me, 0, g.layout(t).size);
            for f in g.clone_fields(t).chunk_by(|x, y| x.0 == y.0) {
                let mut skip = None;
                if f[0].0 != NONE {
                    let is = g.is_variant(t, f[0].0);
                    if is == Is::Never {
                        continue;
                    }
                    if let Is::In(o, k, ..) | Is::Out(o, k, ..) = is {
                        self.tag(k, Self::A, me, o as i32);
                    }
                    skip = self.unless(Self::A, is);
                }
                let mut up = NONE;
                for x in f {
                    if g.unwind {
                        self.row(up);
                    }
                    one(self, x.2, g.field_off(t, x.1) as i64);
                    if g.unwind && g.needs_drop(x.2) {
                        let (f, o) = g.drop_at(x.2, al, self.depth + 1);
                        up = self.step(
                            Do::Drop(f),
                            Seat { r: to, off: vec![g.field_off(t, x.1) as i32 + o as i32] },
                            None,
                            vec![],
                            up,
                        );
                    }
                }
                if let Some(at) = skip {
                    let n = self.code.n as u32;
                    self.patch(at, n);
                }
            }
        }
        if regs {
            let k = g.layout(a).kind;
            if k != 0 {
                self.mem(false, k, Self::R0, Self::SP, room as i32);
            } else if mods(a) != 0 {
                self.mem(false, KPTR, Self::R0, Self::SP, room as i32);
                self.mem(false, KPTR, Self::R1, Self::SP, room as i32 + 8);
            }
        }
        if below != 0 {
            self.addi(Self::SP, Self::SP, below);
        }
        self.glue_leave(3);
        self.ret();
        if g.unwind {
            self.wrote(g, kind::ROWS, start);
        }
    }
}
impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    // ---- operand access
    pub fn alloc(&mut self, id: u32) -> u32 {
        let mut ts = self.temps();
        if self.free & ts == 0 {
            let x = self.free & self.extra;
            if x != 0 {
                ts = if x & !Self::LAST != 0 { x & !Self::LAST } else { x };
            }
        }
        self.take(ts, id)
    }
    /// One of the registers `ts` for temporary `id`.
    #[inline]
    pub fn take(&mut self, ts: u64, id: u32) -> u32 {
        if self.free & ts != 0 {
            let r = (self.free & ts).trailing_zeros();
            self.free &= !(1 << r);
            self.owner[r as usize] = id;
            return r;
        }
        // Evict the oldest temporary.
        let mut best = (u32::MAX, 0);
        let mut m = ts;
        while m != 0 {
            let r = m.trailing_zeros() as usize;
            m &= m - 1;
            if self.owner[r] != u32::MAX && self.owner[r] < best.0 {
                best = (self.owner[r], r as u32);
            }
        }
        let (t, r) = best;
        let l = self.loc[t as usize];
        if l.k == Lk::Addr {
            self.addi(r, l.r as u32, l.off as i64);
        }
        let s = self.slot();
        self.mem(true, KPTR, r, Self::SP, s);
        // The instruction being made may have asked for this register and the offset already.
        if l.k == Lk::Addr && l.off != 0 {
            self.addi(r, l.r as u32, -(l.off as i64));
        }
        self.stats.spills += 1;
        self.loc[t as usize] = Loc { k: Lk::Slot, own: false, r: 0, off: s };
        self.owner[r as usize] = id;
        r
    }
    pub fn slot(&mut self) -> i32 {
        let n = self.slots_free.pop().unwrap_or_else(|| {
            self.nspill += 1;
            self.nspill - 1
        });
        if n >= self.spill_cap {
            self.overflow = true;
        }
        (self.spill_base + n * 8) as i32
    }
    #[inline]
    pub fn release(&mut self, r: u32) {
        if 1 << r & (self.temps() | Self::FTEMPS | Self::ARGS | self.extra) != 0 {
            self.free |= 1 << r;
        }
    }
    /// Consumes one use of temporary `t`.
    #[inline]
    pub fn done(&mut self, t: usize) {
        let u = &mut self.uses[t];
        if *u == 255 {
            return;
        }
        if *u == 0 {
            used_up(t);
        }
        *u -= 1;
        if *u == 0 {
            let l = self.loc[t];
            match l.k {
                Lk::Reg | Lk::Addr => {
                    if l.own {
                        self.release(l.r as u32)
                    }
                }
                Lk::Slot => self.slots_free.push((l.off as u32 - self.spill_base) / 8),
                _ => {}
            }
            self.loc[t].k = Lk::Dead;
        }
    }
    /// Operand `r` is read once more than the instructions say: they name an address once, from which several words are
    /// loaded.
    pub fn read_again(&mut self, r: Ref) {
        if rk(r) == TMP && self.uses[ri(r)] != 255 {
            self.uses[ri(r)] += 1;
        }
    }
    /// Register holding operand `r`; memory operands and constants go to scratch `s`.
    pub fn reg(&mut self, b: &Ir, r: Ref, s: u32) -> u32 {
        match rk(r) {
            TMP => {
                let t = ri(r);
                if b.insts[t].x & CROSS != 0 {
                    let l = cross(b, t);
                    return self.lreg(l, s);
                }
                let l = self.loc[t];
                let out = match l.k {
                    Lk::Reg => l.r as u32,
                    Lk::Slot => {
                        self.mem(false, KPTR, s, Self::SP, l.off);
                        s
                    }
                    Lk::Addr => {
                        self.addi(s, l.r as u32, l.off as i64);
                        s
                    }
                    Lk::Dead => {
                        if Self::HAS_ZR {
                            Self::ZR
                        } else {
                            s
                        }
                    }
                };
                self.done(t);
                out
            }
            LOC => self.lreg(ri(r), s),
            IMM | BIG => {
                let v = b.cval(r).unwrap();
                if v == 0 && Self::HAS_ZR {
                    Self::ZR
                } else {
                    self.movi(s, v);
                    s
                }
            }
            ADDR => {
                let o = !self.home[ri(r)];
                self.addi(s, Self::SP, o as i64);
                s
            }
            _ => {
                self.objaddr(s, ri(r) as u32);
                s
            }
        }
    }
    /// The same as `reg` for an operand that has to be in a vector register, or must not.
    pub fn freg(&mut self, b: &Ir, r: Ref, s: u32) -> u32 {
        let n = self.reg(b, r, s);
        if n < 32 {
            self.mov(s, n);
            s
        } else {
            n
        }
    }
    pub fn ireg(&mut self, b: &Ir, r: Ref, s: u32) -> u32 {
        let n = self.reg(b, r, s);
        if n >= 32 {
            self.mov(s, n);
            s
        } else {
            n
        }
    }
    /// `dst` and `fin` for a float.
    pub fn fdst(&mut self, b: &Ir, i: usize) -> u32 {
        let x = b.insts[i].x;
        if x & CROSS != 0 {
            let h = self.home[cross(b, i)];
            return if (32..64).contains(&h) { h as u32 } else { Self::FA };
        }
        if x & HINT >= HLOC {
            let r = self.home[((x & HINT) - HLOC) as usize];
            if (32..64).contains(&r) {
                self.loc[i] = Loc { k: Lk::Reg, own: false, r: r as u8, off: 0 };
                return r as u32;
            }
        }
        let r = self.take(Self::FTEMPS, i as u32);
        self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 };
        r
    }
    pub fn ffin(&mut self, b: &Ir, i: usize, r: u32) {
        if b.insts[i].x & CROSS != 0 {
            let h = self.home[cross(b, i)];
            if h < 0 {
                self.mem(true, KPTR, r, Self::SP, !h);
            } else if h != i32::MAX {
                self.mov(h as u32, r);
            }
        }
    }
    #[inline]
    pub fn lreg(&mut self, l: usize, s: u32) -> u32 {
        let h = self.home[l];
        if h >= 0 {
            if h == i32::MAX {
                return if Self::HAS_ZR { Self::ZR } else { s };
            }
            h as u32
        } else {
            self.mem(false, self.kinds[l], s, Self::SP, !h);
            s
        }
    }
    /// Base register and offset for a pointer operand, consuming it.
    pub fn base(&mut self, b: &Ir, r: Ref, s: u32) -> (u32, i32) {
        match rk(r) {
            ADDR => (Self::SP, !self.home[ri(r)]),
            TMP if b.insts[ri(r)].x & CROSS == 0 && self.loc[ri(r)].k == Lk::Addr => {
                let l = self.loc[ri(r)];
                self.done(ri(r));
                (l.r as u32, l.off)
            }
            _ => {
                let x = self.reg(b, r, s);
                (
                    if Self::HAS_ZR && x == Self::ZR {
                        self.movi(s, 0);
                        s
                    } else {
                        x
                    },
                    0,
                )
            }
        }
    }
    /// Element address `i`, of elements of size `sz`: if the next instruction reads or writes there, that computes it.
    /// `same`: only by its own size and without an offset.
    pub fn scaled(&mut self, g: &G, b: &Ir, i: usize, sz: u32, same: bool) -> bool {
        let ins = b.insts[i];
        if ins.uses != 1 || ins.x & CROSS != 0 || !matches!(sz, 1 | 2 | 4 | 8) {
            return false;
        }
        let Some(&n) = b.insts.get(i + 1) else { return false };
        if n.a != mk(TMP, i as u32) || !self.modes {
            return false;
        }
        let off = match n.op {
            op::LOAD if n.uses != 0 => n.b,
            // The value has to be there already.
            op::STORE
                if match rk(n.b) {
                    TMP if b.insts[ri(n.b)].x & CROSS == 0 => ri(n.b) != i && self.loc[ri(n.b)].k == Lk::Reg,
                    TMP => (0..i32::MAX).contains(&self.home[cross(b, ri(n.b))]),
                    LOC => (0..i32::MAX).contains(&self.home[ri(n.b)]),
                    IMM => Self::HAS_ZR && b.cval(n.b) == Some(0) || !Self::HAS_ZR,
                    _ => false,
                } =>
            {
                n.x as u32
            }
            _ => return false,
        };
        let small = |s: &Self, r: Ref| match rk(r) {
            LOC => (0..i32::MAX).contains(&s.home[ri(r)]),
            TMP if b.insts[ri(r)].x & CROSS == 0 => s.loc[ri(r)].k != Lk::Slot,
            TMP => (0..i32::MAX).contains(&s.home[cross(b, ri(r))]),
            ADDR => true,
            _ => false,
        };
        if !small(self, ins.a)
            || !small(self, ins.b)
            || rk(ins.b) == ADDR
            || rk(ins.b) == TMP && b.insts[ri(ins.b)].x & CROSS == 0 && self.loc[ri(ins.b)].k != Lk::Reg
        {
            return false;
        }
        if same
            && (g.layout(res(g, b.ltres, n.ty)).size != sz
                || off != 0
                || match rk(ins.a) {
                    ADDR => true,
                    TMP if b.insts[ri(ins.a)].x & CROSS == 0 => {
                        let l = self.loc[ri(ins.a)];
                        l.k == Lk::Addr && l.off != 0
                    }
                    _ => false,
                })
        {
            return false;
        }
        let x = self.reg(b, ins.b, Self::B);
        let (r, off) = self.base(b, ins.a, Self::A);
        self.ix = Some((x, sz.trailing_zeros()));
        self.loc[i] = Loc { k: Lk::Addr, own: false, r: r as u8, off };
        true
    }
    /// Picks the register for the result of instruction `i`.
    #[inline]
    pub fn dst(&mut self, b: &Ir, i: usize) -> u32 {
        let x = b.insts[i].x;
        if x & CROSS != 0 {
            let h = self.home[cross(b, i)];
            if h >= 0 && h != i32::MAX {
                self.clob(i, h as u32);
                return h as u32;
            }
            return Self::A;
        }
        let h = x & HINT;
        if h >= HLOC {
            let r = self.home[(h - HLOC) as usize];
            if r >= 0 && r != i32::MAX {
                self.clob(i, r as u32);
                self.loc[i] = Loc { k: Lk::Reg, own: false, r: r as u8, off: 0 };
                return r as u32;
            }
        } else if h != 0 {
            let r = Self::arg((h - HARG) as usize);
            if self.free & 1 << r != 0 {
                self.free &= !(1 << r);
                self.owner[r as usize] = i as u32;
                self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 };
                return r;
            }
        }
        let r = self.alloc(i as u32);
        self.loc[i] = Loc { k: Lk::Reg, own: true, r: r as u8, off: 0 };
        r
    }
    /// Completes a result: stores values whose home is in the frame.
    #[inline]
    pub fn fin(&mut self, b: &Ir, i: usize, r: u32) {
        if b.insts[i].x & CROSS != 0 {
            let l = cross(b, i);
            let h = self.home[l];
            if h < 0 {
                self.mem(true, KPTR, r, Self::SP, !h);
            }
        }
    }
    pub fn label(b: &Ir, mut l: u32) -> u32 {
        while b.labels[l as usize].alias != 0 {
            l = b.labels[l as usize].alias;
        }
        l
    }
    /// Is something in the frame aligned to more than the stack is?
    pub fn over(&self) -> bool {
        self.aligns > 31
    }
    pub fn homes(&mut self, g: &G, b: &Ir) -> u32 {
        // What a panic drops has to outlive the call of its check.
        let leaf = b.ncalls == 0
            && !b
                .nodes
                .iter()
                .any(|n| n.x & N_STATE != 0 || n.x & N_TO == 0 && g.needs_drop(res(g, b.ltres, n.ty)));
        self.leaf = leaf;
        self.aligns = if self.out_align > 16 { self.out_align } else { 0 };
        let n = b.locals.len();
        let quiet = leaf && b.ndrops != 0; // its only calls were drops, which turned out to do nothing
        self.home.clear();
        self.home.resize(n, i32::MAX);
        self.kinds.clear();
        self.kinds.resize(n, KPTR);
        self.keys.clear();
        let mut mem = (b.max_args.saturating_sub(Self::NARG as u32) * 8).max(self.out);
        let mut pair = false;
        for i in 0..n {
            let l = b.locals[i];
            if l.end == 0 && l.weight == 0 && !pair {
                continue;
            }
            let lay = if l.ty == Ty::NONE {
                Layout { size: 8, lg: 3, kind: KPTR }
            } else {
                g.layout(res(g, b.ltres, l.ty))
            };
            if lay.kind != 0 {
                self.kinds[i] = lay.kind;
            }
            if l.flags & MEM != 0 || pair {
                let (mut sz, mut al) = if lay.kind == 0 { (lay.size, lay.align()) } else { (8, 8) };
                if l.flags & DFLAG != 0 && l.ty != Ty::NONE {
                    if !g.needs_drop(res(g, b.ltres, l.ty)) {
                        continue;
                    }
                    (sz, al) = (1, 1);
                }
                mem = (mem + al - 1) & !(al - 1);
                self.aligns |= al;
                self.home[i] = !(mem as i32);
                mem += sz;
                pair = l.flags & PAIR != 0;
                continue;
            }
            self.keys.push((l.start, i as u32));
        }
        mem = (mem + 7) & !7;
        let (leaf, held) = if self.over() {
            self.leaf = false;
            (false, Self::KEEPSP)
        } else {
            (leaf, 0)
        };
        // Extend ranges over loops, then linear scan with eviction by weight.
        if b.unsorted {
            self.keys.sort_unstable();
        }
        let mut avail = if leaf {
            Self::ARGS & Self::LEAF | Self::LOCALS
        } else {
            Self::LOCALS
        };
        let mut act: [(u32, u32); 64] = [(0, 0); 64]; // (end, local + 1) per register
        self.saved = Self::CALLEE & held;
        self.busy = held;
        if b.cabi {
            avail &= !Self::ARGS;
        } else {
            for (i, &p) in b.params.iter().enumerate() {
                if leaf && i < Self::NARG {
                    avail &= !(1 << Self::arg(i));
                    if p >> 30 == PM_REG
                        && self.kinds[p as usize] & FL == 0
                        && self.home[p as usize] == i32::MAX
                        && b.locals[p as usize].end != 0
                    {
                        self.home[p as usize] = Self::arg(i) as i32;
                        self.busy |= 1 << Self::arg(i);
                    }
                }
            }
        }
        for ki in 0..self.keys.len() {
            let (start, i) = self.keys[ki];
            if self.home[i as usize] != i32::MAX {
                continue;
            }
            let mut l = b.locals[i as usize];
            let lp = b.loops[l.loopid as usize];
            if lp.end > l.end {
                l.end = lp.end;
                l.call_e = lp.calls;
            }
            let crosses = l.call_s != l.call_e && !quiet;
            let mut got = 64;
            let (avail, callee) = if self.kinds[i as usize] & FL == 0 {
                (avail, Self::CALLEE & !held)
            } else {
                (Self::FLOCALS, Self::FCALLEE)
            };
            if !crosses {
                for mut m in [avail & !Self::LAST, avail & Self::LAST] {
                    while m != 0 && got == 64 {
                        let r = m.trailing_zeros();
                        if act[r as usize].0 <= start {
                            got = r;
                        }
                        m &= m - 1;
                    }
                }
            }
            if got == 64 {
                let mut m = callee;
                while m != 0 {
                    let r = m.trailing_zeros();
                    if act[r as usize].0 <= start {
                        got = r;
                        break;
                    }
                    m &= m - 1;
                }
            }
            if got == 64 {
                // All taken: the lightest value goes to the frame.
                let mut w = l.weight;
                let mut v = 64;
                let mut m = callee;
                while m != 0 {
                    let r = m.trailing_zeros() as usize;
                    m &= m - 1;
                    let o = act[r].1;
                    let ow = b.locals[o as usize - 1].weight;
                    if ow < w {
                        w = ow;
                        v = r;
                    }
                }
                if v != 64 {
                    let o = act[v].1 as usize - 1;
                    self.home[o] = !(mem as i32);
                    got = v as u32;
                } else {
                    self.home[i as usize] = !(mem as i32);
                }
                mem += 8;
                if v == 64 {
                    continue;
                }
            }
            self.home[i as usize] = got as i32;
            self.busy |= 1 << got;
            act[got as usize] = (l.end + 1, i + 1);
            if callee >> got & 1 != 0 {
                self.saved |= 1 << got;
            }
            self.stats.reglocals += 1;
        }
        self.stats.locals += self.keys.len();
        mem
    }
    pub fn go(&mut self, g: &G, b: &Ir, is_main: bool) {
        self.isa_bits = if self.any { 0 } else { g.isa };
        self.uses.clear();
        self.uses.extend(b.insts.iter().map(|i| i.uses));
        let mem = self.homes(g, b);
        self.spill_base = mem;
        self.nspill = 0;
        self.slots_free.clear();
        self.frame = (mem + self.spill_cap * 8 + 15) & !15;
        self.win = b.win;
        if b.win {
            self.frame += crate::cabi::WIN_ROOM;
        }
        self.vecs.of.clear();
        self.vecs.avx = false;
        if Self::VECS && !b.win && (b.lib & crate::pre::OPT != 0 || g.opt.has(crate::opt::VECTORS)) {
            let free = (Self::FLOCALS & !self.busy) >> 32;
            let certain = self.isa_bits & crate::features::isa::AVX != 0;
            self.vecs.plan(g, b, &self.home, free as u32, certain);
        }
        let vecs = !self.vecs.of.is_empty();
        self.modes = b.lib & crate::pre::OPT != 0 || g.opt.has(crate::opt::MODES);
        self.nudge.on = b.lib & crate::pre::OPT != 0 || g.opt.has(crate::opt::PLACE);
        self.nudge.backs.clear();
        self.nudge.done = 0;
        self.extra = if !self.modes || b.cabi {
            0
        } else if self.leaf {
            Self::EXTRA & !self.busy
        } else {
            Self::EXTRA
        };
        for _ in 0..self.more {
            let m = Self::CALLEE & !self.saved & !self.busy;
            if m == 0 {
                break;
            }
            let r = 1 << m.trailing_zeros();
            self.saved |= r;
            self.extra |= r;
        }
        self.free = self.temps() | Self::FTEMPS | self.extra | if b.ncalls != 0 { Self::ARGS } else { 0 };
        self.owner = [u32::MAX; 64];
        self.lazy = 0;
        self.vex = false;
        self.fix.clear();
        self.cold.clear();
        self.rets.clear();
        self.sites.raw.clear();
        self.rows.clear();
        self.steps.clear();
        self.now = NONE;
        self.nodes.clear();
        self.nodes.resize(b.nodes.len(), NONE - 1);
        self.nat = 0;
        (self.start, self.tracks) = (self.code.n as u32, b.track);
        self.labpos.clear();
        self.labpos.resize(b.labels.len(), u32::MAX);
        if self.loc.len() < b.insts.len() {
            self.loc.resize(b.insts.len() * 2, DEADL);
        }
        if g.lines {
            let at = self.start;
            self.lines.begin(g, b, at);
        }
        self.enter();
        if b.win {
            self.win_regs(true);
        }
        if b.cabi {
            self.c_params(g, b);
        } else {
            self.params(g, b);
        }
        if b.ndrops != 0 {
            self.flags(b);
        }
        // Body.
        let n = b.insts.len();
        let n_ = n;
        let mut i = 0;
        let mut returns = false;
        // Where something else is due next; the program may not want to know.
        let at = |k: usize| {
            if g.unwind {
                b.due.get(k).map_or(usize::MAX, |d| d.0 as usize)
            } else {
                usize::MAX
            }
        };
        // And where the next line begins.
        let new = |k: usize| b.notes.lines.get(k).map_or(usize::MAX, |l| l.i as usize);
        let (mut nd, mut nl) = (0, 0);
        let mut next = at(0).min(new(0));
        while i < n {
            let ins = &b.insts[i];
            if next <= i {
                if at(nd) <= i {
                    while at(nd) <= i {
                        nd += 1;
                    }
                    self.now = self.node(g, b, b.due[nd - 1].1);
                    self.row(self.now);
                }
                if new(nl) <= i {
                    while new(nl) <= i {
                        nl += 1;
                    }
                    let n = self.code.n as u32;
                    self.lines.row(&b.notes.lines[nl - 1], n);
                }
                next = at(nd).min(new(nl));
            }
            self.cur = i as u32;
            // Few fns have it, and only those are to pay for it.
            if self.vecs.avx {
                self.vex = self.vecs.safe(i);
                if self.vecs.clean(i) {
                    self.vec_end();
                }
            }
            let step = if vecs { self.vecs.step(i) } else { None };
            if let Some(s) = step {
                self.vec_sync(true, s.out);
            }
            match ins.op {
                op::LABEL => {
                    self.lazy = 0;
                    let l = Self::label(b, ins.a);
                    if !self.nudge.pads.is_empty() {
                        self.pad(l);
                    }
                    self.labpos[l as usize] = self.code.n as u32;
                }
                op::JMP => {
                    if !(i + 1 < n
                        && b.insts[i + 1].op == op::LABEL
                        && Self::label(b, b.insts[i + 1].a) == Self::label(b, ins.a))
                    {
                        self.jump(b, ins.a);
                    }
                    i = self.skip(b, i);
                    continue;
                }
                op::TRAP => {
                    if (ins.a, ins.b) == (0, 1) {
                        self.halt();
                    } else if g.lines && !Self::HAS_ZR {
                        let n = self.code.n as u32;
                        let was = self.lines.fails(g, b, n, i as u32);
                        self.jump_cold();
                        let n = self.code.n as u32;
                        self.lines.back(n, was);
                    } else {
                        self.jump_cold();
                    }
                    i = self.skip(b, i);
                    continue;
                }
                op::RETG => {
                    if self.vecs.dirty(i) {
                        self.vec_end();
                    }
                    let t = g.inner(res(g, b.ltres, ins.ty));
                    let l = g.layout(t);
                    if b.cabi && l.kind == 0 && !g.is_unit(t) {
                        self.c_give(g, b, *ins, t);
                        returns = true;
                        i = self.skip(b, i);
                        if i < n_ {
                            self.jump_end();
                        }
                        continue;
                    }
                    let (n, o) = self.base(b, ins.a, Self::A);
                    if mods(t) != 0 && g.is_fat(t) {
                        if Self::R0 == Self::A {
                            self.mem(false, KPTR, Self::R1, n, o + 8);
                            self.mem(false, KPTR, Self::R0, n, o);
                        } else {
                            self.mem(false, KPTR, Self::R0, n, o);
                            self.mem(false, KPTR, Self::R1, n, o + 8);
                        }
                    } else if l.kind != 0 {
                        self.mem(false, l.kind, if b.cabi && l.kind & FL != 0 { 32 } else { Self::R0 }, n, o);
                    } else if !g.is_unit(t) {
                        let d = self.reg(b, ins.b, Self::B);
                        self.copy(d, 0, n, o, l.size);
                    }
                    returns = true;
                    i = self.skip(b, i);
                    if i < n_ {
                        self.jump_end();
                    }
                    continue;
                }
                op::SIZEOF => {
                    if ins.uses != 0 {
                        let v = g.about(ins.a, res(g, b.ltres, ins.ty));
                        let d = self.dst(b, i);
                        self.movi(d, v);
                        self.fin(b, i, d);
                    }
                }
                // Evaluated even if nobody uses it: that may fail.
                op::ACONST | op::ACADDR => {
                    let v = crate::ceval::inst(g, ConstId::at(ins.a), res(g, b.ltres, Ty::of_bits(ins.b)));
                    if g.kinsts[v as usize].over {
                        self.jump_cold();
                    }
                    if ins.uses != 0 {
                        let d = self.dst(b, i);
                        if ins.op == op::ACONST {
                            self.movi(d, g.kinsts[v as usize].val);
                        } else {
                            let o = crate::ceval::obj(g, v);
                            self.objaddr(d, o);
                        }
                        self.fin(b, i, d);
                    }
                }
                op::PICK => {
                    let k = b.insts[ri(ins.a)];
                    let own = g.kinsts
                        [crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b))) as usize]
                        .holds
                        != 0;
                    let (x, y) = (self.reg(b, ins.a, Self::A), self.reg(b, ins.b, Self::B));
                    let d = self.dst(b, i);
                    self.mov(d, if own { y } else { x });
                    self.fin(b, i, d);
                }
                op::FNADDR => {
                    if ins.uses != 0 {
                        let t = res(g, b.ltres, Ty::of_bits(ins.b));
                        let vt = if ins.a != 0 {
                            Some(g.data_of(ins.a, t, self.depth + 1))
                        } else {
                            None
                        };
                        let d = self.dst(b, i);
                        if let Some(o) = vt {
                            self.objaddr(d, o);
                        } else {
                            let code = g.code_of(t, self.depth + 1);
                            self.codeaddr(d, RelocTarget::Address(code).bits());
                        }
                        self.fin(b, i, d);
                    }
                }
                op::THREAD => {
                    if ins.uses != 0 {
                        let over = if vecs { self.vecs.over(i) } else { 0 };
                        self.vec_sync(true, over);
                        let d = self.dst(b, i);
                        self.threadaddr(d, ri(ins.a) as u32);
                        self.fin(b, i, d);
                        self.vec_sync(false, over);
                    }
                }
                op::RET => {
                    if self.vecs.dirty(i) {
                        self.vec_end();
                    }
                    if b.cabi && ins.a != NOREF && self.k(g, b, b.ret) & FL != 0 {
                        let r = self.reg(b, ins.a, 32);
                        if r != 32 {
                            self.mov(32, r);
                        }
                    } else if ins.a != NOREF {
                        self.give(b, *ins);
                    }
                    returns = true;
                    if is_main && b.ret == t::UNIT {
                        self.movi(Self::R0, 0);
                    }
                    i = self.skip(b, i);
                    if i < n {
                        self.jump_end();
                    }
                    continue;
                }
                op::CALL | op::CALLG => {
                    let x = ins.b as usize;
                    if b.extra[x] & SIMDC != 0 {
                        if self.extra != 0 {
                            self.clear_extra(b, x);
                        }
                        let asm = vecs && self.vecs.over(i) != 0 && crate::vecs::callee_name(g, b, ins) == "asm_";
                        if asm {
                            self.vec_sync(true, self.vecs.over(i));
                        }
                        if self.simd(g, b, i) {
                            if asm {
                                self.vec_sync(false, self.vecs.over(i));
                            }
                            if let Some(s) = step {
                                self.vec_sync(false, s.back);
                            }
                            i += 1;
                            continue;
                        }
                    }
                    if vecs {
                        let mut out = self.vecs.over(i);
                        for j in 0..(b.extra[x] & NARGS) as usize {
                            out |= self.vec_set(b.extra[x + 2 + j]);
                        }
                        self.vec_sync(true, out);
                    }
                    if self.vecs.dirty(i) {
                        self.vec_end();
                    }
                    self.call(g, b, i);
                    if vecs {
                        self.vec_sync(false, self.vecs.over(i) | self.vec_set(b.extra[x + 1]));
                    }
                }
                op::RET2 => {
                    if ins.uses != 0 {
                        let r = self.dst(b, i);
                        self.mov(r, Self::R1);
                        self.fin(b, i, r);
                    }
                }
                op::BRT | op::BRF => self.branch(g, b, *ins),
                op::WHEN => {
                    i = self.when(g, b, i);
                    continue;
                }
                op::SET => {
                    let l = ins.a as usize;
                    let h = self.home[l];
                    if h == i32::MAX {
                        if rk(ins.b) == TMP {
                            self.reg(b, ins.b, Self::A);
                        }
                    } else if h < 0 {
                        let r = self.reg(b, ins.b, Self::A);
                        self.mem(true, self.kinds[l], r, Self::SP, !h);
                    } else {
                        let h = h as u32;
                        self.clob(i, h);
                        match b.cval(ins.b) {
                            Some(v) => self.movi(h, v),
                            _ => {
                                let r = self.reg(b, ins.b, h);
                                self.mov(h, r);
                            }
                        }
                    }
                }
                op::SETVAR => self.variant_op(g, b, i),
                op::STORE => {
                    let k = self.k(g, b, ins.ty);
                    let ix = self.ix.take();
                    if matches!(rk(ins.b), IMM | BIG)
                        && k & FL == 0
                        && self.modes
                        && self.fits(k, b.cval(ins.b).unwrap())
                    {
                        let (n, off) = self.base(b, ins.a, Self::B);
                        self.store_i(k, b.cval(ins.b).unwrap(), n, ix, off + ins.x as i32);
                    } else {
                        let v = self.reg(b, ins.b, Self::A);
                        let (n, off) = self.base(b, ins.a, Self::B);
                        self.memx(true, k, v, n, ix, off + ins.x as i32);
                    }
                }
                op::COPY => {
                    let x = [
                        b.extra[ins.a as usize],
                        b.extra[ins.a as usize + 1],
                        b.extra[ins.a as usize + 2],
                        b.extra[ins.a as usize + 3],
                    ];
                    let l = g.layout(res(g, b.ltres, ins.ty));
                    let (mut from, mut to) = (None, None);
                    if vecs {
                        let whole = |r: Ref, off: u32| self.vecs.at(r).filter(|v| off == 0 && v.1 == l.size);
                        (to, from) = (whole(x[0], x[1]), whole(x[2], x[3]));
                    }
                    if let (Some(d), Some(s)) = (to, from) {
                        self.vec_mov(d.0, s.0, l.size);
                        i += 1;
                        continue;
                    }
                    if let Some(s) = from {
                        let (d, d0) = self.base(b, x[0], Self::A);
                        self.vec_mem(true, s.0, l.size, d, d0 + x[1] as i32);
                        if let Some(s) = step {
                            self.vec_sync(false, s.back);
                        }
                        i += 1;
                        continue;
                    }
                    let (s, so) = self.base(b, x[2], Self::B);
                    if let Some(d) = to {
                        self.vec_mem(false, d.0, l.size, s, so + x[3] as i32);
                        i += 1;
                        continue;
                    }
                    let (d, d0) = self.base(b, x[0], Self::A);
                    let whole = ins.x & WHOLE != 0;
                    let (d0, so) = (d0 + x[1] as i32, so + x[3] as i32);
                    if self.vecs.safe(i) && crate::vecs::copies_wide(whole, l) {
                        for at in (0..l.size as i32).step_by(32) {
                            self.vec_mem(false, 0, 32, s, so + at);
                            self.vec_mem(true, 0, 32, d, d0 + at);
                        }
                    } else if whole && l.size == 32 && Self::VECS {
                        // Both are read first: they may overlap.
                        self.vec_mem(false, 0, 16, s, so);
                        self.vec_mem(false, 1, 16, s, so + 16);
                        self.vec_mem(true, 0, 16, d, d0);
                        self.vec_mem(true, 1, 16, d, d0 + 16);
                    } else if whole && l.size == 16 {
                        self.copy16(d, d0, s, so);
                    } else {
                        self.copy(d, d0, s, so, l.size);
                    }
                }
                op::FILL => {
                    // the same where it is a constant, `[const { MaybeUninit::uninit() }; N]`
                    let v = b.extra[ins.a as usize + 2];
                    if rk(v) == TMP && b.insts[ri(v)].op == op::ACADDR && {
                        let k = b.insts[ri(v)];
                        let o = crate::ceval::obj(
                            g,
                            crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b))),
                        );
                        let o = g.ob(o as usize);
                        o.unset.first().is_some_and(|r| *r == (0, o.bytes.len() as u32))
                    } {
                        self.drop1(b, b.extra[ins.a as usize]);
                        self.drop1(b, v);
                    } else {
                        self.fill(g, b, i);
                    }
                }
                op::NOP | op::INITP | op::MOVEP | op::VARP => {}
                op::DROP => {
                    let over = if vecs { self.vecs.over(i) } else { 0 };
                    self.vec_sync(true, over);
                    if self.vecs.dirty(i) {
                        self.vec_end();
                    }
                    self.drop_value(g, b, i);
                    self.vec_sync(false, over);
                }
                op::DSET => self.set_flags(b, *ins),
                op::CHKIDX | op::CHKLE | op::CHKNE => {
                    let k = if ins.op == op::CHKNE {
                        g.layout(res(g, b.ltres, ins.ty)).kind
                    } else {
                        KPTR
                    };
                    self.check(b, *ins, k);
                    self.opnds = (Opnd::No, Opnd::No);
                }
                op::FENCE => self.fence(ins.a != 0),
                op::HIDE => self.drop1(b, ins.a),
                _ => {
                    // Pure or trapping value producers.
                    if ins.uses == 0
                        && matches!(ins.op, op::LOAD | op::PADD | op::FIELD | op::ELEM | op::CAST | op::FCONST
                            | op::UMULH | op::ISVAR | op::DISC | op::PICK | op::UN | op::ROR | op::BITS
                                | op::WMUL..=op::GE | op::AND..=op::OR | op::NOT | op::WNEG)
                    {
                        self.drop_ops(b, i);
                    } else if ins.x != FUSED {
                        if ins.op == op::ISVAR || ins.op == op::DISC {
                            self.variant_op(g, b, i);
                        } else {
                            self.value(g, b, i);
                        }
                    }
                }
            }
            if let Some(s) = step {
                self.vec_sync(false, s.back);
            }
            i += 1;
        }
        // What follows does not belong to an instruction of which `vecs` knows, and the next fn may not have AVX.
        self.vex = false;
        // Epilogue.
        let end = self.code.n as u32;
        for j in 0..self.rets.len() {
            let at = self.rets[j] as usize;
            self.patch(at, end);
        }
        if returns {
            self.leave();
        }
        // Cold traps: one call per site, so the return address identifies it.
        let (mut k, mut was) = (0, usize::MAX);
        for j in 0..self.cold.len() {
            let s = self.cold[j];
            if g.unwind && !b.due.is_empty() {
                // Mostly in the order of the instructions.
                let i = s.i & !BY0;
                if k != 0 && b.due[k - 1].0 > i {
                    k = b.due.partition_point(|d| d.0 <= i);
                } else {
                    while k < b.due.len() && b.due[k].0 <= i {
                        k += 1;
                    }
                }
                if k != was {
                    was = k;
                    let d = self.node(g, b, if k == 0 { NONE } else { b.due[k - 1].1 });
                    self.row(d);
                }
            }
            let was = if g.lines {
                let n = self.code.n as u32;
                self.lines.far(b, s.i & !BY0, n);
                self.lines.fails(g, b, n, s.i)
            } else {
                None
            };
            let t = self.trap();
            self.patch(s.at as usize, t);
            self.site(s);
            if was.is_some() {
                let n = self.code.n as u32;
                self.lines.back(n, was);
            }
        }
        let mut miss = u32::MAX;
        for j in 0..self.fix.len() {
            let (at, l) = self.fix[j];
            let mut t = self.labpos[l as usize];
            if t == u32::MAX {
                if miss == u32::MAX {
                    miss = self.trap();
                }
                t = miss;
            }
            self.patch(at as usize, t);
        }
    }
    /// Notes a call that ends here.
    #[inline]
    pub fn site(&mut self, s: Site) {
        self.sites.raw.push(Site { at: self.code.n as u32, ..s });
    }
    /// Call `i` ends here.
    fn called(&mut self, g: &G, b: &Ir, i: u32, target: CodeRef) {
        while self.nat < b.at.len() && b.at[self.nat].i < i {
            self.nat += 1;
        }
        let Some(a) = b.at.get(self.nat) else { return };
        if a.i != i {
            return;
        }
        if a.what() == pn::MAY {
            let f = target
                .as_fn()
                .or_else(|| target.as_instance().and_then(|i| g.told_of(i).as_fn()));
            if !f.is_some_and(|f| g.fns[f].track) {
                return;
            }
        }
        self.site(Site { at: 0, i, x: Opnd::No, y: Opnd::No });
    }
    /// The jump at `at` goes to the panic routine.
    #[inline]
    pub fn cold_at(&mut self, at: u32) {
        self.cold.push(Site { at, i: self.cur, x: self.opnds.0, y: self.opnds.1 });
    }
    fn track(&mut self, g: &G, b: &Ir) {
        g.ask_report();
        let (start, up) = (self.start, self.up());
        self.sites.end(g, b, start, up);
    }
    /// The `nop`s in front of a label.
    #[cold]
    fn pad(&mut self, l: u32) {
        let Some(&(at, n)) = self.nudge.pads.get(self.nudge.done) else {
            return;
        };
        if at == l {
            self.nudge.done += 1;
            self.nops(n);
        }
    }
    /// A jump back to label `l` ends here.
    #[inline(always)]
    pub fn back(&mut self, l: u32) {
        if self.nudge.on {
            self.nudge
                .backs
                .push(Back { label: l, top: self.labpos[l as usize], end: self.code.n as u32 });
        }
    }
    /// Skips unreachable instructions after a jump; returns the next index to process.
    pub fn skip(&mut self, b: &Ir, i: usize) -> usize {
        self.free |= self.temps() | Self::FTEMPS | self.extra;
        self.lazy = 0;
        let mut j = i + 1;
        while j < b.insts.len() && b.insts[j].op != op::LABEL {
            j += 1;
        }
        j
    }
    /// Incoming register `r` of a parameter whose class was unknown in the generic body: spill to its local.
    pub fn param_mem(&mut self, g: &G, b: &Ir, p: u32, r: u32) {
        let l = (p & 0x3fff_ffff) as usize;
        let h = self.home[l];
        if h == i32::MAX {
            return;
        }
        match p >> 30 {
            PM_LO => {
                let t = g.inner(res(g, b.ltres, b.locals[l].ty));
                let k = if g.is_fat(t) { KPTR } else { g.layout(t).kind };
                self.mem(true, k, r, Self::SP, !h);
            }
            PM_HI => self.mem(true, KPTR, r, Self::SP, !h + 8),
            _ => {
                let n = g.layout(res(g, b.ltres, b.locals[l].ty)).size;
                if r == Self::B {
                    self.mov(Self::A, Self::B);
                    self.copy(Self::SP, !h, Self::A, 0, n);
                } else {
                    self.copy(Self::SP, !h, r, 0, n);
                }
            }
        }
    }
    pub fn params(&mut self, g: &G, b: &Ir) {
        if b.sret != NOREF {
            let h = self.home[ri(b.sret)];
            if h < 0 {
                self.mem(true, KPTR, Self::SRET, Self::SP, !h);
            } else if h != i32::MAX {
                self.mov(h as u32, Self::SRET);
            }
        }
        // Register parameters first: homes never alias another incoming argument register.
        for (i, &p) in b.params.iter().enumerate().take(Self::NARG) {
            let r = Self::arg(i);
            if p >> 30 != 0 {
                self.param_mem(g, b, p, r);
                continue;
            }
            let h = self.home[p as usize];
            if h < 0 {
                self.mem(true, self.kinds[p as usize], r, Self::SP, !h);
            } else if h != i32::MAX {
                self.mov(h as u32, r);
            }
        }
        for (i, &p) in b.params.iter().enumerate().skip(Self::NARG) {
            let (up, off) = self.stack_param(i);
            if p >> 30 != 0 {
                self.mem(false, KPTR, Self::B, up, off);
                self.param_mem(g, b, p, Self::B);
                continue;
            }
            let h = self.home[p as usize];
            if h == i32::MAX {
                continue;
            }
            let r = if h < 0 { Self::A } else { h as u32 };
            self.mem(false, KPTR, r, up, off);
            if h < 0 {
                self.mem(true, self.kinds[p as usize], r, Self::SP, !h);
            }
        }
    }
    #[inline]
    pub fn k(&self, g: &G, b: &Ir, t: Ty) -> u8 {
        if mods(t) != 0 {
            return KPTR;
        }
        if t.is_local() {
            return g.layout(b.ltres[t.local_number() as usize]).kind;
        }
        Layout::unpack(g.lay.read(t)).kind
    }
    /// The instruction's operands are not needed after all.
    pub fn drop_ops(&mut self, b: &Ir, i: usize) {
        let ins = b.insts[i];
        self.drop1(b, ins.a);
        if matches!(ins.op, op::ELEM | op::UMULH | op::PICK | op::ROR | op::WMUL..=op::GE | op::AND..=op::OR) {
            self.drop1(b, ins.b);
        }
    }
    pub fn drop1(&mut self, b: &Ir, r: Ref) {
        if rk(r) == TMP && b.insts[ri(r)].x & CROSS == 0 && self.uses[ri(r)] > 0 {
            self.done(ri(r));
        }
    }
    #[inline]
    pub fn clob(&mut self, i: usize, h: u32) {
        if self.lazy >> h & 1 != 0 {
            self.unlazy(i, h);
        }
    }
    /// Local register `h` is about to change: compute addresses that still refer to it. Into the frame, since a
    /// register that is free may hold an operand that the instruction being made has yet to read.
    #[cold]
    pub fn unlazy(&mut self, upto: usize, h: u32) {
        for t in 0..upto {
            let l = self.loc[t];
            if l.k == Lk::Addr && !l.own && l.r as u32 == h && self.live_lazy.contains(&(t as u32)) {
                let s = self.slot();
                self.addi(h, h, l.off as i64);
                self.mem(true, KPTR, h, Self::SP, s);
                self.addi(h, h, -(l.off as i64));
                self.loc[t] = Loc { k: Lk::Slot, own: false, r: 0, off: s };
            }
        }
        // Those that refer to other registers still wait.
        let mut v = std::mem::take(&mut self.live_lazy);
        v.retain(|&t| self.loc[t as usize].k == Lk::Addr);
        self.live_lazy = v;
        self.lazy &= !(1 << h);
    }

    /// Result `i` = pointer `x` + `off`, kept lazy when possible.
    pub fn address(&mut self, b: &Ir, i: usize, x: Ref, off: i32) {
        let ins = b.insts[i];
        let owned = rk(x) == TMP
            && b.insts[ri(x)].x & CROSS == 0
            && self.uses[ri(x)] == 1
            && matches!(self.loc[ri(x)].k, Lk::Reg | Lk::Addr)
            && {
                let l = self.loc[ri(x)];
                l.own && self.temps() >> l.r & 1 != 0
            };
        let (n, o) = self.base(b, x, Self::A);
        let hint = ins.x & HINT;
        if ins.x & CROSS == 0 && hint < HLOC {
            if n == Self::SP {
                self.loc[i] = Loc { k: Lk::Addr, own: false, r: Self::SP as u8, off: o + off };
                return;
            }
            if owned {
                self.free &= !(1 << n);
                self.owner[n as usize] = i as u32;
                self.loc[i] = Loc { k: Lk::Addr, own: true, r: n as u8, off: o + off };
                return;
            }
            if rk(x) == LOC && n != Self::A {
                self.loc[i] = Loc { k: Lk::Addr, own: false, r: n as u8, off: o + off };
                if self.lazy == 0 {
                    self.live_lazy.clear();
                }
                self.lazy |= 1 << n;
                self.live_lazy.push(i as u32);
                return;
            }
        }
        let d = self.dst(b, i);
        self.addi(d, n, (o + off) as i64);
        self.fin(b, i, d);
    }
    /// Is the vector at `r` what the call just before the one at `i` made, with nothing in between? Then the first
    /// vector register has it.
    pub fn just(&self, g: &G, b: &Ir, i: usize, r: Ref, t: Ty) -> bool {
        let (j, n, l) = self.vlast;
        n == self.code.n
            && l == r
            && r != NOREF
            && rk(r) == ADDR
            && j < i
            && b.insts[j + 1..i].iter().all(|x| x.op == op::NOP)
            && g.layout(t).size <= 16
            && {
                let c = b.insts[j];
                matches!(c.op, op::CALL | op::CALLG)
                    && b.extra[c.b as usize + 1] == r
                    && g.layout(crate::cabi::callee(g, b, c.a).1).size == g.layout(t).size
            }
    }
    /// The instructions of a call with `SIMDC` use registers of arguments as they like: its operands at `x` go
    /// elsewhere.
    #[cold]
    fn clear_extra(&mut self, b: &Ir, x: usize) {
        for j in 1..2 + (b.extra[x] & NARGS) as usize {
            let r = b.extra[x + j];
            if r == NOREF || rk(r) != TMP {
                continue;
            }
            let l = self.loc[ri(r)];
            if !l.own || !matches!(l.k, Lk::Reg | Lk::Addr) || 1 << l.r & self.extra & Self::EXTRA == 0 {
                continue;
            }
            let d = self.take(self.temps(), ri(r) as u32);
            self.mov(d, l.r as u32);
            self.release(l.r as u32);
            self.loc[ri(r)].r = d as u8;
        }
    }
    pub fn call(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let x = ins.b as usize;
        if ins.a & GENF != 0 {
            let f = b.gcalls[(ins.a & !GENF) as usize].0;
            if routine_of(f).is_some_and(|r| self.short_routine(b, i, r)) {
                return;
            }
        }
        let mut n = (b.extra[x] & NARGS) as usize;
        let mut sret = b.extra[x + 1];
        let typed = ins.op == op::CALLG;
        let (mut code, mut ptr, mut more, mut cres, mut c, mut virt) =
            (CodeRef::NONE, (NOREF, 0), 0, None, false, (NOREF, 0, 0));
        let rt = if typed {
            g.inner(res(g, b.ltres, ins.ty))
        } else {
            t::UNIT
        };
        if typed {
            self.fl.clear();
            for j in 0..n {
                let (a, t) = (b.extra[x + 2 + j], b.extra[x + 2 + n + j]);
                if t == NONE {
                    self.fl.push((a, 0, 0));
                    continue;
                }
                let t = g.inner(res(g, b.ltres, Ty::of_bits(t)));
                if mods(t) != 0 && g.is_fat(t) {
                    self.fl.push((a, 0, KPTR));
                    self.fl.push((a, 8, KPTR));
                } else {
                    let k = g.layout(t).kind;
                    if k != 0 {
                        self.fl.push((a, 0, k));
                    } else if !g.is_unit(t) {
                        self.fl.push((a, 0, 0));
                    }
                }
            }
            if ins.a & GENF != 0 && is_value_call(b.gcalls[(ins.a & !GENF) as usize].0) {
                (code, ptr, more) = self.call_val(g, b, ins.a);
            } else if b.extra[x] & CCALL != 0 {
                let mut s = crate::cabi::callee(g, b, ins.a);
                let t = if ins.a & GENF != 0 {
                    self.gcallee(g, b, ins.a)
                } else {
                    CodeRef::NONE
                };
                if t.is_virtual() {
                    // The method that is called has a thin pointer there, or a struct of one, which is the same.
                    s.0[0] = t::USIZE;
                    let a = self.fl[0].0;
                    if !t.in_struct() {
                        virt = self.fl.remove(1);
                    } else {
                        self.fl[0].2 = KPTR;
                        virt = (a, 8, KPTR);
                    }
                    if virt.0 == a {
                        self.read_again(a);
                    }
                }
                self.csig = Some(s);
            }
            if self.csig.is_some() {
                let s = self.csig.take().unwrap();
                cres = self.c_args(g, b, &s, &mut sret);
                c = true;
            } else {
                // The second words of fat pointers.
                for j in 1..self.fl.len() {
                    if self.fl[j].1 != 0 {
                        self.read_again(self.fl[j].0);
                    }
                }
            }
            n = self.fl.len();
        }
        let mut target = if ins.a & GENF == 0 {
            g.called(FnId::at(ins.a))
        } else if code != CodeRef::NONE {
            code
        } else if ptr.0 != NOREF {
            CodeRef::NONE
        } else {
            self.gcallee(g, b, ins.a)
        };
        let held = target.in_struct() && virt.0 == NOREF;
        if virt.0 != NOREF {
            ptr.0 = virt.0;
        } else if target.is_virtual() && !held {
            // The receiver arrives as an address. The other word of it says where the vtable is.
            if !typed {
                self.fl.clear();
                for j in 0..n {
                    self.fl.push((b.extra[x + 2 + j], 0, 0));
                }
            }
            virt = self.fl.remove(1);
            ptr.0 = virt.0;
            n = self.fl.len();
        }
        if held && !typed {
            self.fl.clear();
            for j in 0..n {
                self.fl.push((b.extra[x + 2 + j], 0, 0));
            }
        }
        self.place(
            b,
            if typed || held || virt.0 != NOREF {
                NONE
            } else {
                x as u32 + 2
            },
            n,
            ptr.0,
            sret,
        );
        for _ in 0..more {
            self.mem(false, KPTR, Self::arg(0), Self::arg(0), 0);
        }
        // A fn pointer: found last, so that it needs no register of its own while the arguments are placed.
        if virt.0 != NOREF {
            let at = (target.slot_number() * 8) as i32;
            let r = if virt.2 == 0 {
                self.reg(b, virt.0, Self::B)
            } else {
                let (n, off) = self.base(b, virt.0, Self::B);
                self.mem(false, KPTR, Self::B, n, off + virt.1);
                Self::B
            };
            self.mem(false, KPTR, Self::B, r, at);
            target = CodeRef::NONE;
        } else if held {
            self.mem(false, KPTR, Self::B, Self::arg(0), 8);
            self.mem(false, KPTR, Self::B, Self::B, (target.slot_number() * 8) as i32);
            target = CodeRef::NONE;
        } else if ptr.0 != NOREF {
            if ptr.1 == 0 {
                let r = self.reg(b, ptr.0, Self::B);
                self.mov(Self::B, r);
            } else {
                let (n, off) = self.base(b, ptr.0, Self::B);
                self.mem(false, KPTR, Self::B, n, off);
                for _ in 1..ptr.1 {
                    self.mem(false, KPTR, Self::B, Self::B, 0);
                }
            }
        }
        if sret != NOREF {
            let (n, off) = self.base(b, sret, Self::SRET);
            self.addi(Self::SRET, n, off as i64);
        }
        if c {
            for (d, s) in std::mem::take(&mut self.then) {
                self.mov(d, s);
            }
        }
        // System V wants to know, in `al`.
        if let Some(n) = self.vregs.take() {
            if g.target.arch == crate::target::Arch::X64 {
                self.movi(Self::R0, n as i64);
            }
        }
        let was = if g.lines && ins.a & GENF != 0 {
            let n = self.code.n as u32;
            self.lines.shim(g, b, n, ins.a)
        } else {
            None
        };
        if target == CodeRef::NONE {
            self.call_reg(Self::B);
        } else {
            self.call_to(g, target);
        }
        if was.is_some() {
            let n = self.code.n as u32;
            self.lines.back(n, was);
        }
        if self.nat < b.at.len() {
            self.called(g, b, i as u32, target);
        }
        self.free |= Self::ARGS;
        if let Some(r) = cres {
            return self.c_result(r);
        }
        let fl = c && rt != t::NEVER && g.layout(rt).kind & FL != 0; // the result is in the first vector register
        if fl && b.extra[x] & GRET == 0 {
            if ins.x & CROSS != 0 {
                self.ffin(b, i, 32);
            } else if ins.uses != 0 {
                let d = self.fdst(b, i);
                self.mov(d, 32);
            }
            return;
        }
        if c && target == CodeRef::NONE && !fl {
            let k = if rt == t::NEVER { 0 } else { g.layout(rt).kind };
            if k != 0 {
                self.small(Self::R0, k);
            }
        }
        if b.extra[x] & GRET != 0 {
            // The result's class was unknown to the body, which expects it in memory. There it is already if a C fn got
            // the address.
            if sret == NOREF {
                return;
            }
            let fat = mods(rt) != 0 && g.is_fat(rt);
            let k = if fat { KPTR } else { g.layout(rt).kind };
            // In memory, where the call has put it. That may be any address: only of a local there is a `home`.
            if k == 0 {
                return;
            }
            let h = !self.home[ri(sret)];
            self.mem(true, k, if fl { 32 } else { Self::R0 }, Self::SP, h);
            if fat {
                self.mem(true, KPTR, Self::R1, Self::SP, h + 8);
            }
            return;
        }
        if ins.uses != 0 || (i + 1 < b.insts.len() && b.insts[i + 1].op == op::RET2) {
            self.result(b, i);
        }
    }
    /// Call of a value: replaces the first of the flattened arguments. Returns the code to call or a fn pointer with
    /// the number of loads to get at it, and how many more loads the first argument needs.
    #[inline(never)]
    pub fn call_val(&mut self, g: &G, b: &Ir, c: u32) -> (CodeRef, (Ref, u32), u32) {
        let (f, s, n) = b.gcalls[(c & !GENF) as usize];
        let l = if n == TUPLE {
            g.tuple_of(res(g, b.ltres, Ty::of_bits(s)))
        } else {
            &b.gargs[s as usize..(s + n) as usize]
        };
        let (mut t, rest) = (l[0], &l[1..]);
        let a = self.fl[0].0;
        let (mut d, me) = (0, t);
        while mods(t) != 0 {
            t = g.deref(t).1;
            d += 1;
        }
        if f == FCALLM && !(d == 0 && g.is_dyn(t)) {
            let m = self.fl.remove(1).0;
            self.drop1(b, m);
        }
        match g.tys[t] {
            Tk::FnPtr(l, _) if f == FPTR || !g.is_c(t) => {
                self.csig = g.ptr_csig(l, if f == FPTR { rest } else { &[] });
                self.fl.remove(0);
                (CodeRef::NONE, (a, d + (f != FPTR) as u32), 0)
            }
            Tk::Dyn(..) if d == 0 && self.measures => (CodeRef::slot(0), (NOREF, 0), 0),
            Tk::Dyn(..) if d == 0 => (CodeRef::slot(g.call_slot(t)), (NOREF, 0), 0),
            _ if d == 0 && matches!(rest.last(), Some(&(t::UNIT | t::U8))) && g.lends(t) => {
                (self.callee(g, FONCE.into(), g.intern_tuple(&[t])), (NOREF, 0), 0)
            }
            _ if (g.is_dyn(t) || g.is_box(t) || f != FPTR && g.is_c(t)) && g.callable(me).is_some() => {
                (self.callee(g, FSHIM.into(), g.intern_tuple(&[me])), (NOREF, 0), 0)
            }
            Tk::Closure(c, args) if g.clos[c].ncaps != 0 => {
                if d != 0 {
                    self.fl[0].2 = KPTR;
                }
                (self.callee(g, CallableBits::closure(c), args), (NOREF, 0), if d > 1 { d - 1 } else { 0 })
            }
            Tk::Closure(c, args) => {
                self.fl.remove(0);
                self.drop1(b, a);
                (self.callee(g, CallableBits::closure(c), args), (NOREF, 0), 0)
            }
            Tk::FnDef(f, args) => {
                self.fl.remove(0);
                self.drop1(b, a);
                (
                    if self.measures {
                        SOME_CODE
                    } else if g.fns[f].np == 0 {
                        g.called(f)
                    } else {
                        self.callee(g, f.into(), args)
                    },
                    (NOREF, 0),
                    0,
                )
            }
            _ if l.len() == 3 => (self.callee(g, FSHIM.into(), g.intern_tuple(l)), (NOREF, 0), 0),
            _ => fail(0, format!("`{}` cannot be called", g.tyname(t))),
        }
    }
    /// What call target `c` of a body, one with `GENF`, stands for.
    pub fn gcallee(&mut self, g: &G, b: &Ir, c: u32) -> CodeRef {
        let (f, s, n) = b.gcalls[(c & !GENF) as usize];
        let t = if n == TUPLE {
            res(g, b.ltres, Ty::of_bits(s))
        } else {
            g.intern_tuple(&b.gargs[s as usize..(s + n) as usize])
        };
        self.callee(g, f, t)
    }
    /// What a call of generic fn `f` applied to the tuple `t` refers to.
    pub fn callee(&mut self, g: &G, f: CallableBits, t: Ty) -> CodeRef {
        let c = (f.bits().wrapping_mul(0x9E37_79B1) ^ t.bits().wrapping_mul(0x85EB_CA77)) as usize >> 13 & 1023;
        let e = self.icache[c];
        if e.2 != CodeRef::NONE && (e.0, e.1) == (f, t.bits()) {
            return e.2;
        }
        let r = match f.get() {
            _ if self.measures => match f
                .as_fn()
                .filter(|h| g.fns[*h].np != 0 && g.fns[*h].of_trait().is_some() && g.fn_virt((*h).into(), t))
            {
                Some(_) => CodeRef::slot(0),
                None => SOME_CODE,
            },
            Callable::Closure(_) => g.instance_code(f, t, self.depth + 1),
            Callable::Fn(h) if g.fns[h].np == 0 => g.called(h),
            Callable::Fn(h) if g.fns[h].vari && g.own_args(h, t) != t => return self.callee(g, f, g.own_args(h, t)),
            Callable::Fn(h) if g.fns[h].of_trait().is_none() => g.instance_code(f, t, self.depth + 1),
            Callable::Fn(h) if g.fn_virt(h.into(), t) => CodeRef::slot(g.slot_of(h, t)),
            Callable::Fn(h) => g.resolve(h.into(), t, self.depth + 1),
        };
        self.icache[c] = (f, t.bits(), r);
        r
    }
    // ---- what a panic drops
    /// Notes how to unwind the code from `at` on, which `max` has made: its frame, where those locals are in it that a
    /// panic may ask for, and what is due at each call.
    pub fn unwinds<'a>(
        &mut self,
        g: &G,
        b: &Ir,
        at: u32,
        word: u32,
        homes: impl Iterator<Item = (usize, u32, bool)>,
        calls: impl Iterator<Item = (u32, &'a crate::max::Noted, Option<i32>)>,
    ) {
        self.unw.note(at, word);
        if !g.unwind || b.nodes.is_empty() && !b.insts.iter().any(|i| i.op == op::DROP) {
            return;
        }
        self.home.clear();
        self.home.resize(b.locals.len(), i32::MAX);
        self.elsewhere.clear();
        for (l, place, is_address) in homes {
            self.home[l] = !(place as i32);
            self.elsewhere.extend(is_address.then_some(l));
        }
        (self.rows, self.steps) = (vec![], vec![]);
        self.nodes.clear();
        self.nodes.resize(b.nodes.len(), NONE - 1);
        for (end, call, saved) in calls {
            let mut due = self.node(g, b, call.due);
            if let Some(p) = call.piece {
                self.now = due;
                let ins = b.insts[p.drop];
                let x = ins.b as usize;
                let l = &b.extra[x + 1..x + 1 + 2 * b.extra[x] as usize];
                let states: Vec<(u32, u32)> = l.chunks(2).map(|c| (c[0], c[1])).collect();
                let align = if ins.x & DF_PACK != 0 { 0 } else { u8::MAX };
                let place = match saved {
                    Some(at) => Seat { r: NONE, off: vec![at, 0] },
                    None => self.held(b, ins.a, 0),
                };
                let slot = (place.off.len() > 1).then(|| place.off[0]);
                let off = *place.off.last().expect("a place has an offset");
                self.apart(g, b, &states, res(g, b.ltres, ins.ty), slot, off, align);
                // The last of the list is due while the first is dropped.
                due = self.left[self.left.len() - 1 - p.number];
            }
            // The unwinder asks for the byte before the end of the call.
            self.rows.push((end - 1, due));
            self.rows.push((end, NONE));
        }
        self.rows.dedup_by_key(|r| r.1);
        if word != NONE && !self.rows.is_empty() {
            self.wrote(g, b.stop, at);
        }
        self.elsewhere.clear();
    }
    /// From here on node or step `d` is due.
    pub fn row(&mut self, d: u32) {
        if self.rows.last().map_or(NONE, |r| r.1) != d {
            self.rows.push((self.code.n as u32, d));
        }
    }
    /// A new step on top of `up`; its number.
    fn step(&mut self, what: Do, at: Seat, flag: Option<i32>, only: Only, up: u32) -> u32 {
        self.steps.push(Act { what, at, flag, only, up });
        self.steps.len() as u32 - 1
    }
    fn wrote(&mut self, g: &G, k: u8, at: u32) {
        if self.unw.due(g.target.os == "freebsd", k, at, &self.rows, &self.steps) {
            g.ask_unwind();
        }
    }
    /// The step for a node.
    fn node(&mut self, g: &G, b: &Ir, i: u32) -> u32 {
        // From the lowest one up that has no step yet.
        let (mut l, mut i, mut up) = (vec![], i, NONE);
        while i != NONE {
            if self.nodes[i as usize] != NONE - 1 {
                up = self.nodes[i as usize];
                break;
            }
            l.push(i);
            i = b.nodes[i as usize].up;
        }
        for i in l.into_iter().rev() {
            let n = b.nodes[i as usize];
            let t = res(g, b.ltres, n.ty);
            if n.x & N_STATE != 0 {
                self.fut = t;
                let at = self.spot(g, b, &n);
                up = self.step(Do::Store(at.clone(), 0), at, None, vec![], up);
            } else if g.needs_drop(t) && n.x & N_TO == 0 && !(n.x == DF_ONCE as u32 && g.consumed(t)) {
                let (at, x) = (self.spot(g, b, &n), n.x & 255);
                if x == N_FROM {
                    let to = self.spot(g, b, &b.nodes[n.up as usize]);
                    let z = g.layout(t).size;
                    if z != 0 {
                        up = self.step(Do::Store(to, z), at, None, vec![], up);
                    }
                } else if x == N_REST {
                    let n = self.spot(g, b, &b.nodes[n.up as usize]);
                    let (f, o) = g.drop_target(t, self.depth + 1);
                    up = self.step(Do::Rest(n, g.layout(t).size, f), at.at(o as i32), None, vec![], up);
                } else if x == DF_OPEN as u32 {
                    let x = n.b as usize;
                    let st: Vec<(u32, u32)> = b.extra[x + 1..x + 1 + 2 * b.extra[x] as usize]
                        .chunks(2)
                        .map(|c| (c[0], c[1]))
                        .collect();
                    let mut l = vec![];
                    self.pieces(g, b, &st, 0, t, at, u8::MAX, &vec![], &mut l);
                    for (what, at, flag, only) in l.into_iter().rev() {
                        up = self.step(what, at, flag, only, up);
                    }
                } else {
                    let (f, o) = g.drop_target(t, self.depth + 1);
                    let flag = (x == DF_FLAG as u32).then(|| !self.home[n.b as usize]);
                    up = self.step(Do::Drop(f), at.at(o as i32), flag, vec![], up);
                }
            }
            self.nodes[i as usize] = up;
        }
        up
    }
    /// Before `open`: if one of the pieces panics, those behind it are due, then the rest.
    #[allow(clippy::too_many_arguments)]
    fn apart(&mut self, g: &G, b: &Ir, st: &[(u32, u32)], t: Ty, slot: Option<i32>, off: i32, al: u8) {
        self.left.clear();
        if !g.unwind {
            return;
        }
        let at = Seat { r: NONE, off: slot.into_iter().chain([off]).collect() };
        let mut l = vec![];
        self.pieces(g, b, st, 0, t, at, al, &vec![], &mut l);
        let mut up = self.now;
        for (what, at, flag, only) in l.into_iter().rev() {
            self.left.push(up);
            up = self.step(what, at, flag, only, up);
        }
    }
    /// The next piece is about to be dropped.
    fn next_piece(&mut self) {
        if let Some(d) = self.left.pop() {
            self.row(d);
        }
    }
    /// Where `p + off` is while something is being called, see `Fx::findable`.
    fn held(&self, b: &Ir, p: Ref, off: i32) -> Seat {
        let l = match rk(p) {
            ADDR if self.elsewhere.contains(&ri(p)) => return Seat { r: NONE, off: vec![!self.home[ri(p)], off] },
            ADDR => return Seat { r: NONE, off: vec![!self.home[ri(p)] + off] },
            LOC => ri(p),
            TMP => cross(b, ri(p)),
            _ => fail(0, "internal: a panic does not find what to drop"),
        };
        let h = self.home[l];
        if h < 0 {
            return Seat { r: NONE, off: vec![!h, off] };
        }
        if h == i32::MAX || Self::CALLEE >> h & 1 == 0 {
            fail(0, "internal: a panic does not find what to drop");
        }
        Seat { r: h as u32, off: vec![off] }
    }
    /// Where the value of a node is.
    fn spot(&self, g: &G, b: &Ir, n: &Node) -> Seat {
        if n.x & N_AT != 0 {
            return self.held(b, n.p, 0).to(n.off as i32);
        }
        if n.x & N_ENV == 0 {
            return self.held(b, n.p, n.off as i32);
        }
        let at = self.held(b, mk(LOC, 0), g.field_off(self.fut, n.x >> 16) as i32);
        if n.x & N_VIA != 0 {
            at.to(n.off as i32)
        } else {
            at.at(n.off as i32)
        }
    }
    /// What `open` drops, in this order.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn pieces(
        &self,
        g: &G,
        b: &Ir,
        st: &[(u32, u32)],
        q: usize,
        t: Ty,
        at: Seat,
        al: u8,
        only: &Only,
        out: &mut Vec<(Do, Seat, Option<i32>, Only)>,
    ) {
        let own = st[q].1;
        if !g.needs_drop(t) {
            return;
        }
        let kids = b.parts_of(st, q);
        let flag = (own != ST_LIVE && own != ST_DEAD).then(|| !self.home[own as usize]);
        if kids.is_empty() {
            if own != ST_DEAD {
                let (f, o) = g.drop_at(t, al, self.depth + 1);
                out.push((Do::Drop(f), at.at(o as i32), flag, only.clone()));
            }
            return;
        }
        if g.is_box(t) {
            if own == ST_DEAD {
                return;
            }
            self.pieces(g, b, st, q + 1, g.boxed(t), at.at(g.box_ptr(t)).to(0), u8::MAX, only, out);
            out.push((Do::Drop(g.own_drop(g.adt(t).unwrap(), t, self.depth + 1)), at.clone(), flag, only.clone()));
            if let Some((off, a)) = g.box_alloc(t) {
                let (f, o) = g.drop_at(a, u8::MAX, self.depth + 1);
                out.push((Do::Drop(f), at.at(off + o as i32), flag, only.clone()));
            }
            return;
        }
        let al = al.min(g.packed_to(t));
        let kid = |i: u32| kids.binary_search_by_key(&i, |x| x.0).ok().map(|k| kids[k].1);
        for f in g.open_fields(t, |i| kid(i).is_some()).chunk_by(|x, y| x.0 == y.0) {
            if own == ST_DEAD && f.iter().all(|x| kid(x.1).is_none()) {
                continue;
            }
            let Some(only) = Self::variant(g, t, f[0].0, &at, only) else {
                continue;
            };
            for &(_, i, ty) in f {
                let at = at.at(g.field_off(t, i) as i32);
                match kid(i) {
                    Some(k) => self.pieces(g, b, st, k, ty, at, al, &only, out),
                    None => self.pieces(g, b, &[(NONE, own)], 0, ty, at, al, &only, out),
                }
            }
        }
    }
    /// `only`, and that the value at `at` is of variant `v`; `None` if it never is.
    fn variant(g: &G, t: Ty, v: u32, at: &Seat, only: &Only) -> Option<Only> {
        let mut l = only.clone();
        if v != NONE {
            match g.is_variant(t, v) {
                Is::Never => return None,
                Is::Always => {}
                Is::In(o, k, v, n) => l.push((at.at(o as i32), k, v, n, false)),
                Is::Out(o, k, v, n) => l.push((at.at(o as i32), k, v, n, true)),
            }
        }
        Some(l)
    }
    // ---- drop
    /// Drop flags that something may ask for before anything has set them.
    #[inline(never)]
    pub fn flags(&mut self, b: &Ir) {
        for (i, l) in b.locals.iter().enumerate() {
            if l.flags & DFLAG != 0 && l.depth != 0 && self.home[i] != i32::MAX {
                let r = self.bit(l.depth != 1);
                self.mem(true, 8, r, Self::SP, !self.home[i]);
            }
        }
    }
    #[inline(never)]
    pub fn set_flags(&mut self, b: &Ir, ins: Inst) {
        let l = if ins.b == 0 {
            std::slice::from_ref(&ins.a)
        } else {
            &b.extra[ins.a as usize..(ins.a + ins.b) as usize]
        };
        let mut r = NONE;
        for &l in l {
            let h = self.home[l as usize];
            if h != i32::MAX {
                if r == NONE {
                    r = self.bit(ins.x != 0);
                }
                self.mem(true, 8, r, Self::SP, !h);
            }
        }
    }
    /// A register with 0 or 1 in it.
    pub fn bit(&mut self, v: bool) -> u32 {
        if !v && Self::HAS_ZR {
            Self::ZR
        } else {
            self.movi(Self::A, v as i64);
            Self::A
        }
    }
    #[inline(never)]
    pub fn drop_value(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let t = res(g, b.ltres, ins.ty);
        if !g.needs_drop(t) || ins.x & DF_ONCE != 0 && g.consumed(t) {
            return self.drop1(b, ins.a);
        }
        let al = if ins.x & DF_PACK != 0 { 0 } else { u8::MAX };
        if ins.x & DF_OPEN != 0 {
            let x = ins.b as usize;
            let st: Vec<(u32, u32)> = b.extra[x + 1..x + 1 + 2 * b.extra[x] as usize]
                .chunks(2)
                .map(|c| (c[0], c[1]))
                .collect();
            if rk(ins.a) == ADDR {
                self.apart(g, b, &st, t, None, !self.home[ri(ins.a)], al);
                return self.open(g, b, &st, 0, t, (None, !self.home[ri(ins.a)]), al);
            }
            // The address has to outlast several calls.
            let (n, off) = self.base(b, ins.a, Self::A);
            self.addi(Self::A, n, off as i64);
            let s = self.slot();
            self.mem(true, KPTR, Self::A, Self::SP, s);
            self.apart(g, b, &st, t, Some(s), 0, al);
            self.open(g, b, &st, 0, t, (Some(s), 0), al);
            self.slots_free.push((s as u32 - self.spill_base) / 8);
            return;
        }
        let skip = if ins.x & DF_FLAG != 0 {
            self.if_flag(ins.b)
        } else {
            None
        };
        let (target, o) = g.drop_at(t, al, self.depth + 1);
        let (n, off) = self.base(b, ins.a, Self::arg(0));
        self.addi(Self::arg(0), n, off as i64 + o as i64);
        self.bl_drop(g, t, target);
        if let Some(at) = skip {
            let n = self.code.n as u32;
            self.patch(at, n);
        }
    }
    pub fn bl(&mut self, g: &G, target: CodeRef) {
        self.call_to(g, target);
        self.free |= Self::ARGS;
    }
    /// Calls what drops a value of type `t`.
    fn bl_drop(&mut self, g: &G, t: Ty, target: CodeRef) {
        let was = if g.lines {
            let n = self.code.n as u32;
            self.lines.drops(g, n, t)
        } else {
            None
        };
        self.bl(g, target);
        if g.lines {
            let n = self.code.n as u32;
            self.lines.back(n, was);
        }
    }
    /// Skips what follows, up to where the result gets patched to, unless the flag is set.
    pub fn if_flag(&mut self, l: u32) -> Option<usize> {
        Some(self.unless_flag(!self.home[l as usize]))
    }
    /// Drops what is left of the value of type `t` whose path is `st[q].0`, at `at`: the address in a slot, or the
    /// frame, plus an offset, which is aligned to `al`.
    #[allow(clippy::too_many_arguments)]
    pub fn open(&mut self, g: &G, b: &Ir, st: &[(u32, u32)], q: usize, t: Ty, at: (Option<i32>, i32), al: u8) {
        let own = st[q].1;
        if !g.needs_drop(t) {
            return;
        }
        let kids = b.parts_of(st, q);
        if kids.is_empty() {
            if own == ST_DEAD {
                return;
            }
            let skip = if own != ST_LIVE { self.if_flag(own) } else { None };
            let (target, o) = g.drop_at(t, al, self.depth + 1);
            let n = self.at(at, Self::arg(0));
            self.addi(Self::arg(0), n, at.1 as i64 + o as i64);
            self.next_piece();
            self.bl(g, target);
            if let Some(at) = skip {
                let n = self.code.n as u32;
                self.patch(at, n);
            }
            return;
        }
        if g.is_box(t) {
            // What is left in it, then the memory.
            if own == ST_DEAD {
                return;
            }
            let n = self.at(at, Self::A);
            self.mem(false, KPTR, Self::A, n, at.1 + g.box_ptr(t));
            let s = self.slot();
            self.mem(true, KPTR, Self::A, Self::SP, s);
            self.open(g, b, st, q + 1, g.boxed(t), (Some(s), 0), u8::MAX);
            self.slots_free.push((s as u32 - self.spill_base) / 8);
            let skip = if own != ST_LIVE { self.if_flag(own) } else { None };
            let target = g.own_drop(g.adt(t).unwrap(), t, self.depth + 1);
            let more = g.box_alloc(t).map(|(off, a)| {
                let (f, o) = g.drop_at(a, u8::MAX, self.depth + 1);
                (f, off as i64 + o as i64)
            });
            for (target, off) in [Some((target, 0)), more].into_iter().flatten() {
                let n = self.at(at, Self::arg(0));
                self.addi(Self::arg(0), n, at.1 as i64 + off);
                self.next_piece();
                self.bl(g, target);
            }
            if let Some(at) = skip {
                let n = self.code.n as u32;
                self.patch(at, n);
            }
            return;
        }
        let al = al.min(g.packed_to(t));
        let kid = |i: u32| kids.binary_search_by_key(&i, |x| x.0).ok().map(|k| kids[k].1);
        let l = g.open_fields(t, |i| kid(i).is_some());
        for f in l.chunk_by(|x, y| x.0 == y.0) {
            if own == ST_DEAD && f.iter().all(|x| kid(x.1).is_none()) {
                continue;
            }
            let mut skip = None;
            if f[0].0 != NONE {
                let is = g.is_variant(t, f[0].0);
                if is == Is::Never {
                    continue;
                }
                if let Is::In(o, k, ..) | Is::Out(o, k, ..) = is {
                    let n = self.at(at, Self::A);
                    self.tag(k, Self::A, n, at.1 + o as i32);
                }
                skip = self.unless(Self::A, is);
            }
            for &(_, i, ty) in f {
                let at = (at.0, at.1 + g.field_off(t, i) as i32);
                match kid(i) {
                    Some(k) => self.open(g, b, st, k, ty, at, al),
                    None => self.open(g, b, &[(NONE, own)], 0, ty, at, al),
                }
            }
            if let Some(at) = skip {
                let n = self.code.n as u32;
                self.patch(at, n);
            }
        }
    }
    /// Loads what tells the variant of an enum.
    fn tag(&mut self, k: u8, r: u32, n: u32, off: i32) {
        if k & (BOTHW | MIXW) != 0 {
            self.mem(false, KPTR, Self::B, n, off + 8);
        }
        self.mem(false, k & !MIXW, r, n, off);
        if k & BOTHW != 0 {
            self.or(r, Self::B);
        } else if k & MIXW != 0 {
            self.mix(r, Self::B);
        }
    }
    /// Skips what follows unless `r` says so.
    fn unless(&mut self, r: u32, is: Is) -> Option<usize> {
        match is {
            Is::In(_, k, v, n) => {
                let c = self.among(k, r, v, n);
                Some(self.skip_if(c ^ 1))
            }
            Is::Out(_, k, v, n) => {
                let c = self.among(k, r, v, n);
                Some(self.skip_if(c))
            }
            _ => None,
        }
    }
    /// `ISVAR`: known for all values, or the condition.
    #[inline(never)]
    pub fn on_variant(&mut self, g: &G, b: &Ir, ins: Inst) -> Result<bool, u32> {
        let is = g.is_variant(res(g, b.ltres, ins.ty), ins.b);
        let (Is::In(o, k, v, n) | Is::Out(o, k, v, n)) = is else {
            self.drop1(b, ins.a);
            return Ok(is == Is::Always);
        };
        let (r, off) = self.base(b, ins.a, Self::A);
        self.tag(k, Self::A, r, off + o as i32);
        let c = self.among(k, Self::A, v, n);
        Err(if matches!(is, Is::In(..)) { c } else { c ^ 1 })
    }
    /// The `WHEN` at `i` and what depends on it. All that it does between the test and the last choice leaves the flags
    /// alone.
    fn when(&mut self, g: &G, b: &Ir, i: usize) -> usize {
        let is = self.test(g, b, b.insts[i].a);
        let mut j = i + 1;
        while let Some(x) = b.insts.get(j).filter(|x| x.op == op::SET && x.x != 0) {
            let no = x.x == crate::inline::select::UNLESS;
            let (l, v) = (x.a as usize, b.cval(x.b));
            let h = self.home[l];
            self.cur = j as u32;
            let s = match v {
                Some(0) if Self::HAS_ZR => Self::ZR,
                Some(v) => {
                    self.set_const(Self::B, v);
                    Self::B
                }
                None => self.ireg(b, x.b, Self::B),
            };
            if h != i32::MAX && is != Ok(no) {
                if (0..32).contains(&h) {
                    self.clob(j, h as u32);
                }
                let d = if (0..32).contains(&h) { h as u32 } else { Self::A };
                match is {
                    Ok(_) => self.mov(d, s),
                    Err(cc) => {
                        if d == Self::A {
                            if h < 0 {
                                self.mem(false, self.kinds[l], d, Self::SP, !h);
                            } else {
                                self.mov(d, h as u32);
                            }
                        }
                        self.pick(d, s, cc ^ no as u32);
                    }
                }
                if d == Self::A {
                    if h < 0 {
                        self.mem(true, self.kinds[l], d, Self::SP, !h);
                    } else {
                        self.mov(h as u32, d);
                    }
                }
            }
            j += 1;
        }
        j
    }
    /// `BRT` or `BRF` on an `ISVAR`.
    pub fn branch_variant(&mut self, g: &G, b: &Ir, c: Inst, ins: Inst) {
        let t = ins.op == op::BRT;
        match self.on_variant(g, b, c) {
            Ok(x) => {
                if x == t {
                    self.jump(b, ins.b);
                }
            }
            Err(cc) => self.jump_if(b, ins.b, cc ^ !t as u32),
        }
    }
    #[inline(never)]
    fn variant_op(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let t = res(g, b.ltres, ins.ty);
        match ins.op {
            op::ISVAR => {
                let c = self.on_variant(g, b, ins);
                let d = self.dst(b, i);
                match c {
                    Ok(x) => self.movi(d, x as i64),
                    Err(cc) => self.set_if(d, cc),
                }
                self.fin(b, i, d);
            }
            op::SETVAR => {
                let Some((o, k, v, wide)) = g.says(t, ins.b) else {
                    return self.drop1(b, ins.a);
                };
                let (n, off) = self.base(b, ins.a, Self::B);
                let at = off + ins.x as i32 + o as i32;
                // As a `STORE` of this: which of the two it is may depend on what impls there are.
                if self.modes && self.fits(k, v) {
                    self.store_i(k, v, n, None, at);
                } else {
                    self.movi(Self::A, v);
                    self.mem(true, k, Self::A, n, at);
                }
                if let Some(v) = wide {
                    self.movi(Self::A, v);
                    self.mem(true, 11, Self::A, n, off + ins.x as i32 + o as i32 + 8);
                }
            }
            _ => {
                if g.no_enum(t) {
                    self.drop1(b, ins.a);
                    let d = self.dst(b, i);
                    self.movi(d, 0);
                    return self.fin(b, i, d);
                }
                let e = g.enc(t);
                if e.one != NONE {
                    self.drop1(b, ins.a);
                    let d = self.dst(b, i);
                    self.movi(d, g.disc((g.adt(t).unwrap().variants + e.one) as usize));
                    return self.fin(b, i, d);
                }
                let (n, off) = self.base(b, ins.a, Self::A);
                self.tag(e.kind, Self::A, n, off + e.off as i32);
                if e.big == NONE {
                    if e.kind & 4 != 0 && e.kind & 3 < 3 {
                        self.sext(Self::A);
                    }
                } else {
                    // Of an enum around a niche, the discriminants are the numbers.
                    let c = self.among(e.kind, Self::A, e.start, e.n);
                    let no = self.skip_if(c ^ 1);
                    if e.n == 1 {
                        self.movi(Self::A, e.from as i64);
                    } else {
                        self.addi(Self::A, Self::A, e.from as i64);
                    }
                    let end = self.skip_always();
                    let n = self.code.n as u32;
                    self.patch(no, n);
                    self.movi(Self::A, e.big as i64);
                    let n = self.code.n as u32;
                    self.patch(end, n);
                }
                let d = self.dst(b, i);
                self.mov(d, Self::A);
                self.fin(b, i, d);
            }
        }
    }
    pub fn at(&mut self, at: (Option<i32>, i32), r: u32) -> u32 {
        match at.0 {
            None => Self::SP,
            Some(s) => {
                self.mem(false, KPTR, r, Self::SP, s);
                r
            }
        }
    }
}
#[inline]
pub fn cross(b: &Ir, i: usize) -> usize {
    let h = b.insts[i].x & HINT;
    if h != HINT {
        h as usize
    } else {
        b.bigcross.iter().find(|c| c.0 == i as u32).unwrap().1 as usize
    }
}
