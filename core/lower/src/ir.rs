//! What the lowerer writes: the instructions of the crate `derust-ir`, and the lists that go with them. What each word
//! means is said there.

pub use derust_ir::{
    goes, left, op, parts_left, pn, At, Goes, Inst, Lab, Local, LoopRange, Mode, Node, Note, Op, Path, Starts, Trap, DFLAG, GENF,
    GRET, MEM, NAMED, N_FROM, N_REST, N_TO, OWNED, PM_HI, PM_LO, PM_PTR, REST, ST_DEAD, ST_LIVE, TO_THE_END,
};
pub use derust_traits::erased::Ty;

pub const NONE: u32 = u32::MAX;
/// In the first word of a call: the callee is a C fn.
pub const FOREIGN: u32 = derust_ir::CCALL;
/// `Inst::a` of an `FNADDR`: not the address of a fn, but of the table that the first type of `b`, a tuple, has for the
/// second.
pub const TABLE: u32 = 1;

/// Is the `ty` of what this pass writes the type of its value? Calls that the instance decides about and late
/// constants are kept as integers.
pub fn gives_its_type(op: Op) -> bool {
    op as u8 <= Op::WSUB as u8 || matches!(op, Op::NEG | Op::NOT | Op::CAST | Op::LOAD | Op::CALL)
}

/// What an instruction reads: the result of an earlier one, a local, a number, an address.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ref(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Result,
    Local,
    /// A number of 29 bits, with its sign.
    Small,
    /// One of `Body::bigs`.
    Big,
    /// The address of a local in memory.
    Address,
    Object,
}

impl Ref {
    pub const NONE: Ref = Ref(u32::MAX);
    const fn new(kind: Kind, n: u32) -> Ref {
        Ref((kind as u32) << 29 | n)
    }
    pub fn result(inst: u32) -> Ref {
        Ref::new(Kind::Result, inst)
    }
    pub fn local(n: u32) -> Ref {
        Ref::new(Kind::Local, n)
    }
    pub fn address(local: u32) -> Ref {
        Ref::new(Kind::Address, local)
    }
    pub fn object(n: u32) -> Ref {
        Ref::new(Kind::Object, n)
    }
    pub fn big(n: u32) -> Ref {
        Ref::new(Kind::Big, n)
    }
    pub fn small(n: i64) -> Option<Ref> {
        (-(1 << 28)..1 << 28)
            .contains(&n)
            .then(|| Ref::new(Kind::Small, n as u32 & 0x1fff_ffff))
    }
    #[inline]
    pub fn kind(self) -> Kind {
        match self.0 >> 29 {
            0 => Kind::Result,
            1 => Kind::Local,
            2 => Kind::Small,
            3 => Kind::Big,
            4 => Kind::Address,
            _ => Kind::Object,
        }
    }
    #[inline]
    pub fn n(self) -> u32 {
        self.0 & 0x1fff_ffff
    }
}

/// The instructions of a fn or closure, and what goes with them.
pub struct Body {
    pub insts: Vec<Inst>,
    pub extra: Vec<u32>,
    pub locals: Vec<Local>,
    /// How many jumps lead to each label. The first is none.
    pub labels: Vec<Lab>,
    /// The first is none.
    pub loops: Vec<LoopRange>,
    pub bigs: Vec<i64>,
    pub params: Vec<u32>,
    /// Values in locals whose number has no room in the instruction.
    pub far: Vec<(u32, u32)>,
    /// Generic callees: which, and their arguments in `gargs`.
    pub gcalls: Vec<(u32, u32, u32)>,
    pub gargs: Vec<Ty>,
    pub told: Vec<At>,
    /// From which instruction on the code comes from which token, if `Wanted::notes_lines`.
    pub lines: Vec<(u32, u32)>,
    pub due: Vec<(u32, u32)>,
    pub nodes: Vec<Node>,
    pub paths: Vec<Path>,
    /// The local that says where the result goes, or `Ref::NONE`.
    pub result_at: Option<Ref>,
    pub ret: Ty,
    pub calls: u32,
    pub drops: u32,
    pub most_args: u32,
    /// Locals do not stand in the order in which they begin.
    pub unsorted: bool,
}
impl Default for Body {
    fn default() -> Self {
        Body {
            insts: Vec::new(),
            extra: Vec::new(),
            locals: Vec::new(),
            labels: Vec::new(),
            loops: Vec::new(),
            bigs: Vec::new(),
            params: Vec::new(),
            far: Vec::new(),
            gcalls: Vec::new(),
            gargs: Vec::new(),
            told: Vec::new(),
            lines: Vec::new(),
            due: Vec::new(),
            nodes: Vec::new(),
            paths: Vec::new(),
            result_at: None,
            ret: Ty::NONE,
            calls: 0,
            drops: 0,
            most_args: 0,
            unsorted: false,
        }
    }
}
impl Body {
    #[inline]
    pub fn inst(&self, n: u32) -> Inst {
        self.insts[n as usize]
    }
    #[inline]
    pub fn change<X>(&mut self, n: u32, change: impl FnOnce(&mut Inst) -> X) -> X {
        change(&mut self.insts[n as usize])
    }
    #[inline]
    pub fn change_local<X>(&mut self, n: u32, change: impl FnOnce(&mut Local) -> X) -> X {
        change(&mut self.locals[n as usize])
    }
    /// As new, but the lists keep their memory.
    pub(crate) fn clear(&mut self) {
        let Body {
            insts,
            extra,
            locals,
            labels,
            loops,
            bigs,
            params,
            far,
            gcalls,
            gargs,
            told,
            lines,
            due,
            nodes,
            paths,
            result_at,
            ret,
            calls,
            drops,
            most_args,
            unsorted,
        } = self;
        insts.clear();
        extra.clear();
        locals.clear();
        labels.clear();
        loops.clear();
        bigs.clear();
        params.clear();
        far.clear();
        gcalls.clear();
        gargs.clear();
        told.clear();
        lines.clear();
        due.clear();
        nodes.clear();
        paths.clear();
        (*result_at, *ret, *calls, *drops, *most_args, *unsorted) = (None, Ty::NONE, 0, 0, 0, false);
        labels.push(Lab { refs: 0, alias: 0 });
        loops.push(LoopRange { start: 0, end: 0, calls: 0 });
    }
}
