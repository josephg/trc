//! Code generation for register machines: one forward pass over the IR that selects, allocates and encodes at once.
//!
//! Locals get a register for their whole life (linear scan over ranges gathered while the IR was
//! built) or live in the frame. Temporaries live in scratch registers and never cross a label or a
//! call: the builder already turned those that would into locals. So register state at every label
//! is empty and there is nothing to merge.
//!  This file walks the IR and places values; `Emit` is what a machine adds to it: its registers and how each step is
//! encoded.
use crate::memory::Stretch;
use crate::{glob::*, ir::*, lines::Lines, link::Batch, nudge::*, places::*, unwind::*, util::VArr};

mod calls;
mod code;
mod drops;
mod due;
mod emit;
mod glue;
mod homes;
mod operands;
mod variants;
mod walk;

pub use code::Code;
pub use emit::Emit;
pub use homes::{Lives, LivesBits};

/// `Gen::absorb` but for the frames.
pub fn absorb(
    code: &mut Code,
    relocs: &mut crate::plain::Written<Reloc>,
    sites: &mut Sites,
    (c, r, s): (&Code, &[Reloc], &Sites),
) -> [u32; 4] {
    code.n = code.n.next_multiple_of(16);
    let at = code.n as u32;
    if code.n + c.n >= code.bytes() {
        fail(0, "program too large");
    }
    code.extend(c.part(0, c.n));
    let l = [at, relocs.len() as u32, 0, sites.count()];
    relocs.to_mut().extend(r.iter().map(|r| Reloc { at: r.at + at, ..*r }));
    sites.absorb(s, at);
    l
}
/// Places in a frame are numbers with a sign, in the instructions and in `Cg::home`. This one is still below what they
/// can say, with room for what is added to it. A fn that needs more never gets behind its beginning: its program would
/// have to find so much stack, and wrong places would be worse.
pub const LARGEST_FRAME: u32 = i32::MAX as u32 - (1 << 20) & !15;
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
    fn relocs(&self) -> &[Reloc];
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
    /// What comes is a fn of a crate with these optimisations, or `None`, one with those of the program.
    fn for_level(&mut self, _: Option<crate::opt::Opt>) {}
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
    ) -> Stretch;
}
#[derive(Clone, Copy)]
pub struct Reloc {
    pub at: u32,
    /// See `RelocTarget`.
    pub target: u32,
}
crate::plain! {
    Reloc { at target }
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
pub const RADDR: u32 = 3 << 30;

/// Among the relocations of a routine: the signature of an indirect call on wasm. There is no form for it in the table,
/// and no need: only `rt_flush` and `rt_report` have one, and on wasm the library says what a panic says.
pub const INDIRECT: u32 = NONE - 1;
/// Appends the code of routine `n`; its signature.
pub fn append(g: &G, n: u32, code: &mut Code, relocs: &mut Vec<Reloc>, depth: u32) -> u64 {
    let (b, sig, rel) = crate::routines::CODE[g.target.arch as usize][n as usize];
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
    code.extend(b);
    sig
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
    pub relocs: crate::plain::Written<Reloc>,

    /// The last call with `SIMDC` that left a vector in the first register: which, the end of its code, and where it
    /// wrote it.
    pub vlast: (usize, usize, Ref),
    /// x86-64: see `only_signs`.
    pub signs: Option<Signs>,
    /// x86-64: here AVX is certain and may be in use, so 16 bytes are done in its form too, see `x64::vexed`. Only
    /// while the code of an instruction is made.
    pub vex: bool,
    pub vecs: crate::vecs::Vecs,
    pub home: Vec<LivesBits>, // per local
    pub kinds: Vec<u8>,
    pub loc: Vec<Loc>,
    pub free: u64,
    pub owner: [u32; 64],
    pub labpos: Vec<u32>,
    pub nudge: Nudge,
    /// The optimisations for the fn that is made, if they are not those of the program.
    pub level: Option<crate::opt::Opt>,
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
    /// Of this fn: see `LARGEST_FRAME`.
    too_large: bool,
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
    any: bool,
    /// See `pre::other`.
    other: crate::pre::Other,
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
            relocs: Default::default(),
            home: vec![],
            kinds: vec![],
            loc: vec![],
            free: 0,
            owner: [0; 64],
            labpos: vec![],
            nudge: Nudge::new(if Self::HAS_ZR { 4 } else { 1 }),
            level: None,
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
            too_large: false,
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
            other: Default::default(),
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
    ) -> Stretch {
        <Self as Emit>::link(g, cgs, batches, fnpos, o, threads)
    }
    fn old(r: &crate::pre::Raw) -> Self {
        let mut x = Self::new(0, 0);
        (x.code, x.relocs, x.sites, x.lines, x.unw) =
            (Code::old(r.code), crate::pre::list(r.relocs).into(), Sites::lent(r), Lines::lent(r), Unw::lent(r));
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
    fn relocs(&self) -> &[Reloc] {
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
        let mut l = absorb(&mut self.code, &mut self.relocs, &mut self.sites, (&o.code, &o.relocs, &o.sites));
        l[2] = self.unw.frs.len() as u32;
        self.unw.absorb(o.unw, l[0]);
        self.lines.absorb(&o.lines, l[0]);
        l
    }
    fn stats(&self) -> &Stats {
        &self.stats
    }
    fn for_any(&mut self, any: bool) {
        self.any = any;
    }
    fn depth(&mut self, d: u32) {
        self.depth = d;
        // Then a fn may mean another instance: see `pre::LAX`.
        let other = crate::pre::other();
        if other != self.other {
            self.other = other;
            self.icache.fill((FCLONE.into(), 0, CodeRef::NONE));
        }
    }
    fn for_level(&mut self, level: Option<crate::opt::Opt>) {
        self.level = level;
    }
    fn func(&mut self, g: &G, b: &Ir, is_main: bool) -> (u32, u32) {
        crate::verify::given(g, b);
        let (n0, r0) = (self.code.n, self.relocs.len());
        if n0 + b.insts.len() * 96 + 16384 >= self.code.bytes() {
            fail(0, "program too large");
        }
        if b.lib & crate::pre::NAKED != 0 {
            self.start = n0 as u32;
            for i in b.insts {
                if matches!(i.op(), op::CALL | op::CALLG) && b.extra[i.b as usize] & SIMDC != 0 {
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
            self.code.take_back(n0);
            self.relocs.to_mut().truncate(r0);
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
        self.make_glue(g, t)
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
        append(g, n, &mut self.code, self.relocs.to_mut(), self.depth);
    }
    fn moved(&mut self, g: &G, t: Ty) {
        self.make_moved(g, t)
    }
    /// The code of `clone` for a type that does not define it itself: the bits, then what the fields do.
    fn clone_glue(&mut self, g: &G, t: Ty) {
        self.make_clone_glue(g, t)
    }
}
impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// The optimisations for what is made now.
    pub fn opt(&self, g: &G) -> crate::opt::Opt {
        self.level.unwrap_or(g.opt)
    }
    // ---- operand access
}
#[inline]
pub fn cross(b: &Ir, i: usize) -> usize {
    let l = b.insts[i].crossing_local(i, b.bigcross);
    l.expect("a value that lives in a local") as usize
}
