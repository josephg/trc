//! Instances: fns for certain types, by number, and the objects that stand for code.
use crate::{glob::*, lex::*, util::*};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::*;

/// What a call, or a pointer to a fn, refers to. One of these, told apart by the upper bits:
/// - a fn without type arguments, by its number in `G::fns`;
/// - an instance, by its number in `G::insts`;
/// - a routine that the linker makes, such as `ROUTINE_PANIC`;
/// - a slot in the vtable of the first argument. This is only for calls while code is made, no relocation has it.
///
/// So it is not a number of a fn, and neither one of an instance: `as_fn` and `as_instance` ask which it is. In a
/// relocation it is there with a mark for how it is meant, see `RelocTarget`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
#[repr(transparent)]
pub struct CodeRef(u32);

impl CodeRef {
    /// Of an instance. Below it numbers are fns.
    const INSTANCE: u32 = 1 << 29;
    const ROUTINE: u32 = crate::cg::RPANIC;
    const VIRTUAL: u32 = Self::ROUTINE | 1 << 29;
    /// Of a slot: the first argument is a struct with the pointer in it, such as `Pin<&mut Self>`, see `G::slot_of`.
    pub const IN_STRUCT: u32 = 1 << 28;
    const SLOT: u32 = Self::IN_STRUCT - 1;
    /// No code is known: a call through a pointer.
    pub const NONE: CodeRef = CodeRef(NONE);

    #[inline(always)]
    pub fn of_fn(f: FnId) -> CodeRef {
        debug_assert!(f.bits() < Self::INSTANCE);
        CodeRef(f.bits())
    }
    #[inline(always)]
    pub fn of_instance(i: u32) -> CodeRef {
        debug_assert!(i < Self::INSTANCE);
        CodeRef(Self::INSTANCE | i)
    }
    pub const fn routine(k: u32) -> CodeRef {
        CodeRef(Self::ROUTINE | k)
    }
    /// Through slot `s`, which may have `IN_STRUCT`.
    pub fn slot(s: u32) -> CodeRef {
        CodeRef(Self::VIRTUAL | s)
    }

    #[inline(always)]
    pub fn as_fn(self) -> Option<FnId> {
        (self.0 < Self::INSTANCE).then_some(FnId::at(self.0))
    }
    #[inline(always)]
    pub fn as_instance(self) -> Option<u32> {
        (self.0 & !(Self::INSTANCE - 1) == Self::INSTANCE).then_some(self.0 & (Self::INSTANCE - 1))
    }
    /// Goes through a vtable.
    #[inline(always)]
    pub fn is_virtual(self) -> bool {
        self.0 & !(Self::IN_STRUCT | Self::SLOT) == Self::VIRTUAL
    }
    /// Through a vtable, and the pointer to that is in a struct.
    #[inline(always)]
    pub fn in_struct(self) -> bool {
        self.is_virtual() && self.0 & Self::IN_STRUCT != 0
    }
    /// The number of the slot, if it `is_virtual`.
    #[inline(always)]
    pub fn slot_number(self) -> u32 {
        self.0 & Self::SLOT
    }

    /// As one number, for tables and relocations.
    #[inline(always)]
    pub const fn bits(self) -> u32 {
        self.0
    }
    #[inline(always)]
    pub const fn from_bits(bits: u32) -> CodeRef {
        CodeRef(bits)
    }
}

impl G {
    /// The instance of generic fn `f` for the tuple type `args`.
    pub fn instance(&self, f: CallableBits, args: Ty, depth: u32) -> u32 {
        let i = self.instmap.get(
            mix((f.bits() as u64) << 32 | args.bits() as u64, 0x9E37_79B9_7F4A_7C15),
            |i| {
                let x = self.inst(i as usize);
                (x.f, x.args) == (f, args)
            },
            || self.push_inst(f, args, depth),
        );
        let i = if i < self.base.insts && self.inst(i as usize).depth & (crate::pre::LAX | crate::pre::STRICT) != 0
            || self.twins()
        {
            self.twin(i)
        } else {
            i
        };
        let i = if !self.old.odd.is_empty() && crate::pre::other() != Default::default() {
            self.odd_one(i, depth)
        } else {
            i
        };
        if i < self.base.insts && self.unfit(i) {
            self.again(i, depth)
        } else {
            i
        }
    }
    /// The same, as what a call of it refers to.
    #[inline]
    pub fn instance_code(&self, f: CallableBits, args: Ty, depth: u32) -> CodeRef {
        CodeRef::of_instance(self.instance(f, args, depth))
    }
    /// Its number, if there is one.
    pub fn peek(&self, f: CallableBits, args: Ty) -> Option<u32> {
        self.instmap
            .find(mix((f.bits() as u64) << 32 | args.bits() as u64, 0x9E37_79B9_7F4A_7C15), |i| {
                let x = self.inst(i as usize);
                (x.f, x.args) == (f, args)
            })
    }
    #[cold]
    pub fn too_deep_fn(&self, at: u32, f: CallableBits) -> ! {
        // Not with which types: that differs with the number of threads.
        let name = f.as_fn().map_or("{closure}", |f| self.name(self.fns[f].name));
        fail(at, format!("reached the recursion limit while instantiating `{name}`"))
    }
    pub fn push_inst(&self, f: CallableBits, args: Ty, depth: u32) -> u32 {
        if depth > 128 && depth > self.limits_all() {
            self.halt.store(true, Relaxed);
            self.too_deep_fn(self.ftok(f), f);
        }
        if depth > 12 && self.is_endless(args) {
            self.halt.store(true, Relaxed);
            self.too_deep_fn(self.ftok(f), f);
        }
        let i = self.insts.claim(1);
        let row = self.insts.row(i as usize);
        row.f.put(f);
        row.args.put(args);
        // Until then another worker may be waiting for it.
        row.depth.set(depth + 1);
        let n = (i - self.base.insts) as usize;
        if n >= 1 << 14 && n.is_power_of_two() {
            self.exploding(n);
        }
        i
    }
    /// Has the type more parts than any may have, if each counts as often as it is there? Those that hold themselves
    /// twice at each level are that soon, long before they are too deep. rustc: `type_length`.
    #[cold]
    #[inline(never)]
    fn is_endless(&self, t: Ty) -> bool {
        const MOST: u64 = 1 << 24;
        fn length(g: &G, t: Ty, known: &mut HashMap<Ty, u64, Bh>) -> u64 {
            let t = g.base(t);
            if t.is_prim() || t.is_local() {
                return 1;
            }
            if let Some(there) = known.get(&t) {
                return *there;
            }
            let all = g.parts_of(t).iter().fold(1, |sum: u64, part| sum.saturating_add(length(g, *part, known)));
            known.insert(t, all);
            all
        }
        length(self, t, &mut Default::default()) > MOST
    }
    /// Endless recursion that branches fills the memory long before it is deep. It is there if one fn makes up much of
    /// the instances and its arguments are in each other, level after level.
    #[cold]
    #[inline(never)]
    fn exploding(&self, n: usize) {
        if self.mac.limit.load(Relaxed) > 128 {
            return;
        }
        let at = self.base.insts as usize;
        let all = || {
            (at..at + n)
                .filter(|i| self.insts[*i].depth.get() != 0)
                .map(|i| self.inst(i))
                .filter(|x| x.f >= NBF.into())
        };
        let mut by: HashMap<CallableBits, usize, Bh> = Default::default();
        for x in all() {
            *by.entry(x.f).or_default() += 1;
        }
        fn levels(g: &G, t: Ty, on: &HashSet<Ty>, memo: &mut HashMap<Ty, u32>) -> u32 {
            let t = g.base(t);
            if t.is_prim() || t.is_local() {
                return 0;
            }
            if let Some(n) = memo.get(&t) {
                return *n;
            }
            let below = match g.look(t) {
                Tk::Tuple(a) | Tk::App(_, a) => g.list(a).iter().map(|i| levels(g, *i, on, memo)).max().unwrap_or(0),
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::Closure(_, e) | Tk::FnDef(_, e) | Tk::FnPtr(e) => {
                    levels(g, e, on, memo)
                }
                _ => 0,
            };
            let r = below + on.contains(&t) as u32;
            memo.insert(t, r);
            r
        }
        let mut by: Vec<_> = by.into_iter().filter(|x| x.1 >= n / 16).map(|x| x.0).collect();
        by.sort_unstable();
        for f in by {
            let l: Vec<Ty> = all().filter(|x| x.f == f).map(|x| x.args).collect();
            let on: HashSet<Ty> = l
                .iter()
                .flat_map(|a| self.tuple_of(*a).iter().map(|t| self.base(*t)))
                .filter(|t| !t.is_prim())
                .collect();
            let mut memo = HashMap::new();
            if l.iter().any(|a| levels(self, *a, &on, &mut memo) >= 8) {
                self.halt.store(true, Relaxed);
                self.too_deep_fn(self.ftok(f), f);
            }
        }
    }
    /// Row `i` of `insts`, which is there: whoever has its number from `instance` or an image knows that.
    #[inline]
    pub fn inst(&self, i: usize) -> Instance {
        let row = &self.insts[i];
        Instance { f: row.f.peek(), args: row.args.peek(), depth: row.depth.peek() }
    }
    /// Instance `i < insts.len()`, which another thread may just be adding.
    pub fn inst_at(&self, i: usize) -> Instance {
        let depth = loop {
            match self.insts[i].depth.get() {
                0 => std::hint::spin_loop(),
                told => break told - 1,
            }
        };
        Instance { depth, ..self.inst(i) }
    }
    /// The fn whose body has the code of `f`: itself, or the one that the closure is in; none if that is in a constant.
    pub fn fn_of(&self, f: CallableBits) -> Option<FnId> {
        match f.get() {
            Callable::Fn(f) => Some(f),
            Callable::Closure(c) => self.clos[c].within.peek().as_fn(),
        }
    }
    /// Where fn or closure `f` of an instance is defined.
    pub fn ftok(&self, f: CallableBits) -> u32 {
        match f.get() {
            Callable::Fn(f) => self.fns[f].sig,
            Callable::Closure(c) => self.clos[c].tok,
        }
    }
    /// The code of a fn item or closure type without captures.
    pub fn code_of(&self, t: Ty, depth: u32) -> CodeRef {
        match self.look(t) {
            Tk::FnDef(f, _) if self.fns[f].np == 0 => self.plain_fn(f.into()),
            Tk::FnDef(f, a) if self.fns[f].of_trait().is_some() => self.resolve(f.into(), a, depth),
            Tk::FnDef(f, a) => self.instance_code(f.into(), a, depth),
            Tk::Closure(c, a) => self.instance_code(CallableBits::closure(c), a, depth),
            _ => unreachable!(),
        }
    }
    /// In a project: the code that object `o` stands for, if it is one of these. That is known before anybody else has
    /// the number of the object.
    pub fn code_of_object(&self, o: u32) -> Option<CodeRef> {
        if !self.in_project() {
            return None;
        }
        match *self.objcode.row(o as usize) {
            0 => None,
            bits => Some(CodeRef::from_bits(bits.wrapping_sub(1))),
        }
    }
    /// The object that stands for the code `target`.
    pub fn fn_obj(&self, target: CodeRef) -> u32 {
        let target = self.for_all(self.as_named(target));
        if self.base.objs > 1 {
            if let Some(o) = self.made([crate::pre::CODE, target.bits(), 0, 0]) {
                return o;
            }
        }
        self.objs.has_room();
        let mut l = self.fnobjs.lock().unwrap();
        let (l, m) = &mut *l;
        // Those from an image are not in the map yet.
        if m.len() != l.len() {
            m.extend(l.iter().map(|x| (x.1, x.0)));
        }
        if let Some(x) = m.get(&target) {
            return *x;
        }
        let o = self.new_obj(Obj {
            unset: vec![],
            bytes: vec![],
            relocs: vec![],
            align: self.pw,
            cst: false,
            own: None,
            var: false,
            val: false,
        });
        if self.in_project() {
            self.objcode.set(o as usize, target.bits().wrapping_add(1));
        }
        l.push((o, target));
        m.insert(target, o);
        o
    }
    /// The fn of fn item type `t`, or else `FSPREAD`, which has no caller to tell of.
    pub fn tracked(&self, t: Ty) -> FnId {
        match self.kind(t) {
            Tk::FnDef(h, _) if mods(t) == 0 => h,
            _ => FSPREAD,
        }
    }
    /// The fn that instance `i` is of, or calls with a tuple.
    pub fn told_of(&self, i: u32) -> CallableBits {
        let x = self.inst(i as usize);
        if x.f == FSPREAD {
            self.tracked(self.tuple_of(x.args)[0]).into()
        } else {
            x.f
        }
    }
    /// The fn that a tuple struct or variant is, made when it is first used as a value. It has no text: `derived`, with
    /// `import` 2 and what it makes in `igt`.
    #[cold]
    pub fn ctor_fn(&self, x: Def) -> FnId {
        *self
            .ctors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(x)
            .or_insert_with(|| {
                let ai = if dk(x) == d::VARIANT {
                    self.variants[VariantId::of(x)].adt
                } else {
                    AdtId::of(x)
                };
                let a = self.adts[ai];
                let (fields, n, name) = if dk(x) == d::VARIANT {
                    let v = &self.variants[VariantId::of(x)];
                    (v.fields, v.nfields, v.name)
                } else {
                    (a.fields, a.nfields, a.name)
                };
                let ps: Vec<Ty> = self.fields.slice(fields, n as usize).iter().map(|f| f.ty).collect();
                let ret = if a.np == 0 {
                    a.ty
                } else {
                    self.intern_app(ai, &(0..a.np).map(|i| Ty::param(i)).collect::<Vec<_>>())
                };
                // Others may be walking over the table, up to its length: the row has to be there first. Nobody else
                // adds rows once bodies are read, and here only one at a time does.
                self.fns.push(Func {
                    name,
                    module: a.module,
                    self_ty: ret,
                    sig: a.tok,
                    code: FnCode::Constructor(x).into(),
                    params: self.add_list(&ps),
                    ret,
                    igt: 0,
                    gt: 0,
                    home: HomeBits::OWN,
                    b0: a.b0,
                    nb: a.nb as u16,
                    nig: 0,
                    nib: 0,
                    np: a.np as u16,
                    has_self: false,
                    sized: false,
                    cabi: false,
                    win: false,
                    vari: false,
                    asyn: false,
                    unsaf: false,
                    feat: false,
                    inner: false,
                    konst: true,
                    track: false,
                    anon: false,
                    opaques: Maybe::NONE,
                    imp: Maybe::NONE,
                    gives: false,
                    abi: 0,
                    intr: 0,
                    inl: 0,
                    vis: Vis::EVERYWHERE,
                })
            })
    }
    /// The type arguments in `t`, those of a call of `f`: with `...` the types of what is behind the parameters come
    /// after them.
    #[cold]
    pub fn own_args(&self, f: FnId, t: Ty) -> Ty {
        let l = self.tuple_of(t);
        let n = self.fns[f].np as usize;
        if l.len() == n {
            t
        } else {
            self.intern_tuple(&l[..n])
        }
    }
    /// The code of fn `f`, which has no parameters. Those of other crates and derived ones are
    /// compiled when something refers to them, like instances.
    #[inline]
    pub fn plain_fn(&self, f: FnId) -> CodeRef {
        if f < self.direct.peek() || f >= self.dfn0.peek() || self.is_short(f) {
            self.dep_fn(f)
        } else {
            CodeRef::of_fn(f)
        }
    }
    /// The same for a call. Code of the image calls what the library only declares and the program has as something of
    /// C: through a slot, which the linker changes. What is compiled anew does so too: so it has the same bytes.
    #[inline]
    pub fn called(&self, f: FnId) -> CodeRef {
        if f < self.base.fns.into() && !self.fns[f].has_body() && self.slotted(f) {
            CodeRef::of_fn(f)
        } else {
            self.plain_fn(f.into())
        }
    }
    #[cold]
    pub fn slotted(&self, f: FnId) -> bool {
        let x = &self.fns[f];
        !crate::inside()
            && self.target.arch == crate::target::Arch::X64
            && x.cabi
            && x.code.same().is_some_and(|f| f >= self.base.fns)
    }
    /// See `short`.
    pub fn is_short(&self, f: FnId) -> bool {
        let x = &self.fns[f];
        self.short != 0
            && x.has_body()
            && x.np == 0
            && x.opaques.is_none()
            && !x.cabi
            && f >= self.base.fns.into()
            && f < self.dfn0.peek()
            && Some(f) != self.main.peek()
            && x.inl & (crate::inline::NEVER | crate::inline::OUT) == 0
            && self.tok(x.body()).payload()
                <= if x.inl != 0 {
                    8 * crate::inline::HINTED as u32
                } else {
                    self.short
                }
    }
    /// Is the body of such a fn only in place of what the linker puts there?
    pub fn of_linker(&self, intr: u8) -> bool {
        matches!(intr, intr::LOCATE | intr::TRY)
    }
    #[cold]
    fn dep_fn(&self, f: FnId) -> CodeRef {
        let x = &self.fns[f];
        // A new one has to go into `of_linker` too.
        if x.intr == intr::LOCATE {
            return CodeRef::routine(crate::cg::ROUTINE_LOCATE);
        }
        if x.intr == intr::TRY && self.unwinds {
            if self.unwind {
                self.ask_unwind();
            }
            return CodeRef::routine(crate::cg::ROUTINE_TRY);
        }
        // Which definition a declaration leads to is for each program of a project to say, when it is linked.
        if self.in_project() {
            return if !x.has_body() {
                CodeRef::of_fn(f)
            } else {
                self.instance_code(f.into(), t::UNIT, 0)
            };
        }
        let f = if let Some(same) = x.code.same() {
            if x.cabi && f >= self.base.fns.into() && self.target.arch == crate::target::Arch::Wasm32 {
                crate::wasm::same_types(self, f, same);
            }
            same
        } else {
            f
        };
        if f >= self.base.fns && f < self.dfn0.peek() && !self.is_short(f) || !self.fns[f].has_body() {
            CodeRef::of_fn(f)
        } else {
            self.instance_code(f.into(), t::UNIT, 0)
        }
    }
    /// Something may panic: that has to be told.
    #[inline]
    pub fn ask_report(&self) {
        if self.loud && self.report.load(Relaxed) == NONE && self.has_core() {
            self.ask_report1()
        }
    }
    #[cold]
    #[inline(never)]
    fn ask_report1(&self) {
        if self.unwinds {
            self.ask_unwind();
        }
        let i = self.instance(FRT.nth(crate::routines::REPORT).into(), self.intern_tuple(&[t::UNIT]), 0);
        self.report.store(i, Relaxed);
    }
    /// There is something to do on the way of a panic.
    #[cold]
    pub fn ask_unwind(&self) {
        if self.unwind_fns[crate::unwind::part::PERSONALITY].load(Relaxed) != NONE {
            return;
        }
        for i in 0..self.unwind_fns.len() {
            let f = self.lang[La::UNWSTART as usize + i].peek();
            if f != 0 {
                self.unwind_fns[i].store(self.instance(FnId::at(f).into(), t::UNIT, 0), Relaxed);
            }
        }
    }
    pub fn str_obj(&self, sym: u32) -> (u32, u32) {
        self.objs.has_room();
        let mut m = self.strs.lock().unwrap();
        let o = *m.entry((sym, true)).or_insert_with(|| {
            if let Some(o) = self.made([crate::pre::STR, sym, 1, 0]) {
                return o;
            }
            let mut b = str_bytes(self.lit(sym), 0);
            if is_cstr(self.lit(sym)) {
                b.push(0);
            }
            self.new_obj(Obj {
                unset: vec![],
                bytes: b,
                relocs: vec![],
                align: 1,
                cst: false,
                own: None,
                var: false,
                val: false,
            })
        });
        (o, self.ob(o as usize).bytes.len() as u32)
    }
}
