//! Instances: fns for certain types, by number, and the objects that stand for code.
use crate::{attr, glob::*, lex::*, util::*};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU32, Ordering::*};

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
    pub fn of_fn(f: u32) -> CodeRef {
        debug_assert!(f < Self::INSTANCE);
        CodeRef(f)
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
    pub fn as_fn(self) -> Option<u32> {
        (self.0 < Self::INSTANCE).then_some(self.0)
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
    pub fn instance(&self, f: u32, args: Ty, depth: u32) -> u32 {
        let i = self.instmap.get(
            mix((f as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15),
            |i| {
                let x = &self.insts[i as usize];
                (x.f, x.args) == (f, args)
            },
            || self.push_inst(f, args, depth),
        );
        let i = if i < self.base.insts && self.insts[i as usize].depth & (crate::pre::LAX | crate::pre::STRICT) != 0
            || self.twins()
        {
            self.twin(i)
        } else {
            i
        };
        let i = if !self.old.odd.is_empty() && crate::pre::quiet() {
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
    pub fn instance_code(&self, f: u32, args: Ty, depth: u32) -> CodeRef {
        CodeRef::of_instance(self.instance(f, args, depth))
    }
    /// Its number, if there is one.
    pub fn peek(&self, f: u32, args: Ty) -> Option<u32> {
        self.instmap
            .find(mix((f as u64) << 32 | args as u64, 0x9E37_79B9_7F4A_7C15), |i| {
                let x = &self.insts[i as usize];
                (x.f, x.args) == (f, args)
            })
    }
    /// Has the name of `ty` no more than `left` parts? Those are taken from it.
    #[cold]
    fn is_small(&self, ty: Ty, left: &mut u32) -> bool {
        if *left == 0 {
            return false;
        }
        *left -= 1;
        if mods(ty) != 0 {
            return self.is_small(self.deref(ty).1, left);
        }
        match self.tys[ty as usize] {
            Tk::Tuple(from, n) | Tk::App(_, from, n) => self
                .tylist
                .slice(from as usize, n as usize)
                .iter()
                .all(|part| self.is_small(*part, left)),
            Tk::Array(part, _) => self.is_small(part, left),
            _ => true,
        }
    }
    #[cold]
    pub fn too_deep_fn(&self, at: u32, f: u32, args: Ty) -> ! {
        if f & CLOF != 0 {
            fail(at, "reached the recursion limit while instantiating `{closure}`");
        }
        let mut name = self.name(self.fns[f as usize].name).to_string();
        if let (true, Tk::Tuple(from, n)) = (args < LOCAL && mods(args) == 0, self.tys[args.min(LOCAL - 1) as usize]) {
            // The types may be so large that their names never end.
            let mut left = 100;
            let list: Vec<String> = self
                .tylist
                .slice(from as usize, n as usize)
                .iter()
                .map(|ty| {
                    if self.is_small(*ty, &mut left) {
                        self.tyname(*ty)
                    } else {
                        "...".into()
                    }
                })
                .collect();
            name += &format!("::<{}>", list.join(", "));
        }
        fail(at, format!("reached the recursion limit while instantiating `{name}`"))
    }
    pub fn push_inst(&self, f: u32, args: Ty, depth: u32) -> u32 {
        if depth > 128 && depth > self.limits_all() {
            self.halt.store(true, Relaxed);
            self.too_deep_fn(self.ftok(f), f, args);
        }
        let x = self.insts.alloc(1);
        // `depth` is left alone until the end: another worker may be waiting for it.
        let i = unsafe {
            (&raw mut (*x).f).write(f);
            (&raw mut (*x).args).write(args);
            x.offset_from(self.insts.raw())
        };
        self.inst_depth(i as usize).store(depth + 1, Release);
        let n = i as usize - self.base.insts as usize;
        if n >= 1 << 14 && n.is_power_of_two() {
            self.exploding(n);
        }
        i as u32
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
                .filter(|i| self.inst_depth(*i).load(Acquire) != 0)
                .map(|i| &self.insts[i])
                .filter(|x| x.f >= NBF)
        };
        let mut by: HashMap<u32, usize, Bh> = Default::default();
        for x in all() {
            *by.entry(x.f).or_default() += 1;
        }
        fn levels(g: &G, t: Ty, on: &HashSet<Ty>, memo: &mut HashMap<Ty, u32>) -> u32 {
            let t = t & BASE;
            if t < t::NPRIM || t & LOCAL != 0 {
                return 0;
            }
            if let Some(n) = memo.get(&t) {
                return *n;
            }
            let below = match g.tys[t as usize] {
                Tk::Tuple(a, n) | Tk::App(_, a, n) => {
                    (a..a + n).map(|i| levels(g, g.tylist[i as usize], on, memo)).max().unwrap_or(0)
                }
                Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::Closure(_, e) | Tk::FnDef(_, e) | Tk::FnPtr(e, _) => {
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
                .flat_map(|a| self.tuple_of(*a).iter().map(|t| t & BASE))
                .filter(|t| *t >= t::NPRIM)
                .collect();
            let mut memo = HashMap::new();
            if l.iter().any(|a| levels(self, *a, &on, &mut memo) >= 8) {
                self.halt.store(true, Relaxed);
                self.too_deep_fn(self.ftok(f), f, l[l.len() - 1]);
            }
        }
    }
    /// The depth of instance `i`, + 1: 0 until all of the instance is there. Only the list `insts` itself tells of it
    /// before.
    fn inst_depth(&self, i: usize) -> &AtomicU32 {
        unsafe { AtomicU32::from_ptr(&raw mut (*self.insts.spot(i)).depth) }
    }
    /// Instance `i < insts.len()`, which another thread may just be adding.
    pub fn inst_at(&self, i: usize) -> Instance {
        let d = loop {
            match self.inst_depth(i).load(Acquire) {
                0 => std::hint::spin_loop(),
                d => break d - 1,
            }
        };
        Instance { depth: d, ..self.insts[i] }
    }
    /// Where fn or closure `f` of an instance is defined.
    pub fn ftok(&self, f: u32) -> u32 {
        if f & CLOF != 0 {
            self.clos[(f & !CLOF) as usize].tok
        } else {
            self.fns[f as usize].sig
        }
    }
    /// The code of a fn item or closure type without captures.
    pub fn code_of(&self, t: Ty, depth: u32) -> CodeRef {
        match self.tys[t as usize] {
            Tk::FnDef(f, _) if self.fns[f as usize].np == 0 => self.plain_fn(f),
            Tk::FnDef(f, a) if self.fns[f as usize].of_trait().is_some() => self.resolve(f, a, depth),
            Tk::FnDef(f, a) => self.instance_code(f, a, depth),
            Tk::Closure(c, a) => self.instance_code(CLOF | c, a, depth),
            _ => unreachable!(),
        }
    }
    /// The object that stands for the code `target`.
    pub fn fn_obj(&self, target: CodeRef) -> u32 {
        let target = self.as_named(target);
        if self.base.objs > 1 {
            if let Some(o) = self.made([crate::pre::CODE, target.bits(), 0, 0]) {
                return o;
            }
        }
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
            own: NONE,
            var: false,
            val: false,
        });
        l.push((o, target));
        m.insert(target, o);
        o
    }
    /// The fn of fn item type `t`, or else `FSPREAD`, which has no caller to tell of.
    pub fn tracked(&self, t: Ty) -> u32 {
        match self.tys[(t & BASE) as usize] {
            Tk::FnDef(h, _) if mods(t) == 0 => h,
            _ => FSPREAD,
        }
    }
    /// The fn that instance `i` is of, or calls with a tuple.
    pub fn told_of(&self, i: u32) -> u32 {
        let x = &self.insts[i as usize];
        if x.f == FSPREAD {
            self.tracked(self.tuple_of(x.args)[0])
        } else {
            x.f
        }
    }
    /// The fn that a tuple struct or variant is, made when it is first used as a value. It has no text: `derived`, with
    /// `import` 2 and what it makes in `igt`.
    #[cold]
    pub fn ctor_fn(&self, x: Def) -> u32 {
        *self
            .ctors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(x)
            .or_insert_with(|| {
                let ai = if dk(x) == d::VARIANT {
                    self.variants[di(x)].adt
                } else {
                    di(x) as u32
                };
                let a = self.adts[ai as usize];
                let (fields, n, name) = if dk(x) == d::VARIANT {
                    let v = &self.variants[di(x)];
                    (v.fields, v.nfields, v.name)
                } else {
                    (a.fields, a.nfields, a.name)
                };
                let ps: Vec<Ty> = self.fields.slice(fields as usize, n as usize).iter().map(|f| f.ty).collect();
                let ret = if a.np == 0 {
                    a.ty
                } else {
                    self.intern_app(ai, &(0..a.np).map(|i| t::PARAM0 + i).collect::<Vec<_>>())
                };
                self.fns.extend(&[Func {
                    name,
                    module: a.module,
                    self_ty: ret,
                    sig: a.tok,
                    body: a.tok,
                    params: self.tylist.extend(&ps),
                    nparams: n,
                    ret,
                    import: 2,
                    igt: x,
                    gt: 0,
                    tr: 0,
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
                    opaques: 0,
                    imp: 0,
                    forever: false,
                    still: false,
                    gives: false,
                    abi: 0,
                    intr: 0,
                    inl: 0,
                    vis: 0,
                }])
            })
    }
    /// The type arguments in `t`, those of a call of `f`: with `...` the types of what is behind the parameters come
    /// after them.
    #[cold]
    pub fn own_args(&self, f: u32, t: Ty) -> Ty {
        let l = self.tuple_of(t);
        let n = self.fns[f as usize].np as usize;
        if l.len() == n {
            t
        } else {
            self.intern_tuple(&l[..n])
        }
    }
    /// The code of fn `f`, which has no parameters. Those of other crates and derived ones are
    /// compiled when something refers to them, like instances.
    #[inline]
    pub fn plain_fn(&self, f: u32) -> CodeRef {
        if f < *self.direct || f >= *self.dfn0 || self.is_short(f) {
            self.dep_fn(f)
        } else {
            CodeRef::of_fn(f)
        }
    }
    /// The same for a call. Code of the image calls what the library only declares and the program has as something of
    /// C: through a slot, which the linker changes. What is compiled anew does so too: so it has the same bytes.
    #[inline]
    pub fn called(&self, f: u32) -> CodeRef {
        if f < self.base.fns && self.fns[f as usize].body == 0 && self.slotted(f) {
            CodeRef::of_fn(f)
        } else {
            self.plain_fn(f)
        }
    }
    #[cold]
    pub fn slotted(&self, f: u32) -> bool {
        let x = &self.fns[f as usize];
        !crate::inside()
            && self.target.arch == crate::target::Arch::X64
            && x.cabi
            && x.import & attr::OWN != 0
            && x.import & !attr::OWN >= self.base.fns
    }
    /// See `short`.
    pub fn is_short(&self, f: u32) -> bool {
        let x = &self.fns[f as usize];
        self.short != 0
            && x.body != 0
            && x.np == 0
            && x.opaques == 0
            && !x.cabi
            && f >= self.base.fns
            && f < *self.dfn0
            && f != *self.main
            && x.inl & (crate::inline::NEVER | crate::inline::OUT) == 0
            && self.tok(x.body) >> 6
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
    fn dep_fn(&self, f: u32) -> CodeRef {
        let x = &self.fns[f as usize];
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
        let f = if x.body == 0 && x.import & attr::OWN != 0 {
            if x.cabi && f >= self.base.fns && self.target.arch == crate::target::Arch::Wasm32 {
                crate::wasm::same_types(self, f, x.import & !attr::OWN);
            }
            x.import & !attr::OWN
        } else {
            f
        };
        if f >= self.base.fns && f < *self.dfn0 && !self.is_short(f) || self.fns[f as usize].body == 0 {
            CodeRef::of_fn(f)
        } else {
            self.instance_code(f, t::UNIT, 0)
        }
    }
    /// There is something to do on the way of a panic.
    #[cold]
    pub fn ask_unwind(&self) {
        if self.unwind_fns[crate::unwind::part::PERSONALITY].load(Relaxed) != NONE {
            return;
        }
        for i in 0..self.unwind_fns.len() {
            let f = self.lang[La::UNWSTART as usize + i];
            if f != 0 {
                self.unwind_fns[i].store(self.instance(f, t::UNIT, 0), Relaxed);
            }
        }
    }
    pub fn str_obj(&self, sym: u32) -> (u32, u32) {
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
                own: NONE,
                var: false,
                val: false,
            })
        });
        (o, self.ob(o as usize).bytes.len() as u32)
    }
}
