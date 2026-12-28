//! What the image of the library has beside its tables: the code of its fns without parameters and of all instances
//! that these need, made once, and the objects that go with it. Instances and objects have the same numbers in every
//! program that stands on the image; a program begins behind them. Linking takes what `main` gets to. A program has the
//! same bytes with that code and without (`--no-precompiled`): what the image made has to be found again by whoever
//! would make it here, which is what the table `keys` is for. Design: docs/design/precompiled.md.
use crate::{
    cg::{Reloc, RelocTarget},
    glob::*,
    shared::One,
    util::*,
};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicU32, Ordering::*},
    Mutex,
};

/// Why a program cannot use the code of an instance (`Instance::depth` of those of the image), as far as `Old::mask`
/// has the bit: it could not be made | the program has other checks for overflow, and it has some of its own | it is
/// one of the four fns behind `Global`, and the program has an allocator | any other reason.
pub const FAILED: u32 = 1;
pub const CHECKS: u32 = 2;
pub const GALLOC: u32 = 4;
pub const ALL: u32 = 0x80;
/// More bits there, never in `Old::mask`: without the checks of `ub_checks()`, which it or a generic fn that it calls
/// would have; there is another one with them | that one.
pub const LAX: u32 = 8;
pub const STRICT: u32 = 16;
/// More than any caller takes in, whatever the flags: who meets a call of it need not look. Not of one in a circle, see
/// `Inl::callee1`.
pub const BIG: u32 = 32;
/// A plain fn that calls others and has no `#[inline]`: as in rustc it is not taken in outside of the library.
pub const OWN: u32 = 64;
/// It looks for the names in a backtrace, or prints one: a program without a table of them (`G::symbols`) calls what
/// the key `MUTE` leads to, which does nothing. So all that reads such tables and all that makes names readable stays
/// out of it.
pub const NAMES: u32 = 0x100;
/// Bits of `Body::lib`: made with the optimisations for the library | without checks for overflow | the program's flags
/// decide something | see there | with checks for overflow, also if the program has none.
pub const OPT: u8 = 1;
pub const NOCHK: u8 = 2;
pub const DEPENDS: u8 = 4;
/// It asks `ub_checks()`, in the real library.
pub const ASKS: u8 = 16;
/// The code of a `naked_asm!` and nothing else.
pub const NAKED: u8 = 8;
/// The body of a coroutine: what it drops, and the flags for that, are in its state.
pub const CORO: u8 = 64;
pub const CHECKED: u8 = 32;

/// Kinds of keys. `CODE`: `fn_obj`; `OBJ`, `CLO` and `CON`: the n-th object, closure or constant with parameters that
/// reading a body made.
pub const STR: u32 = 1;
pub const CODE: u32 = 2;
pub const VTABLE: u32 = 3;
pub const PATH: u32 = 4;
pub const REC: u32 = 5;
pub const OBJ: u32 = 6;
pub const CLO: u32 = 7;
pub const CON: u32 = 8;
/// Of an instance with `LAX`, the one with the checks.
pub const TWIN: u32 = 9;
/// Of one with `STRICT`, the one without, if that came later.
pub const PLAIN: u32 = 10;
/// The n-th closure of a fn as its body for arguments without a size has it, see `G::wclos`.
pub const WCLO: u32 = 11;
/// Of an instance with `NAMES`, what does nothing.
pub const MUTE: u32 = 12;
type Key = [u32; 4];
#[derive(Clone, Copy)]
#[repr(C)]
struct Head {
    align: u32,
    flags: u32,
    own: u32,
    // or `CodeRef::NONE`
    code: CodeRef,
    bytes: (u32, u32),
    relocs: (u32, u32),
    unset: (u32, u32),
}
crate::plain! {
    Head { align flags own code bytes relocs unset }
}

/// What one image has. `from`: its first object, fn, closure and const.
pub struct Part {
    from: [u32; 4],
    heads: &'static [Head],
    bytes: &'static [u8],
    relocs: &'static [(u32, u32, u32)],
    unset: &'static [(u32, u32)],
    /// IR: of each generic fn, closure and const with parameters (`FNIR` ..) its place in `ir`, or 0.
    irs: [&'static [u32]; 4],
    ir: &'static [u64],
    /// Line and column of each token that these name for a panic, in order: finding them takes longer than compiling
    /// most fns.
    spots: &'static [(u32, u32, u32)],
    /// See `Gen::old`.
    pub raw: Raw,
}
impl Part {
    fn end(&self) -> [u32; 4] {
        std::array::from_fn(|i| {
            self.from[i]
                + if i == 0 {
                    self.heads.len()
                } else {
                    self.irs[i - 1].len()
                } as u32
        })
    }
}
impl Old {
    /// How many fns the images have.
    pub fn fns(&self) -> FnId {
        self.parts.last().map_or(FnId::at(0), |p| FnId::at(p.end()[1]))
    }
}
#[derive(Default)]
pub struct Old {
    pub mask: AtomicU32,
    /// The crates, by their roots, whose checks are not those of the program, and what differs: none in nearly all
    /// programs.
    pub odd: Vec<(ModId, Other)>,
    /// With such crates, of an instance the one for their code: from the first to the second, and what the second ones
    /// are for.
    second: One<Mutex<(HashMap<(u32, Other), u32>, HashMap<u32, Other>)>>,
    /// Of all of them.
    keys: &'static [[u32; 5]],
    /// The images with code, from the lowest on: core, and of the real library alloc and std.
    pub parts: Vec<Part>,
    /// The symbols of the image with the code.
    pub nsym: u32,
    /// See `G::declared`, and what of `G::exports` these declarations name; what is found of both for an image being
    /// made.
    pub decls: Vec<(u32, u32)>,
    pub named: Vec<(LinkedBits, u32)>,
    pub found: Mutex<[Vec<(u32, u32)>; 2]>,
    /// Of the real std, in order: a name that leads to what needs drop, and one of a module that has it.
    pub leads: Vec<(u32, u32)>,
    /// The modules up to here are library: those of the images with code and of what is below them. All of them while
    /// an image is made.
    pub modules: ModId,
    packed: Mutex<([Vec<u32>; 4], Vec<u64>, Vec<(u32, u32, u32)>)>,
    /// The instances that this program had to make in place of some of the image, and the way back.
    again: One<Mutex<(HashMap<u32, u32>, HashMap<u32, u32>)>>,
    some: One<std::sync::atomic::AtomicBool>,
    /// Is this image being made? What gets a key, and flags of instances.
    pub making: bool,
    pub new: Option<Raw>,
    made: Mutex<HashMap<Key, u32>>,
    notes: Mutex<Vec<(u32, u32)>>,
    /// The instances with the checks are being made.

    /// Which of two is made: 0: there are no second ones yet, 1: those with the checks, 2: those without.
    phase: std::sync::atomic::AtomicU32,
}
/// What a code generator had made. `sigs`, `isigs`: for wasm; `unw`: the lists of `Unw`.
#[derive(Clone, Copy)]
pub struct Raw {
    pub code: &'static [u8],
    pub relocs: &'static [u8],
    pub parts: &'static [u8],
    pub rec: &'static [u8],
    pub files: &'static [u32],
    pub sigs: &'static [u8],
    pub isigs: &'static [u8],
    pub unw: [&'static [u8]; 3],
    /// `Ir::lines` and `Ir::into` of the bodies, `lines::Ready`, the fns that `Known` looks at, and `G::bodies`.
    pub lines: [&'static [u8]; 4],
}
pub use crate::plain::{bytes, list};
fn hash(k: &Key) -> usize {
    let h = mix((k[0] as u64) << 32 | k[1] as u64, 0x9E37_79B9_7F4A_7C15);
    mix(h ^ ((k[2] as u64) << 32 | k[3] as u64), 0x9E37_79B9_7F4A_7C15) as usize
}

thread_local! {
/// The body of an image that is being read, + 1, or 0, and how many objects, closures and constants it has made. Each
/// by itself: without messages for panics there are fewer objects.
 static READ: std::cell::Cell<(u32, [u32; 3])> = const { std::cell::Cell::new((0, [0; 3])) }; }
/// In which checks code differs from what the program is made with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Other {
    /// Those of `ub_checks()`: it has none because it is the library's own code, or that of a crate without them. In a
    /// program without them: it has them, as that of a crate with them.
    pub ub: bool,
    /// Those for overflow, where the crate that makes the code decides: see `Kept::instance`.
    pub overflow: bool,
}
impl Other {
    const NOTHING: Other = Other { ub: false, overflow: false };
}
thread_local! { static OTHER: std::cell::Cell<Other> = const { std::cell::Cell::new(Other::NOTHING) }; }
/// The same of the code that is being made.
pub fn other() -> Other {
    OTHER.get()
}
/// `Other::ub` of it.
pub fn quiet() -> bool {
    other().ub
}
pub fn loud() {
    OTHER.set(Other::NOTHING);
}
/// Does `f` as if the code that is being made was `now`.
fn as_other<R>(now: Other, f: impl FnOnce() -> R) -> R {
    struct Back(Other);
    impl Drop for Back {
        fn drop(&mut self) {
            OTHER.set(self.0);
        }
    }
    let _back = Back(OTHER.replace(now));
    f()
}
impl Old {
    /// In a project what one program made in place of code of the image is there for all.
    pub fn share(&mut self, o: &Old) {
        (self.second, self.again, self.some) = (o.second, o.again, o.some);
    }
}
impl G {
    /// Does `f` for data, which there is once: what a program makes has the fns with checks, whoever is the first to
    /// need it.
    pub fn for_data<R>(&self, f: impl FnOnce() -> R) -> R {
        if self.old.making || other() == Other::NOTHING {
            return f();
        }
        as_other(Other::NOTHING, f)
    }
    /// The same for a vtable, of which there is another one for code with other checks for overflow.
    pub fn for_vtable<R>(&self, f: impl FnOnce() -> R) -> R {
        if self.old.making || !quiet() {
            return f();
        }
        as_other(Other { ub: false, ..other() }, f)
    }
    /// Has some crate other checks for overflow than the program, or than another one of the project? Then the same
    /// body is used with them and without.
    #[inline]
    pub fn mixes_overflow(&self) -> bool {
        crate::project::mixed_checks() || self.old.odd.iter().any(|(_, other)| other.overflow)
    }
    /// Has the code that is being made checks for overflow, if its body leaves that to who makes the code?
    #[inline]
    pub fn checks_overflow(&self) -> bool {
        self.opt.has(crate::opt::WRAP) == other().overflow
    }
}
pub const FNIR: usize = 0;
pub const CLOIR: usize = 1;
pub const CONSTIR: usize = 2; // of fns, for arguments without a size, see `Fx::wide`

pub const WIDEIR: usize = 3;
const CONST: u32 = 7;
/// While it lives, what is made belongs to a certain body, or to none.
pub struct Reading((u32, [u32; 3]));
impl Drop for Reading {
    fn drop(&mut self) {
        READ.set(self.0);
    }
}
impl Reading {
    /// `kind`: which one of the readings of `f` it is, below 7.
    #[cold]
    pub fn body(f: u32, kind: u32) -> Reading {
        Reading(READ.replace(((kind << 29 | f) + 1, [0; 3])))
    }
    pub fn constant(g: &G, c: ConstId) -> Reading {
        if g.old.making || c < g.base.consts {
            Reading::body(c.bits(), CONST)
        } else {
            Reading::none()
        }
    }
    /// The const that is being read, if it is one.
    pub fn of() -> Option<ConstId> {
        let x = READ.get().0;
        (x != 0 && x - 1 >> 29 == CONST).then(|| ConstId::at((x - 1) & !(CONST << 29)))
    }
    pub fn none() -> Reading {
        Reading(READ.replace((0, [0; 3])))
    }
}
fn next(tag: u32) -> Key {
    let (f, mut l) = READ.get();
    let n = &mut l[(tag - OBJ) as usize];
    *n += 1;
    let k = [tag, f, *n - 1, 0];
    READ.set((f, l));
    k
}
const _: () = assert!(CLO == OBJ + 1 && CON == OBJ + 2);

impl G {
    /// Finds what the image has made.
    pub fn made(&self, k: Key) -> Option<u32> {
        let t = self.old.keys;
        if t.is_empty() {
            return None;
        }
        let mut i = hash(&k);
        loop {
            let e = &t[i & (t.len() - 1)];
            if e[0] == 0 {
                return None;
            }
            if e[..4] == k {
                return Some(e[4]);
            }
            i += 1;
        }
    }
    /// The same for an image being made: a body may be read more than once, for its own code and to be taken in.
    fn made_now(&self, k: Key) -> Option<u32> {
        if self.old.making {
            self.old.made.lock().unwrap().get(&k).copied()
        } else {
            None
        }
    }
    pub fn keys_of(&self, tag: u32) -> impl Iterator<Item = &[u32; 5]> {
        self.old.keys.iter().filter(move |k| k[0] == tag)
    }
    /// Object `i`, of the image or another crate, is `x` in this program. For those who write files.
    pub fn change_object(&self, i: usize, x: Obj) {
        self.changed_objs.insert(i as u32, x);
    }
    /// Object `i`.
    #[inline]
    pub fn ob(&self, i: usize) -> &Obj {
        if let Some(x) = self.changed_objs.get(i as u32) {
            return x;
        }
        self.objs.row(i).get().unwrap_or_else(|| self.old_ob(i))
    }
    #[cold]
    #[inline(never)]
    fn old_ob(&self, i: usize) -> &Obj {
        let (o, h) = self.old_head(i);
        fn part<T: Clone>(l: &[T], x: (u32, u32)) -> Vec<T> {
            l[x.0 as usize..(x.0 + x.1) as usize].to_vec()
        }
        let new = Box::leak(Box::new(Obj {
            bytes: part(o.bytes, h.bytes),
            relocs: part(o.relocs, h.relocs),
            unset: part(o.unset, h.unset),
            align: h.align,
            cst: h.flags & 1 != 0,
            var: h.flags & 2 != 0,
            own: (h.own != NONE).then(|| ConstId::at(h.own)),
            val: h.flags & 4 != 0,
        }));
        self.objs.row(i).get_or_set(new)
    }
    fn old_head(&self, i: usize) -> (&Part, &Head) {
        let p = self.old.parts.iter().rfind(|p| p.from[0] as usize <= i).unwrap();
        (p, &p.heads[i - p.from[0] as usize])
    }
    /// The code that object `o` of the image stands for, or `CodeRef::NONE`.
    pub fn old_code(&self, o: usize) -> CodeRef {
        self.old_head(o).1.code
    }
    /// Gives object `o` this value. Its place is a new one: another thread may be looking at the old.
    pub fn fill_obj(&self, o: u32, x: Obj) {
        self.objs.row(o as usize).set(Box::leak(Box::new(x)));
    }
    /// Object with a key of its own.
    pub fn new_obj(&self, o: Obj) -> u32 {
        self.objs.has_room();
        let _g = self.objlock.lock().unwrap();
        self.objs.push(ToldRef::new(Some(Box::leak(Box::new(o)))))
    }
    pub fn obj(&self, o: Obj) -> u32 {
        if READ.get().0 == 0 {
            self.new_obj(o)
        } else {
            self.read_obj(o)
        }
    }
    #[cold]
    #[inline(never)]
    fn read_obj(&self, o: Obj) -> u32 {
        let k = next(OBJ);
        if let Some(i) = self.made(k).or_else(|| self.made_now(k)) {
            let x = self.ob(i as usize);
            if x.bytes == o.bytes && x.relocs == o.relocs && x.align == o.align {
                return i;
            }
            // The text of a panic, which only says where it was.
            assert!(!self.loud, "a body of the library made another object than before");
        }
        let i = self.new_obj(o);
        if self.old.making {
            self.old.made.lock().unwrap().insert(k, i);
        }
        i
    }
    /// For the image: see `WCLO`.
    pub fn note_wide(&self, f: Option<FnId>, n: u32, c: CloId) {
        if self.old.making {
            self.old.made.lock().unwrap().insert([WCLO, f.unwrap().bits(), n, 0], c.bits());
        }
    }
    pub fn new_clo(&self, c: Clo) -> CloId {
        if READ.get().0 == 0 {
            return self.clos.add(c);
        }
        let k = loop {
            let k = next(CLO);
            let Some(i) = self.made(k).or_else(|| self.made_now(k)).map(CloId::at) else {
                break k;
            };
            // One that is in the message of a panic is not read if there are none.
            if !self.loud && self.clos[i].tok != c.tok {
                continue;
            }
            return i;
        };
        let i = self.clos.add(c);
        if self.old.making {
            self.old.made.lock().unwrap().insert(k, i.bits());
        }
        i
    }
    /// A constant in the body of a fn. The same one again has the same number, so that it has the same instances and
    /// values.
    pub fn new_const(&self, c: Konst) -> ConstId {
        if READ.get().0 == 0 || c.np == 0 {
            return self.consts.add(c);
        }
        let k = next(CON);
        let had = self.made(k).or_else(|| self.made_now(k)).map(ConstId::at);
        // With other options than when the image was made a body may have other constants, or the same ones elsewhere
        // in an expansion: those get rows of their own.
        let same = |x: &Konst| (x.name, x.module, x.tok, x.np) == (c.name, c.module, c.tok, c.np);
        if let Some(i) = had.filter(|i| same(&self.consts[*i])) {
            let x = &self.consts[i];
            // Each of the ways to read a body has numbers of its own, and nobody reads one twice the same way, but
            // where the first time did not end.
            debug_assert!(x.state.get() != ValueIs::Known, "a constant that others may use is written again");
            x.ty.set(c.ty.peek());
            x.val.set(c.val.peek());
            x.obj.set(c.obj.peek());
            x.scalar.set(c.scalar.peek());
            x.holds.set(c.holds.peek());
            x.over.set(c.over.peek());
            x.vis.set(c.vis.peek());
            x.state.set(c.state.peek());
            return i;
        }
        let i = self.consts.add(c);
        if self.old.making {
            self.old.made.lock().unwrap().insert(k, i.bits());
        }
        i
    }
    /// Instance `i` is to be made: is it the library's own code? That calls what is without checks of `ub_checks()`,
    /// and has none.
    pub fn whose(&self, i: u32) {
        if self.old.making {
            return OTHER.set(Other { ub: self.ub && self.old.phase.load(Relaxed) != 1, overflow: false });
        }
        let mut other = if self.old.odd.is_empty() {
            Other::NOTHING
        } else {
            self.other_inst(i)
        };
        if self.ub {
            let o = if self.old.some.load(Acquire) {
                self.old.again.lock().unwrap().1.get(&i).copied().unwrap_or(i)
            } else {
                i
            };
            other.ub |= o < self.base.insts && self.inst(o as usize).depth & STRICT == 0;
        }
        OTHER.set(other);
    }
    /// The fn that instance `f` is of, or that its closure is in.
    fn fn_behind(&self, f: CallableBits) -> Option<&Func> {
        self.fn_of(f.into()).filter(|f| *f >= NBF).map(|f| &self.fns[f])
    }
    /// Is the code of `f` made by the crate that needs it, as that of generic and `#[inline]` fns?
    fn is_for_users(&self, f: CallableBits) -> bool {
        match self.fn_behind(f) {
            Some(x) => x.np != 0 || x.inl & crate::inline::HINT_ != 0,
            None => f < FRT.into(),
        }
    }
    /// How the checks in `f` differ from those of the program, if code of the kind `user` needs it. As in rustc, the
    /// crate that makes the code decides: that of a plain fn is its own, any other is for its user. The checks of
    /// `ub_checks()` are the same but that a generic fn of a crate without them has none in a program with them.
    /// Nothing for plain fns of the library.
    #[cold]
    #[inline(never)]
    pub fn checks_of(&self, f: CallableBits, user: Other) -> Other {
        let for_users = self.is_for_users(f);
        let of_user = |x: bool| for_users && x;
        let Some(x) = self.fn_behind(f) else {
            return Other { ub: false, overflow: of_user(user.overflow) };
        };
        if self.in_lib(x.module) {
            return Other { ub: of_user(user.ub), overflow: of_user(user.overflow) };
        }
        let root = self.crate_of(x.module);
        let own = self.old.odd.iter().find(|x| x.0 == root).map_or(Other::NOTHING, |x| x.1);
        Other {
            ub: own.ub && (self.ub || !for_users),
            overflow: if for_users { user.overflow } else { own.overflow },
        }
    }
    #[cold]
    #[inline(never)]
    fn other_inst(&self, i: u32) -> Other {
        if let Some(other) = self.old.second.lock().unwrap().1.get(&i) {
            return *other;
        }
        self.checks_of(self.inst(i as usize).f, Other::NOTHING)
    }
    /// In place of `i`, the one that such code calls. Of what the image has there are two already, with the checks of
    /// `ub_checks()` and without, if the program has them.
    #[cold]
    #[inline(never)]
    pub fn odd_one(&self, i: u32, depth: u32) -> u32 {
        let x = self.inst(i as usize);
        let mut other = self.checks_of(x.f, other());
        if self.ub && i < self.base.insts && !other.overflow {
            other.ub = false;
        }
        // What it is whoever needs it.
        if other == self.checks_of(x.f, Other::NOTHING) {
            return i;
        }
        // Which of the two `i` is depends on the program, and all programs of a project share the new one.
        let first = self.peek(x.f, x.args).unwrap_or(i);
        let mut l = self.old.second.lock().unwrap();
        if let Some(j) = l.0.get(&(first, other)) {
            return *j;
        }
        // Another worker that takes it at once waits for the lock in `whose`.
        let j = self.push_inst(x.f, x.args, depth);
        l.0.insert((first, other), j);
        l.1.insert(j, other);
        j
    }
    /// If there are two of `i`, the one for the code that is being made.
    #[cold]
    #[inline(never)]
    pub fn twin(&self, i: u32) -> u32 {
        let k = [if quiet() || !self.ub { PLAIN } else { TWIN }, i, 0, 0];
        self.made(k).or_else(|| self.made_now(k)).unwrap_or(i)
    }
    /// Is the library in the image the real one, whose bodies ask? Then one that is read again must ask as well.
    pub fn asking(&self) -> bool {
        self.made([TWIN, u32::MAX, 0, 0]).is_some()
    }
    /// Are there second ones among those that are being made?
    #[inline]
    pub fn twins(&self) -> bool {
        self.old.making && self.old.phase.load(Relaxed) != 0
    }
    /// The instances from `from` on that have to be there twice, and the second ones, still without code. Those that
    /// are generic or `#[inline]` and ask `ub_checks()` or call one that does: rustc makes these in the crate that
    /// calls them. `asks`: which of those before do; `have`: these have a second one.
    fn doubles(&self, from: usize, have: std::ops::Range<usize>, asks: &mut Vec<bool>, relocs: &[Reloc]) {
        let n = self.insts.len();
        let on = |i: usize| {
            let x = self.inst(i);
            x.f >= NBF.into()
                && if x.f.is_closure() {
                    x.args != t::UNIT && !self.tuple_of(x.args).is_empty()
                } else {
                    let f = &self.fns[x.f.expect_fn()];
                    f.np != 0 || f.inl & crate::inline::HINT_ != 0
                }
        };
        asks.resize(n, false);
        let mut todo = vec![];
        for (i, f) in self.old.notes.lock().unwrap().iter() {
            if f & LAX != 0
                && *i as usize >= from
                && on(*i as usize)
                && !std::mem::replace(&mut asks[*i as usize], true)
            {
                todo.push(*i);
            }
        }
        let mut by: HashMap<u32, Vec<u32>> = HashMap::new();
        for i in from..n {
            if on(i) {
                let b = &self.pbatch[i];
                for r in &relocs[b.first_reloc as usize..b.end_reloc as usize] {
                    if let RelocTarget::Code(code) = r.refers_to() {
                        let Some(t) = code.as_instance() else { continue };
                        if (t as usize) < from {
                            if asks[t as usize] && !std::mem::replace(&mut asks[i], true) {
                                todo.push(i as u32);
                            }
                        } else {
                            by.entry(t).or_default().push(i as u32);
                        }
                    }
                }
            }
        }
        while let Some(i) = todo.pop() {
            for &c in by.get(&i).map_or(&[][..], |v| v) {
                if !std::mem::replace(&mut asks[c as usize], true) {
                    todo.push(c);
                }
            }
        }
        for i in from..n {
            if asks[i] && !have.contains(&i) && !self.pbatch[i].has_failed() {
                self.other_of(i, TWIN);
            }
        }
    }
    fn other_of(&self, i: usize, k: u32) {
        let x = self.inst(i);
        let j = self.push_inst(x.f, x.args, 0);
        self.old.made.lock().unwrap().insert([k, i as u32, 0, 0], j);
    }
    /// Can the program not use the code of instance `i` of the image?
    #[inline]
    pub fn unfit(&self, i: u32) -> bool {
        self.inst(i as usize).depth & self.old.mask.load(Relaxed) != 0
    }
    /// In place of instance `i` of the image, whose code cannot be used: one that is compiled here.
    #[cold]
    #[inline(never)]
    pub fn again(&self, i: u32, depth: u32) -> u32 {
        if let Some(j) = self.again_of(i) {
            return if j < self.base.insts && self.unfit(j) {
                self.again(j, depth)
            } else {
                j
            };
        }
        let x = self.inst(i as usize);
        // What alloc declares stays itself, but may have another body now.
        let mut l = self.old.again.lock().unwrap();
        if let Some(j) = l.0.get(&i) {
            return *j;
        }
        // Another worker may take the new one at once and ask whose it is: then it has to wait for the lock.
        self.old.some.store(true, Release);
        let j = self.push_inst(x.f, x.args, depth);
        l.0.insert(i, j);
        l.1.insert(j, i);
        j
    }
    pub fn again_of(&self, i: u32) -> Option<u32> {
        if !self.symbols && self.inst(i as usize).depth & NAMES != 0 {
            return self.made([MUTE, i, 0, 0]);
        }
        if !self.old.some.load(Acquire) {
            return None;
        }
        self.old.again.lock().unwrap().0.get(&i).copied()
    }
    /// Is instance `i` one of the library, whose code is in the image or could be? What stands for its allocator is of
    /// the program.
    #[inline]
    pub fn of_image(&self, i: u32) -> bool {
        self.libopt
            && (self.old.making
                || self.old.some.load(Acquire)
                    && self
                        .old
                        .again
                        .lock()
                        .unwrap()
                        .1
                        .get(&i)
                        .is_some_and(|o| self.galloc.load(Relaxed) == 0 || self.inst(*o as usize).depth & GALLOC == 0))
    }
    /// The code `target` as the image names it.
    pub fn as_named(&self, target: CodeRef) -> CodeRef {
        let Some(i) = target.as_instance().filter(|_| self.old.some.load(Acquire)) else {
            return target;
        };
        self.old
            .again
            .lock()
            .unwrap()
            .1
            .get(&i)
            .map_or(target, |i| CodeRef::of_instance(*i))
    }
    /// The code `target` for a vtable or constant, which the programs of a project share: if one of them has the checks
    /// of `ub_checks()`, it is the one with them for all. Else it would be that of whichever program is the first.
    pub fn for_all(&self, target: CodeRef) -> CodeRef {
        if !crate::project::has_ub_checks() {
            return target;
        }
        let of_image = target.as_instance().filter(|i| *i < self.base.insts);
        let lax = of_image.filter(|i| self.inst(*i as usize).depth & LAX != 0);
        lax.and_then(|i| self.made([TWIN, i, 0, 0]))
            .map_or(target, CodeRef::of_instance)
    }
    /// What the image found out of an instance: `BIG`, `OWN`. With the checks of `ub_checks()` another one may be
    /// short: it has less taken in. So may one without messages, or a second one for a crate with other checks, whose
    /// code is made here.
    pub fn noted(&self, f: CallableBits, args: Ty) -> u32 {
        let is_second = other().overflow || quiet() && !self.ub;
        self.peek(f, args).filter(|i| *i < self.base.insts).map_or(0, |i| {
            let d = self.inst(i as usize).depth;
            if d & (LAX | STRICT) != 0 {
                self.inst(self.twin(i) as usize).depth
            } else {
                d
            }
        }) & if self.loud && !is_second { BIG | OWN } else { OWN }
    }
    /// Instance `i` of the image being made has something for `mask`.
    pub fn note_inst(&self, i: u32, flags: u32) {
        self.old.notes.lock().unwrap().push((i, flags));
    }
    /// The IR of fn, closure or const `i`, if the image has it and it is right for this program.
    pub fn old_ir(&self, kind: usize, i: u32) -> Option<&'static crate::ir::Kept> {
        let o = &*self.old;
        let of = if kind == WIDEIR { 1 } else { 1 + kind };
        let p = o.parts.iter().rfind(|p| p.from[of] <= i)?;
        let at = *p.irs[kind].get((i - p.from[of]) as usize)?;
        let mask = o.mask.load(Relaxed);
        if at == 0 || mask & ALL != 0 {
            return None;
        }
        let k = crate::ir::Ir::unpack(&p.ir[at as usize..], self.lines.then(|| list(p.raw.lines[0])));
        // The value of a constant is always checked.
        if kind != CONSTIR
            && k.lib & DEPENDS != 0
            && (mask & CHECKS != 0 || crate::project::other_checks() || self.mixes_overflow())
        {
            return None;
        }
        // Two threads may do the same: either will do.
        Some(self.stays(k))
    }
    /// Puts it in the arena.
    fn stays(&self, k: crate::ir::Kept) -> &'static crate::ir::Kept {
        crate::ir::Shelf::new(self.arena.room(std::mem::size_of_val(&k).div_ceil(8))).one(k)
    }
    /// What `Inl::flat` finds for fn or closure `f`: `None`: the image does not know that for this program.
    pub fn old_flat(&self, f: CallableBits, wide: bool) -> Option<Option<&'static crate::ir::Kept>> {
        let o = &*self.old;
        let (kind, i) = match f.get() {
            Callable::Closure(c) => (CLOIR, c.bits()),
            Callable::Fn(f) => (FNIR, f.bits()),
        };
        let p = o.parts.iter().rfind(|p| p.from[1 + kind] <= i)?;
        let at = *p.irs[if wide { WIDEIR } else { kind }].get((i - p.from[1 + kind]) as usize)? as usize;
        let mask = o.mask.load(Relaxed);
        if at == 0 || mask & ALL != 0 {
            return None;
        }
        let n = crate::ir::Ir::flat_of(&p.ir[at..]);
        let k = crate::ir::Ir::unpack(&p.ir[at - n..], self.lines.then(|| list(p.raw.lines[0])));
        if k.lib & DEPENDS != 0 && (mask & CHECKS != 0 || crate::project::other_checks() || self.mixes_overflow()) {
            return None;
        }
        Some((n != 0).then(|| self.stays(k)))
    }
    /// The line and column of token `q`, if the image knows them.
    #[inline]
    pub fn old_spot(&self, q: u32) -> Option<(usize, usize)> {
        if q >= self.base.tok && q < crate::load::X0 || self.old.mask.load(Relaxed) & ALL != 0 {
            return None;
        }
        self.old.parts.iter().find_map(|p| {
            p.spots
                .binary_search_by_key(&q, |x| x.0)
                .ok()
                .map(|i| (p.spots[i].1 as usize, p.spots[i].2 as usize))
        })
    }
    /// The parts for the image, in the order in which `take` gets them.
    pub fn to_image(&self) -> [Vec<u8>; 11] {
        let mut l: Vec<(Key, u32)> = self.old.made.lock().unwrap().iter().map(|(k, i)| (*k, *i)).collect();
        l.extend(self.strs.lock().unwrap().iter().map(|(k, o)| ([STR, k.0, k.1 as u32, 0], *o)));
        l.extend(
            self.vtabs
                .lock()
                .unwrap()
                .iter()
                .map(|(k, o)| ([VTABLE, k.of.bits(), k.asks.map_or(NONE, crate::keys::Asks::bits), k.args.bits()], *o)),
        );
        l.extend(
            self.paths
                .lock()
                .unwrap()
                .iter()
                .map(|(k, o)| ([PATH, (*k >> 32) as u32, *k as u32, 0], *o)),
        );
        l.extend(self.recs.lock().unwrap().iter().map(|(k, o)| ([REC, k.0, k.1, k.2], *o)));
        let codes: HashMap<u32, CodeRef> = self.fnobjs.lock().unwrap().0.iter().copied().collect();
        l.extend(codes.iter().map(|(o, t)| ([CODE, t.bits(), 0, 0], *o)));
        // And what is below.
        l.extend(
            self.old
                .keys
                .iter()
                .filter(|k| k[0] != 0)
                .map(|k| ([k[0], k[1], k[2], k[3]], k[4])),
        );
        l.sort_unstable();
        l.dedup_by_key(|k| k.0);
        let mut keys = vec![[0u32; 5]; (l.len() * 2 + 2).next_power_of_two()];
        for (k, v) in l {
            let mut i = hash(&k);
            let m = keys.len() - 1;
            while keys[i & m][0] != 0 {
                i += 1;
            }
            keys[i & m] = [k[0], k[1], k[2], k[3], v];
        }
        let (mut heads, mut by, mut re, mut un): (_, _, Vec<(u32, u32, u32)>, Vec<(u32, u32)>) =
            (vec![], vec![], vec![], vec![]);
        for i in self.old.parts.last().map_or(0, |p| p.end()[0]) as usize..self.objs.len() {
            let o = self.ob(i);
            heads.push(Head {
                align: o.align,
                flags: o.cst as u32 | (o.var as u32) << 1 | (o.val as u32) << 2,
                own: o.own.map_or(NONE, ConstId::bits),
                code: codes.get(&(i as u32)).copied().unwrap_or(CodeRef::NONE),
                bytes: (by.len() as u32, o.bytes.len() as u32),
                relocs: (re.len() as u32, o.relocs.len() as u32),
                unset: (un.len() as u32, o.unset.len() as u32),
            });
            by.extend(&o.bytes);
            re.extend(&o.relocs);
            un.extend(&o.unset);
        }
        let ir = self.old.packed.lock().unwrap();
        [
            bytes(&keys).to_vec(),
            bytes(&heads).to_vec(),
            by,
            bytes(&re).to_vec(),
            bytes(&un).to_vec(),
            bytes(&ir.0[0]).to_vec(),
            bytes(&ir.0[1]).to_vec(),
            bytes(&ir.0[2]).to_vec(),
            bytes(&ir.0[3]).to_vec(),
            bytes(&ir.1).to_vec(),
            bytes(&ir.2).to_vec(),
        ]
    }
    pub fn take(&self, p: [&'static [u8]; 11], raw: Raw) {
        let o = self.old.get_mut();
        o.keys = list(p[0]);
        let x = Part {
            from: o.parts.last().map_or([0; 4], |p| p.end()),
            heads: list(p[1]),
            bytes: p[2],
            relocs: list(p[3]),
            unset: list(p[4]),
            irs: std::array::from_fn(|i| list(p[5 + i])),
            ir: list(p[9]),
            spots: list(p[10]),
            raw,
        };
        if self.win.no == 0 {
            self.objs.set_len(x.end()[0] as usize);
        }
        o.parts.push(x);
        *o.mask.get_mut() = FAILED | if self.symbols { 0 } else { NAMES };
    }
}
/// Compiles the fns of the crate just read that have no parameters, and what they use, for its image. `run` makes the
/// code of all instances.
pub fn make<'g, C: crate::cg::Gen + 'static>(
    g: &'g G,
    threads: usize,
    c: C,
    run: impl Fn(C, usize) -> (C, Vec<CompileError>),
) -> Vec<CompileError> {
    // What is read now is read as in a program: as if this crate were done.
    let (base, direct) = (*g.base, g.direct.peek());
    g.base.get_mut().fns = FnId::at(g.fns.len() as u32);
    g.direct.put(FnId::at(u32::MAX));
    // What could not be made before is left to the program.
    g.old.mask.store(0, Relaxed);
    let (from, i0) = (g.old.parts.last().map_or([0; 4], |p| p.end()), g.base.insts as usize);
    let first = from[1].max(NBF.bits());
    g.pbatch.set_len(i0);
    // What every program reaches, first and with all that it uses: so the pages with it are few.
    let hot: HashMap<&str, Vec<&str>> = include_str!("hot.txt")
        .lines()
        .map(|l| {
            let mut l = l.split(' ');
            (l.next().unwrap(), l.collect())
        })
        .collect();
    let mut paths: HashMap<ModId, String> = HashMap::default();
    for f in (first as usize..g.fns.len()).map(|f| FnId::at(f as u32)) {
        let x = &g.fns[f];
        if x.np == 0
            && x.has_body()
            && x.of_trait().is_none()
            && hot
                .get(&**paths.entry(x.module).or_insert_with(|| g.module_path(x.module)))
                .is_some_and(|l| l.contains(&g.name(x.name)))
        {
            g.instance(f.into(), t::UNIT, 0);
        }
    }
    // Around nearly every `main`: `lang_start::<()>`.
    let start = g.syms.find("lang_start");
    for f in (first as usize..g.fns.len()).map(|f| FnId::at(f as u32)) {
        let x = &g.fns[f];
        if Some(x.name) == start && x.np == 1 && x.has_body() && g.module_path(x.module) == "std::rt" {
            g.instance(f.into(), g.intern_tuple(&[t::UNIT]), 0);
        }
    }
    // See `NAMES`. `resolve` finds a name and `Symbol::name` makes it readable; `<SymbolName as Display>::fmt` prints
    // it. Nobody calls the last two if the first finds nothing, but they lead to rustc-demangle, a third of a small
    // program.
    let names: Vec<FnId> = (first as usize..g.fns.len())
        .map(|f| FnId::at(f as u32))
        .filter(|f| {
            let x = &g.fns[*f];
            if x.np != 0 || !x.has_body() || !matches!(g.name(x.name), "resolve" | "name" | "fmt") {
                return false;
            }
            match &*g.module_path(x.module) {
                "std::backtrace_rs::symbolize::gimli" => g.name(x.name) != "fmt",
                "std::backtrace_rs::symbolize" => {
                    x.home.is_impl() && g.name(g.traits[g.timpls[x.home.expect_impl()].tr].name) == "Display"
                }
                _ => false,
            }
        })
        .collect();
    // wasm has no `resolve`, and nothing that makes names either.
    let names = if names.iter().any(|f| g.name(g.fns[*f].name) == "resolve") {
        names
    } else {
        vec![]
    };
    // They are not to be taken in, or the way around them is gone.
    for f in &names {
        let x = g.fns.at(*f);
        x.inl = x.inl & !crate::inline::HINT_ | crate::inline::NEVER;
    }
    let mute = names.first().map(|_| g.instance(FDROP.into(), t::UNIT, 0));
    crate::subt("-");
    let (c, mut errs) = run(c, i0);
    crate::subt("what all use");
    let i1 = g.insts.len();
    // Now that the last one is here: what alloc declares.
    for f in NBF.run(first - NBF.bits()) {
        let x = &g.fns[f];
        if x.code.is_of_alloc() {
            g.instance(f.into(), t::UNIT, 0);
        }
    }
    for f in (first as usize..g.fns.len()).map(|f| FnId::at(f as u32)) {
        let x = &g.fns[f];
        if x.np == 0 && x.has_body() && x.of_trait().is_none() {
            g.instance(f.into(), t::UNIT, 0);
        }
    }
    if let Some(j) = mute {
        for f in names {
            let i = g.instance(f.into(), t::UNIT, 0);
            g.note_inst(i, NAMES);
            g.old.made.lock().unwrap().insert([MUTE, i, 0, 0], j);
        }
    }
    crate::subt("list");
    // Generic bodies, for programs to make instances of.
    let l: Vec<FnId> = (first as usize..g.fns.len())
        .map(|f| FnId::at(f as u32))
        .filter(|f| {
            let x = &g.fns[*f];
            x.has_body() && (x.np != 0 || x.opaques.is_some())
        })
        .collect();
    let each = |l: &[FnId], f: &(dyn Fn(FnId, &mut crate::fx::Fx<'g>) + Sync)| {
        crate::par::map(
            threads,
            l.len(),
            |_| crate::fx::Fx::new(g),
            |fx, i| {
                let r = guard(|| f(l[i], fx));
                if r.is_err() {
                    fx.anew();
                }
                r.err().map(|mut e| {
                    if e.tok == 0 {
                        e.tok = g.fns[l[i]].sig;
                    }
                    g.blame(&mut e);
                    e
                })
            },
        )
    };
    errs.extend(
        each(&l, &|f, fx| {
            crate::instances::dep_body(g, f, fx);
        })
        .into_iter()
        .flatten(),
    );
    // And for arguments without a size. What cannot be made is left to the program, if it asks.
    each(&l, &|f, fx| {
        if g.fns[f].np != 0 && fx.relaxed_of(f) != 0 {
            crate::instances::wide_ir(g, f.into(), false, fx);
        }
    });
    crate::subt("generic bodies");
    let (mut c, more) = run(c, i1);
    crate::subt("instances");
    errs.extend(more);
    if crate::inside() && g.ub {
        let mut asks: Vec<bool> = (0..i0).map(|i| g.inst(i).depth & LAX != 0).collect();
        let (mut from, mut have, mut strict) = (i0, 0..0, vec![]);
        loop {
            let n = g.insts.len();
            g.doubles(from, have, &mut asks, c.relocs());
            let end = g.insts.len();
            if end == n {
                break;
            }
            g.old.phase.store(1, Relaxed);
            let (d, more) = run(c, n);
            c = d;
            errs.extend(more);
            strict.push(n..g.insts.len());
            // Those that came up only now have the checks: what is without them calls others.
            from = g.insts.len();
            for i in end..from {
                g.other_of(i, PLAIN);
            }
            have = from..g.insts.len();
            if have.is_empty() {
                break;
            }
            asks.resize(from, false);
            g.old.phase.store(2, Relaxed);
            let (d, more) = run(c, from);
            c = d;
            errs.extend(more);
        }
        let mut l = g.old.notes.lock().unwrap();
        // A plain fn is there once, without the checks, but may be taken in with them, which can be shorter: it was not
        // when the image was made, so nobody may think so later.
        let m = g.old.made.lock().unwrap();
        let mut asked: Vec<u32> = l
            .iter()
            .filter(|x| x.1 == LAX && !m.contains_key(&[TWIN, x.0, 0, 0]))
            .map(|x| x.0)
            .collect();
        asked.sort_unstable();
        l.iter_mut()
            .filter(|x| x.1 & BIG != 0 && asked.binary_search(&x.0).is_ok())
            .for_each(|x| x.1 &= !BIG);
        l.retain(|x| x.1 != LAX);
        l.extend(strict.into_iter().flatten().map(|i| (i as u32, STRICT)));
        l.extend(m.keys().filter(|k| k[0] == TWIN).map(|k| (k[1], LAX)));
    } else {
        g.old.notes.lock().unwrap().retain(|x| x.1 != LAX);
    }
    if crate::inside() {
        g.old.made.lock().unwrap().insert([TWIN, u32::MAX, 0, 0], 0);
    }
    crate::subt("second ones");
    // Its first word stands for nothing.
    let mut notes: Vec<u64> = vec![0];
    {
        let mut l = g.old.packed.lock().unwrap();
        let ([fns, clos, consts, wide], ir, spots) = &mut *l;
        let mut toks = vec![];
        ir.push(0);
        // Those with their small callees in them, by fn, by closure, and by fn for arguments without a size.
        let (nf, nc) = (g.fns.len() - from[1] as usize, g.clos.len() - from[2] as usize);
        let second = |i: usize| g.wbodies.lock().unwrap().get(&(from[1] + i as u32)).and_then(|k| k.now());
        let kept = |i: usize| {
            if i < nf {
                g.body(FnId::at(from[1] + i as u32))
            } else if i < nf + nc {
                g.clos[CloId::at(from[2]).nth((i - nf) as u32)].kept.get()
            } else {
                second(i - nf - nc)
            }
        };
        // `None`: not looked at yet.
        let mut flats: Vec<Option<Option<&'static crate::ir::Kept>>> = vec![None; nf + nc + nf];
        // Bodies that were not needed before may be read here.
        loop {
            let l: Vec<_> = (0..flats.len())
                .filter(|i| flats[*i].is_none())
                .filter_map(|i| Some((i, kept(i)?)))
                .collect();
            if l.is_empty() {
                break;
            }
            let r = crate::par::map(
                threads,
                l.len(),
                |_| crate::inline::Inl::new(g),
                |inl, j| {
                    let (i, body) = l[j];
                    let wide = i >= nf + nc;
                    let f = if i < nf {
                        FnId::at(from[1] + i as u32).into()
                    } else if wide {
                        FnId::at(from[1] + (i - nf - nc) as u32).into()
                    } else {
                        CallableBits::closure(CloId::at(from[2]).nth((i - nf) as u32))
                    };
                    guard(|| inl.flat(f, body, wide)).unwrap_or(None)
                },
            );
            for ((i, _), p) in l.into_iter().zip(r) {
                flats[i] = Some(p);
            }
        }
        let mut one = |k: Option<&'static crate::ir::Kept>, i: usize| {
            if let Some(k) = k {
                let flat = flats.get(i).copied().flatten().flatten();
                let mut put = |k: &crate::ir::Kept, flat| {
                    toks.extend(k.at.iter().map(|a| a.tok));
                    toks.push(k.def);
                    k.pack(ir, &mut notes, flat)
                };
                let flat = flat.map_or(0, |flat| put(flat, 0));
                put(k, flat)
            } else {
                0
            }
        };
        fns.extend((0..nf).map(|i| one(kept(i), i)));
        clos.extend((0..nc).map(|i| one(kept(nf + i), nf + i)));
        consts.extend((from[3] as usize..g.consts.len()).map(|c| ConstId::at(c as u32)).map(|c| {
            if g.consts[c].state.get() == ValueIs::Known && g.consts[c].np != 0 {
                one(g.kbodies.row(c).get(), usize::MAX)
            } else {
                0
            }
        }));
        wide.extend((0..nf).map(|i| one(second(i), nf + nc + i)));
        for q in toks {
            spots.extend([g.srcpos(q), g.callpos(q)].map(|q| (q, 0, 0)));
        }
        spots.sort_unstable();
        spots.dedup();
        spots.retain_mut(|x| {
            x.0 != 0 && g.cut(x.0).is_some() && {
                let (l, c) = g.place(x.0);
                *x = (x.0, l as u32, c as u32);
                true
            }
        });
    }
    crate::subt("packing");
    let c: &'static C = Box::leak(Box::new(c));
    let n = g.insts.len();
    g.pbatch.set_len(n);
    let galloc = |f: CallableBits| {
        f.as_fn()
            .filter(|f| *f >= NBF)
            .map(|f| &g.fns[f])
            .is_some_and(|x| matches!(x.code.get(), FnCode::Alloc(_)))
    };
    for i in i0..n {
        let x = &g.insts[i];
        x.depth
            .set(ALL | g.pbatch[i].has_failed() as u32 * FAILED | galloc(x.f.get()) as u32 * GALLOC);
        let b = g.pbatch.at(i);
        (b.first_fn, b.end_fn) = (FnId::at(0), FnId::at(0));
    }
    for (i, f) in g.old.notes.lock().unwrap().iter() {
        let noted = &g.insts[*i as usize].depth;
        noted.set(noted.get() | f);
    }
    let (parts, rec, files) = c.sites().raw();
    let (sigs, isigs) = c.raw_sigs();
    let ready = crate::lines::Ready::make(g, c, i0, threads);
    g.old.get_mut().new = Some(Raw {
        code: c.code().part(0, c.code().n),
        relocs: bytes::<Reloc>(c.relocs()),
        parts,
        rec,
        files: Box::leak(files.into_boxed_slice()),
        sigs,
        isigs,
        unw: {
            let u = c.unw();
            [bytes(&u.frs), &u.rows, bytes(&u.rel)]
        },
        lines: [
            bytes(notes.leak()),
            ready.leak(),
            bytes(g.asked(FnId::at(from[1])).leak()),
            bytes(g.starts(FnId::at(from[1])).leak()),
        ],
    });
    *g.base.get_mut() = base;
    g.direct.put(direct);
    errs
}
