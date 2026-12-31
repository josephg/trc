//! `Fx`, the writer of instructions: it has a body of a fn or constant read by `core/body`, lets `core/lower` write it,
//! and gives the closures and constants in it their rows. lowering.rs leads through that, settled.rs answers what the
//! writer asks of types.
use crate::verify::Step;
use crate::{glob::*, ir::*, lex::*, mac::*, places::pn};
#[path = "asmx.rs"]
mod asmx;
pub use asmx::Entries;
#[path = "body.rs"]
mod body;
#[path = "branch.rs"]
mod branch;
#[path = "call.rs"]
mod call;
#[path = "emit.rs"]
mod emit;
#[path = "lowering.rs"]
pub mod lowering;
#[path = "reading.rs"]
mod reading;
pub use reading::BodyForm;
#[path = "alike.rs"]
pub mod alike;
#[path = "arguments.rs"]
pub mod arguments;
#[path = "clo.rs"]
mod clo;
#[path = "fmtc.rs"]
pub mod fmtc;
#[path = "methods.rs"]
mod methods;
#[path = "names.rs"]
mod names;
#[path = "object.rs"]
pub mod object;
#[path = "operands.rs"]
pub mod operands;
#[path = "paths.rs"]
mod paths;
#[path = "question_mark.rs"]
pub mod question_mark;
#[path = "say.rs"]
pub mod say;
#[path = "settled.rs"]
mod settled;
#[path = "sizes.rs"]
pub mod sizes;
#[path = "soft.rs"]
pub mod soft;
#[path = "wide.rs"]
pub mod wide;
use wide::is_wide;
#[path = "advice.rs"]
pub mod advice;
#[path = "cgen.rs"]
mod cgen;
#[path = "cond.rs"]
pub mod cond;
#[path = "denied.rs"]
pub mod denied;
#[path = "gat.rs"]
pub mod gat;
#[path = "iconst.rs"]
mod iconst;
#[path = "intrin.rs"]
pub mod intrin;
#[path = "lifetimes.rs"]
pub mod lifetimes;
#[path = "opaque.rs"]
pub mod opaque;
#[path = "lifecounts.rs"]
mod lifecounts;
#[path = "ubchk.rs"]
mod ubchk;
#[path = "unlike.rs"]
mod unlike;

#[derive(Clone, Copy, PartialEq)]
enum Cls {
    Unit,
    Scalar,
    Fat,
    Agg,
}
pub struct Fx<'g> {
    pub g: &'g G,
    /// For what is read elsewhere: see `Fx::read`.
    pub readers: Vec<Box<Fx<'g>>>,
    /// The new way of a body, once one has been read so.
    pub core: Option<Box<lowering::Core<'g>>>,
    /// Expander of macros, and the symbols of variables bound by the body of one: (name, context) -> index in `scope`.
    pub x: Box<X<'g>>,
    pub room: Room,
}
/// All of an `Fx` that borrows nothing: a thread keeps it from one crate to the next.
pub struct Room {
    /// `G::nsym` when this was made: it knows no names of later ones.
    names: usize,
    /// Where in the text it is: behind what was read last.
    pub p: u32,
    pub module: ModId,
    pub self_ty: Ty,
    /// The instructions that are being written.
    pub b: Body,
    ret: Ty,
    /// The fn that is read; none for a constant.
    pub cur: Option<FnId>,
    /// The fn has items within its body.
    pub inner: bool,
    /// It has parameters.
    gener: bool,
    inbody: bool,
    /// A constant is read, or a fn that has to be `const`.
    pub cmode: bool,
    pub kctx: bool,
    /// Bodies are read to find what is wrong in them, and nobody wants their instructions: those of a library, which has
    /// none in its file. What derust can't write yet is then told to who uses such a fn.
    pub checks_alone: bool,
    /// Nothing that follows is ever reached.
    dead: bool,
    /// The parameters in scope: name, what stands for it, and of a constant its type, else `cgen::NO_CONST`.
    pub psc: Vec<(u32, Ty, Ty)>,
    /// The parameters of the body that is written, as the reader numbers them, and its bounds.
    scope: Option<(Box<[derust_traits::items::ParamKind]>, derust_traits::ids::EnvId)>,
    /// The bounds in scope of a constant.
    pub env: Vec<Bound>,
    /// The trait that it is in, or that its impl is of with these arguments.
    trown: Option<TraitId>,
    pub own: Option<TraitId>,
    pub owna: Ty,
    /// The arguments that the body is written for, see `BodyForm`.
    made_for: Option<Ty>,
    thunk: bool,
    cread: bool,
    /// Its closures and unnamed constants, which get their rows and values when it ends; and bodies to be used again.
    pub pclos: Vec<clo::PClo>,
    iconsts: Vec<iconst::IConst>,
    pool: Vec<Body>,
    /// What its opaque types are.
    hidt: Vec<(ATyId, Ty)>,
    /// It names opaque types.
    pub opqs: bool,
    /// Of a constant: what is in its value, and whether it lends something that can be changed.
    pub has: Holds,
    pub cmut: bool,
    /// Whether this body has to care for what is to be dropped, and for what is dropped in a panic.
    bdr: bool,
    unw: bool,
    /// Checks of raw pointers; and those of the crate `theirs.0`: for overflow, for undefined behaviour.
    ub: bool,
    theirs: (Option<ModId>, bool, bool),
    /// Which of two ways is written, see `leaves_overflow_open`.
    one_way: Option<wide::Checks>,
    /// The body is read again because of an error in it, see recover.rs.
    pub telling: bool,
    pub lnt: Option<Box<crate::lint::Facts>>,
}
pub fn prec(t: u32) -> u8 {
    PREC[t as usize]
}
const PREC: [u8; 64] = {
    let mut p = [0u8; 64];
    p[k::STAR as usize] = 9;
    p[k::SLASH as usize] = 9;
    p[k::PCT as usize] = 9;
    p[k::PLUS as usize] = 8;
    p[k::MINUS as usize] = 8;
    p[k::SHL as usize] = 7;
    p[k::SHR as usize] = 7;
    p[k::AND as usize] = 6;
    p[k::XOR as usize] = 5;
    p[k::OR as usize] = 4;
    let mut i = k::EQEQ;
    while i <= k::GE {
        p[i as usize] = 3;
        i += 1;
    }
    p[k::ANDAND as usize] = 2;
    p[k::OROR as usize] = 1;
    p
};

/// Runs `f` with an `Fx` that this thread keeps for such questions, see keeps.rs. Those that read bodies (`body`) are
/// kept apart. After an error it is not used again.
pub fn with_kept<'g, R>(g: &'g G, body: bool, f: impl FnOnce(&mut Fx<'g>) -> R) -> R {
    use crate::keeps::{put, take, For};
    let what = if body { For::Bodies } else { For::Questions };
    let mut fx = take(what, g);
    if g.body_order == crate::bodies::Order::Alone {
        fx.anew();
    }
    let r = f(&mut fx);
    put(what, fx);
    r
}
/// How many there were: `SUBT=1` shows it, for tests/threads.py.
pub static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
impl std::ops::Deref for Fx<'_> {
    type Target = Room;
    #[inline(always)]
    fn deref(&self) -> &Room {
        &self.room
    }
}
impl std::ops::DerefMut for Fx<'_> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Room {
        &mut self.room
    }
}
impl<'g> Fx<'g> {
    /// Have no names come since it was made, with an edit?
    pub fn has_all_names(&self) -> bool {
        self.g.win.no == 0 || self.names == self.g.nsym.peek()
    }
    pub fn new(g: &'g G) -> Self {
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Fx {
            g,
            readers: vec![],
            core: None,
            x: Box::new(X::of_evaluator(g)),
            room: Room {
                names: g.nsym.peek(),
                p: 0,
                module: ModId::TOP,
                self_ty: Ty::NONE,
                b: Body::default(),
                ret: t::UNIT,
                cur: None,
                inner: false,
                gener: false,
                inbody: false,
                cmode: false,
                checks_alone: false,
                kctx: false,
                dead: false,
                psc: vec![],
                scope: None,
                env: vec![],
                trown: None,
                own: None,
                owna: t::UNIT,
                made_for: None,
                thunk: false,
                cread: false,
                pclos: vec![],
                iconsts: vec![],
                pool: vec![],
                hidt: vec![],
                opqs: false,
                has: Holds::NOTHING,
                cmut: false,
                bdr: false,
                unw: false,
                ub: false,
                theirs: (None, false, false),
                one_way: None,
                telling: false,
                lnt: None,
            },
        }
    }
    /// Before the next body. Why it is read, `made_for` and the like, was said before.
    pub fn reset(&mut self) {
        let g = self.g;
        self.x.reset();
        let room = &mut self.room;
        room.b.clear();
        (room.p, room.cur, room.ub) = (0, None, g.ub);
        (room.inner, room.gener, room.inbody, room.cmode, room.kctx, room.dead) =
            (false, false, false, false, false, false);
        (room.trown, room.own, room.owna) = (None, None, t::UNIT);
        room.psc.clear();
        room.scope = None;
        room.env.clear();
        room.pclos.clear();
        room.iconsts.clear();
        room.hidt.clear();
        (room.opqs, room.cmut, room.has) = (false, false, Holds::NOTHING);
        room.bdr = g.mayd.peek();
        room.unw = room.bdr && g.unwinds;
    }
    /// This body may have values that need drop, though others of this crate have none, see `G::mayd`.
    pub fn drops_on(&mut self) {
        if !self.bdr {
            (self.bdr, self.unw) = (true, self.g.unwinds);
        }
    }

    #[inline]
    fn t(&self) -> u32 {
        self.g.tok(self.p)
    }
    #[cold]
    fn err(&self, m: impl Into<String>) -> ! {
        let m = m.into();
        fail(self.p, m)
    }
    /// The body is written: its closures and constants get their rows.
    pub fn finish(&mut self) {
        self.b.ltres.clear();
        if !self.pclos.is_empty() {
            self.finish_closures();
        }
        if !self.iconsts.is_empty() {
            self.finish_consts();
        }
        self.b.late = self.opqs;
        if !self.b.arrs.is_empty() {
            crate::arrays::arrays(self.g, &mut self.b);
        }
        self.verify(Step::Finished);
    }
}
/// Does the definition of type `a` say `?Sized` of its parameter `i`?
#[cold]
pub fn relaxed(g: &G, a: AdtId, i: u32) -> bool {
    let x = &g.adts[a];
    // The lists that this looks at have no lifetimes.
    i.checked_sub(g.adt_lifes(a)).is_some_and(|i| x.gt & !GC != 0 && relaxed_in(g, x.gt, x.wh, i))
}
/// The last word of the path behind the `?` at `q`.
fn unasked(g: &G, q: u32) -> u32 {
    let mut q = q + 1 + (g.tok(q + 1) == k::PATH) as u32;
    while g.tok(q + 1) == k::PATH {
        q += 2;
    }
    q
}
/// The same for parameter `i` of the list at `gt` with the `where` at `wh`, or 0.
#[cold]
pub fn relaxed_in(g: &G, gt: u32, wh: u32, i: u32) -> bool {
    let mut l = vec![];
    let (_, end) = g.generics(gt, |n, _| l.push(n));
    let n = l[i as usize];
    let gt = gt & !GC;
    [(gt + 1, end), (wh, u32::MAX)].into_iter().any(|(mut q, end)| {
        let mut on = false;
        while q != 0 && q < end {
            let t = g.tok(q);
            match t.kind() {
                k::LC if q < wh || wh == 0 => q += t.payload(),
                k::LC | k::SEMI | k::EOF => break,
                k::IDENT if g.tok(q + 1) == k::COLON => on = t.payload() == n,
                k::LT | k::SHL if q > gt + 1 => {
                    q = g.skip_angles(q);
                    continue;
                }
                k::LP | k::LB => q += t.payload(),
                k::ODD | k::IDENT if on && g.relaxing(q) => return true,
                _ => {}
            }
            q += 1;
        }
        false
    })
}
