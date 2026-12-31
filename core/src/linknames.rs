//! What the linker calls fns and statics: the names that attributes give them, what is connected with them in a
//! program, and what sections with a name mean for it. `attr::symbol` reads the attributes.
use crate::{glob::*, lex::*};
use std::sync::atomic::Ordering::*;

/// In `G::exports`, in place of a name: the static is the global allocator.
pub const ALLOCATOR: u32 = u32::MAX - 1;
/// For `G::firsts`. From here on: the fns in the static are called before `main`, with its rank.
pub const FIRST: u32 = 255 << 24;
/// The static is in a section, with the literal of its name.
pub const SECTION: u32 = 1 << 30;
/// It is one from outside, whose address is a bound of a section.
pub const BOUND: u32 = 1 << 29;
/// In `Konst::val` of such a static.
pub const AT_BOUND: i64 = 2;
/// The same of `#[panic_handler]`.
pub const HANDLER: u32 = u32::MAX - 2;
/// And of `#[alloc_error_handler]`.
pub const OOM_HANDLER: u32 = u32::MAX - 3;
/// The name of such a fn, by which nobody can call it.
const OOM: &str = "#[alloc_error_handler]";
/// Is a static in section `v` a list of fns that the loader calls before `main`? Which come first: `.init_array.100` is
/// before `.init_array.200` and that before `.init_array`.
pub fn early(g: &G, v: &[u8]) -> Option<u32> {
    match g.target.os {
        "macos" => {
            let mut l = v.split(|c| *c == b',').skip(1).map(|x| x.trim_ascii());
            (l.next() == Some(b"__mod_init_func") && l.next().is_none_or(|x| x == b"mod_init_funcs")).then_some(1 << 16)
        }
        "linux" | "freebsd" => {
            let n = v.strip_prefix(b".init_array")?;
            if n.is_empty() {
                return Some(1 << 16);
            }
            std::str::from_utf8(n.strip_prefix(b".")?)
                .ok()?
                .parse::<u16>()
                .ok()
                .map(|n| n as u32)
        }
        _ => None,
    }
}
/// `__start_NAME` and `__stop_NAME`, on macOS `section$start$SEGMENT$NAME` and `section$end$..`: the name of the
/// section, as `section_name` has it, and is it the end?
pub fn bound(g: &G, n: &str) -> Option<(String, bool)> {
    match g.target.os {
        "macos" => {
            let (end, n) = n.trim_start_matches('\x01').strip_prefix("section$")?.split_once('$')?;
            Some((
                n.replacen('$', ",", 1),
                match end {
                    "start" => false,
                    "end" => true,
                    _ => return None,
                },
            ))
        }
        "linux" | "freebsd" => {
            if let Some(n) = n.strip_prefix("__start_") {
                Some((n.into(), false))
            } else {
                Some((n.strip_prefix("__stop_")?.into(), true))
            }
        }
        _ => None,
    }
}
/// The name in the `link_section` whose literal is `v`, without what else is said of it there.
pub fn section_name(g: &G, v: u32) -> String {
    let b = str_bytes(g.lit(v), 0);
    let n = String::from_utf8_lossy(&b);
    if g.target.os == "macos" {
        n.split(',').take(2).map(|x| x.trim()).collect::<Vec<_>>().join(",")
    } else {
        n.into_owned()
    }
}
/// What `G::firsts` has of the static in the section with the literal `v`, in place of a name in `G::exports`.
#[cold]
pub fn early_rank(g: &G, v: u32) -> u32 {
    early(g, &str_bytes(g.lit(v), 0)).map_or(SECTION | v, |r| FIRST | r)
}
/// `n` is what the linker calls the item with its name at `tok`; `lit` as in `G::exports`. With `#[no_mangle]` it is
/// the name of the item itself, and not every linker takes other letters.
#[inline]
fn own_name_is_ascii(n: &str, lit: u32, tok: u32) {
    if lit == NONE && !n.is_ascii() {
        fail(tok, "`#[no_mangle]` requires ASCII identifier");
    }
}
/// The fns that an `extern` block calls `llvm.*` are the compiler's own: nothing for the linker, and an error or a trap
/// where one is called that we do not know. This one, the fn after `b` with the name `n`?
pub fn llvm(g: &G, (f, n): (LinkedBits, u32), b: u32) -> bool {
    if f.as_static().is_some() || n >= OOM_HANDLER || !str_bytes(g.lit(n), 0).starts_with(b"llvm.") {
        return false;
    }
    let x = g.fns.at(FnId::at(b + f.bits()));
    if x.has_body() {
        return false;
    }
    g.needs(x.sig, Feature::LinkLlvmIntrinsics);
    (x.intr, x.cabi, x.code) = (intr::OTHER, false, FnCode::Llvm(n).into());
    true
}
/// See `G::connected`.
type Connected = std::collections::HashMap<LinkedBits, External, Bh>;
impl G {
    /// The constants `a`, which came first, and `b` are both `#[global_allocator]`.
    #[cold]
    fn two_allocators(&self, a: ConstId, b: ConstId) -> ! {
        let name = |c: ConstId| {
            let root = self.crate_of(self.consts[c].module);
            if root == self.root.peek() {
                None
            } else {
                self.crates.iter().find(|x| x.root == root).map(|x| &x.name[..])
            }
        };
        let m = match (name(a), name(b)) {
            (None, None) => "cannot define multiple global allocators".into(),
            (Some(x), None) | (None, Some(x)) => {
                format!("the `#[global_allocator]` in this crate conflicts with global allocator in: {x}")
            }
            (Some(x), Some(y)) => format!("the `#[global_allocator]` in {x} conflicts with global allocator in: {y}"),
        };
        fail(self.consts[if name(b).is_none() { b } else { a }].tok - 1, m)
    }
    /// What the linker calls a fn from outside.
    pub fn link_name(&self, f: &Func) -> &str {
        self.external_name(f.name, f.code.get().external())
    }
    pub fn link_name_of(&self, c: &Konst) -> &str {
        self.external_name(c.name, c.import.get().unwrap_or(External::Declared))
    }
    fn external_name(&self, name: u32, x: External) -> &str {
        match x {
            External::Named(lit) => self.linked(name, lit),
            _ => self.name(name),
        }
    }
    /// May the target have instructions for a call of the intrinsic `f`, which has a body for when it has none? See
    /// `SIMDC`.
    #[cold]
    pub fn in_vectors(&self, f: &Func) -> bool {
        f.intr == intr::OTHER && self.name(f.name).starts_with("simd_")
    }
    /// LLVM's name of a fn that `llvm` found.
    pub fn llvm_name(&self, f: &Func) -> Option<&str> {
        match f.code.get() {
            FnCode::Llvm(lit) if f.intr == intr::OTHER => Some(self.linked(f.name, lit)),
            _ => None,
        }
    }
    fn linked(&self, name: u32, lit: u32) -> &str {
        if lit == NONE {
            return self.name(name);
        }
        if lit == HANDLER {
            return "panic_impl";
        }
        if lit == OOM_HANDLER {
            return OOM;
        }
        debug_assert!(lit != ALLOCATOR, "the allocator has no name for the linker");
        let b = str_bytes(self.lit(lit), 0);
        // `\x01` says that nothing may be put in front, as we do with `_` on macOS.
        let as_it_stands: &[u8] = if self.target.os == "macos" { b"\x01_" } else { b"\x01" };
        Box::leak(
            String::from_utf8_lossy(b.strip_prefix(as_it_stands).unwrap_or(&b))
                .into_owned()
                .into_boxed_str(),
        )
    }
    /// The fns that can be called from outside: `main` and, of a wasm program or one with static libraries, those with
    /// a name for the linker.
    pub fn roots(&self) -> Vec<FnId> {
        let mut l = self.exported();
        l.extend(self.main.peek());
        l
    }
    pub fn exported(&self) -> Vec<FnId> {
        if self.target.arch != crate::target::Arch::Wasm32 && !self.has_static.peek() {
            return vec![];
        }
        // Not what the crates of the library call each other by.
        let std = self.names.get(ModId::TOP, crate::lex::s::STD).ty;
        let std = if dk(std) == d::MOD { ModId::of(std) } else { ModId::TOP };
        let rt = |f: FnId| {
            f < self.base.fns && (self.in_core(self.fns[f].module) || self.crate_of(self.fns[f].module) <= std)
        };
        self.exports
            .lock()
            .unwrap()
            .iter()
            .filter_map(|x| x.0.as_fn())
            .filter(|f| self.fns[*f].has_body() && !rt(*f))
            .collect()
    }
    /// Fns and statics of other crates with a name for the linker.
    pub fn far_exports(&self) -> Vec<LinkedBits> {
        self.exports
            .lock()
            .unwrap()
            .iter()
            .filter(|x| x.1 != ALLOCATOR)
            .map(|x| x.0)
            .filter(|x| match x.get() {
                Linked::Static(c) => c < self.base.consts && self.consts[c].import.is_none(),
                Linked::Fn(f) => f < self.base.fns && self.fns[f].has_body() && !self.in_core(self.fns[f].module),
            })
            .collect()
    }
    /// The name of exported fn `f`.
    pub fn export_name(&self, f: FnId) -> &str {
        let l = self.exports.lock().unwrap();
        let n = l.iter().find(|x| x.0 == f.into()).unwrap().1;
        self.linked(self.fns[f].name, n)
    }
    /// The fn with `#[alloc_error_handler]`: that of the program, else that of std.
    pub fn oom_handler(&self) -> Option<FnId> {
        let exports = self.exports.lock().unwrap();
        let all = exports.iter().filter(|x| x.1 == OOM_HANDLER).filter_map(|x| x.0.as_fn());
        all.max()
    }
    /// The fn called `n` for the linker.
    pub fn symbol_fn(&self, n: &str) -> Option<FnId> {
        self.exports
            .lock()
            .unwrap()
            .iter()
            .filter_map(|x| Some((x.0.as_fn()?, x.1)))
            .find(|(f, lit)| self.fns[*f].has_body() && self.linked(self.fns[*f].name, *lit) == n)
            .map(|x| x.0)
    }
    /// What the linker calls something in `G::exports`.
    pub fn exported_name(&self, f: LinkedBits) -> &str {
        let l = self.exports.lock().unwrap();
        let n = l.iter().find(|x| x.0 == f && x.1 != ALLOCATOR).unwrap().1;
        self.linked(self.name_of_linked(f), n)
    }
    fn name_of_linked(&self, x: LinkedBits) -> u32 {
        match x.get() {
            Linked::Fn(f) => self.fns[f].name,
            Linked::Static(c) => self.consts[c].name,
        }
    }
    /// For the image of the real std: how many fns and constants there are, then the fns that are only declared but
    /// among `names`, each with its `import`. Nothing if one is a static that is not connected. And of `exports` all
    /// with one of these names.
    fn declared(
        &self,
        exports: &[(LinkedBits, u32)],
        names: &std::collections::HashMap<&str, LinkedBits, Bh>,
        lits: &std::collections::HashMap<LinkedBits, External, Bh>,
    ) -> [Vec<(u32, u32)>; 2] {
        // What std has for alloc, see `connect`.
        let mut asked = std::collections::HashSet::from(["__rdl_alloc", "__rdl_alloc_error_handler", OOM]);
        let mut l = vec![(self.fns.len() as u32, self.consts.len() as u32)];
        for i in self.all(&self.fns) {
            let x = &self.fns[i];
            if x.has_body() || !x.home.is_own() {
                continue;
            }
            let import = lits.get(&i.into()).copied().unwrap_or(x.code.get().external());
            let n = self.external_name(x.name, import);
            if names.contains_key(n)
                || matches!(
                    n,
                    "__rust_alloc_error_handler"
                        | "__rust_no_alloc_shim_is_unstable_v2"
                        | "__rust_alloc"
                        | "__rust_dealloc"
                        | "__rust_realloc"
                        | "__rust_alloc_zeroed"
                )
            {
                l.push((i.bits(), import.bits()));
                asked.insert(n);
            }
        }
        if !self.joined()
            && self
                .all(&self.consts)
                .any(|i| self.consts[i].import.is_some() && names.contains_key(self.link_name_of(&self.consts[i])))
        {
            return Default::default();
        }
        [
            l,
            exports
                .iter()
                .copied()
                .filter(|&(f, lit)| lit == ALLOCATOR || asked.contains(self.linked(self.name_of_linked(f), lit)))
                .map(|(f, lit)| (f.bits(), lit))
                .collect(),
        ]
    }
    /// What `f`, which is only declared, is for this program.
    #[inline]
    fn import_of(&self, f: LinkedBits) -> External {
        let row = match f.get() {
            Linked::Fn(f) => self.fns[f].code.get().external(),
            Linked::Static(c) => self.consts[c].import.get().unwrap_or(External::Declared),
        };
        if self.win.no == 0 {
            row
        } else {
            self.connected.get(&f).copied().unwrap_or(row)
        }
    }
    /// The fn of this program that fn `f` is, which is only declared.
    #[inline]
    pub fn meant(&self, f: FnId) -> Option<FnId> {
        if self.win.no == 0 {
            return self.fns[f].code.same();
        }
        match self.import_of(f.into()) {
            External::Same(x) => x.as_fn(),
            _ => None,
        }
    }
    /// The static of this program that static `c` is, which is only declared.
    pub fn meant_static(&self, c: ConstId) -> Option<ConstId> {
        match self.import_of(c.into()) {
            External::Same(x) => x.as_static(),
            _ => None,
        }
    }
    /// Sets what `import_of` says. The rows are for all programs of a project, which may each define something else of
    /// that name.
    fn set_import(&self, here: &mut Connected, f: LinkedBits, import: External) {
        if self.win.no != 0 {
            here.insert(f, import);
        } else {
            match f.get() {
                Linked::Fn(f) => self.fns.at(f).code = FnCode::from(import).into(),
                Linked::Static(c) => self.consts.at(c).import = import.into(),
            }
        }
    }
    /// A fn that alloc declares and the compiler makes.
    fn set_galloc(&self, f: FnId, code: FnCode) {
        // In a project the library's rows say so since `project::settle`.
        if self.fns[f].code.get() != code {
            debug_assert!(self.win.no == 0 || f >= self.base.fns);
            self.fns.at(f).code = code.into();
        }
    }
    /// Is this std for wasm, all of whose declarations are connected in the image: it has its libc, which is always the
    /// same?
    fn joined(&self) -> bool {
        self.all_of_std() && self.target.arch == crate::target::Arch::Wasm32
    }
    /// Is there more than lifetimes in the generics that begin at `p`, if that is not 0?
    #[cold]
    fn takes_types(&self, mut p: u32) -> bool {
        if p == 0 {
            return false;
        }
        loop {
            p += 1;
            while self.tok(p) == k::HASH {
                p += 2 + self.tok(p + 1).payload();
            }
            if self.tok(p).kind() != k::LIFE {
                return self.tok(p) != k::GT;
            }
            while !matches!(self.tok(p), k::COMMA | k::GT) {
                p += 1;
            }
            if self.tok(p) == k::GT {
                return false;
            }
        }
    }
    /// The fns and statics of this crate that are only declared: only such may be connected.
    pub fn own_declared(&self) -> [Vec<u32>; 2] {
        self.declared_from(self.base.fns, self.base.consts.bits())
    }
    /// Those of all crates of the library, for `project::settle`.
    pub fn all_declared(&self) -> [Vec<u32>; 2] {
        self.declared_from(FnId::at(0), 0)
    }
    fn declared_from(&self, fns: FnId, consts: u32) -> [Vec<u32>; 2] {
        let fns = fns.run((self.fns.len() - fns.row()) as u32);
        let consts = consts..self.consts.len() as u32;
        [
            fns.filter(|f| !self.fns[*f].has_body() && self.fns[*f].home.is_own())
                .map(FnId::bits)
                .collect(),
            consts.filter(|c| self.consts[ConstId::at(*c)].import.is_some()).collect(),
        ]
    }
    /// Those of all crates; in a project a library connects only its own, as others are for a program to connect.
    fn declared_in(&self, which: usize) -> Vec<usize> {
        if self.win.no == 0 {
            return if which == 0 {
                (0..self.fns.len()).collect()
            } else {
                (0..self.consts.len()).collect()
            };
        }
        let mut l = vec![];
        if !self.only_lib {
            l.extend(self.ground_declared()[which].iter().map(|i| *i as usize));
            l.extend(self.left_below().flat_map(|x| &x.declared[which]).map(|i| *i as usize));
        }
        l.extend(self.own_declared()[which].iter().map(|i| *i as usize));
        l
    }
    /// Connects declarations in `extern` blocks with fns of this program that have a name for the linker.
    /// Returns whether there may be some.
    pub fn connect(&self) -> bool {
        let mut l = self.exports.lock().unwrap();
        // Each crate hears of its own.
        let generic = |x: &(LinkedBits, u32)| {
            x.0.as_fn().filter(|f| *f >= self.base.fns).filter(|f| {
                let f = &self.fns[*f];
                f.igt | f.gt != 0 && (self.takes_types(f.igt & !GC) || self.takes_types(f.gt & !GC))
            })
        };
        if let Some(f) = l.iter().find_map(generic) {
            let q = self.fns[f].sig;
            if self.own(q) {
                drop(l);
                fail(q - 1, "functions generic over types or consts must be mangled");
            }
            l.retain(|x| generic(x).is_none());
        }
        if l.is_empty() {
            return false;
        }
        // The images know which of their declarations somebody defines. That holds as long as the program defines
        // nothing with a name for the linker.
        let (ds, making) = (&self.old.decls, self.old.making);
        let lib = if making || crate::inside() {
            (0, 0)
        } else {
            ds.first().copied().unwrap_or((0, 0))
        };
        let known = lib.0 != 0
            && l.iter().all(|x| match x.0.get() {
                Linked::Fn(f) => f.bits() < lib.0,
                Linked::Static(c) => c.bits() < lib.1,
            });
        // Of what is connected in an image: as which it was declared.
        let mut lits: std::collections::HashMap<LinkedBits, External, Bh> = Default::default();
        if self.short != 0 {
            for f in l.iter().filter_map(|x| x.0.as_fn()) {
                if self.fns[f].inl & crate::inline::OUT == 0 {
                    self.fns.at(f).inl |= crate::inline::OUT;
                }
            }
        }
        let is_open = |x: &Func| !x.has_body() && x.home.is_own() && x.intr != intr::OTHER && x.gt & !GC == 0;
        let (fns, consts) = (self.declared_in(0), self.declared_in(1));
        // A program that declares nothing either: only the names that the library declares are looked up.
        let plain = known
            && !fns
                .iter()
                .copied()
                .filter(|i| *i >= lib.0 as usize)
                .map(FnId::new)
                .any(|f| Some(f) != self.start.peek() && is_open(&self.fns[f]))
            && !consts
                .iter()
                .copied()
                .filter(|i| *i >= lib.1 as usize)
                .any(|i| self.consts[ConstId::new(i)].import.is_some());
        let l = if plain { &self.old.named } else { &*l };
        let mut names = std::collections::HashMap::<&str, LinkedBits, Bh>::default();
        // While the library is made, that is the one that most programs get. The later one of them is made on the
        // other.
        let first = crate::inside()
            && (self.target.arch != crate::target::Arch::Wasm32
                || !self.crates.iter().any(|c| c.name == "panic_unwind" && c.tok < self.base.tok));
        let others: Vec<ModId> = self
            .crates
            .iter()
            .filter(|c| match c.name.as_str() {
                "panic_abort" => self.unwind || first,
                "panic_unwind" => !self.unwind,
                _ => false,
            })
            .map(|c| c.root)
            .collect();
        // Their symbols are weak: any other of the same name counts, and those of the first before those of the second.
        let weak = [crate::wasmlink::CRATE, "compiler_builtins"]
            .map(|n| self.crates.iter().find(|c| c.name == n).map(|c| c.root));
        let rank = |x: LinkedBits| {
            let (m, old) = match x.get() {
                Linked::Fn(f) => (self.fns[f].module, f < self.base.fns),
                Linked::Static(c) => (self.consts[c].module, c < self.base.consts),
            };
            if old {
                let r = Some(self.crate_of(m));
                weak.iter().position(|w| *w == r).map_or(0, |i| i + 1)
            } else {
                0
            }
        };
        for pass in 0..3 {
            if pass != 0 && weak[pass - 1].is_none() {
                continue;
            }
            for &(linked, lit) in l.iter() {
                if pass != rank(linked) {
                    continue;
                }
                if lit == ALLOCATOR {
                    let c = linked.expect_static();
                    let old = self.galloc.swap(c.bits(), Relaxed);
                    if old != 0 {
                        self.two_allocators(ConstId::at(old), c);
                    }
                    self.old.mask.fetch_or(crate::pre::GALLOC, Relaxed);
                    continue;
                }
                let Linked::Fn(f) = linked.get() else {
                    let c = linked.expect_static();
                    let x = &self.consts[c];
                    if let Some(import) = x.import.get() {
                        let named = External::named(lit);
                        if known {
                        } else if matches!(import, External::Same(_)) {
                            lits.insert(linked, named);
                        } else if import != named {
                            self.consts.at(c).import = named.into();
                        }
                        continue;
                    }
                    let n = self.linked(x.name, lit);
                    if pass != 0 {
                        names.entry(n).or_insert(linked);
                        continue;
                    }
                    own_name_is_ascii(n, lit, x.tok - 1);
                    if n == "main" && !self.feat(Feature::NoMain) || names.insert(n, linked).is_some() && !self.codeless
                    {
                        fail(x.tok - 1, format!("symbol `{n}` is already defined"));
                    }
                    continue;
                };
                let x = &self.fns[f];
                if !x.has_body() {
                    let named = External::named(lit);
                    match x.code.get() {
                        _ if known => {}
                        FnCode::Same(_) | FnCode::Intrinsic | FnCode::Llvm(_) => {
                            lits.insert(linked, named);
                        }
                        code if code != named.into() => self.fns.at(f).code = FnCode::from(named).into(),
                        _ => {}
                    }
                    continue;
                }
                if lit == OOM_HANDLER && f >= self.base.fns && !crate::inside() {
                    self.old.mask.fetch_or(crate::pre::GALLOC, Relaxed);
                }
                // The real std has two crates for that, with the same names.
                if f < self.base.fns && others.contains(&self.crate_of(x.module)) {
                    continue;
                }
                // The std that a `#![no_std]` crate does not have has one too.
                if lit >= OOM_HANDLER
                    && f < self.base.fns
                    && Some(self.crate_of(x.module)) == self.unseen.std
                    && l.iter().any(|y| y.1 == lit && y.0 != linked)
                {
                    continue;
                }
                let n = self.linked(x.name, lit);
                if pass != 0 {
                    names.entry(n).or_insert(linked);
                    continue;
                }
                own_name_is_ascii(n, lit, x.sig - 1);
                if n == "main" && !self.feat(Feature::NoMain)
                    || names.insert(n, linked).is_some() && (lit == HANDLER || !self.codeless)
                {
                    fail(
                        x.sig,
                        if lit == HANDLER {
                            format!("found duplicate lang item `{n}`")
                        } else {
                            format!("symbol `{n}` is already defined")
                        },
                    );
                }
            }
        }
        // The crates of the library find each other's symbols only in a program.
        // But its last one has the code of those below, whose signatures are known by now.
        let (nf, nc) = if !crate::inside() || self.joined() {
            (self.fns.len(), self.consts.len())
        } else if self.old.making {
            (self.base.fns.row(), self.base.consts.row())
        } else {
            return true;
        };
        if making {
            *self.old.found.lock().unwrap() = self.declared(l, &names, &lits);
        }
        let mut here = Connected::default();
        for (i, was) in if known { &ds[1..] } else { &[] }
            .iter()
            .map(|x| (x.0 as usize, Some(&x.1)))
            .chain(
                fns.iter()
                    .copied()
                    .filter(|i| *i < nf && (!known || *i >= lib.0 as usize))
                    .map(|i| (i, None)),
            )
        {
            let id = FnId::new(i);
            let x = &self.fns[id];
            if !is_open(x) {
                continue;
            }
            let own = x.code.get().external();
            let import = was
                .map(|x| External::of_bits(*x))
                .or_else(|| lits.get(&id.into()).copied())
                .unwrap_or(own);
            let n = self.external_name(x.name, import);
            // Alloc declares these. They are calls of the global allocator, or of std's fns with the C ABI.
            if self.galloc.load(Relaxed) != 0 || names.contains_key("__rdl_alloc") {
                if let Some(k) = ["__rust_alloc", "__rust_dealloc", "__rust_realloc", "__rust_alloc_zeroed"]
                    .iter()
                    .position(|x| *x == n)
                {
                    self.set_galloc(id, FnCode::Alloc(k as u32));
                    continue;
                }
            }
            // What rustc puts between alloc and std.
            if n == "__rust_alloc_error_handler" && names.contains_key(OOM) {
                self.set_galloc(id, FnCode::AllocFailed);
                continue;
            }
            let f = names.get(n).or_else(|| {
                if n == "__rust_alloc_error_handler" {
                    names.get("__rdl_alloc_error_handler")
                } else {
                    None
                }
            });
            if f.is_none() && n == "__rust_no_alloc_shim_is_unstable_v2" {
                self.set_galloc(id, FnCode::NoAlloc);
                continue;
            }
            let Some(&f) = f else {
                if own != import {
                    self.set_import(&mut here, id.into(), import);
                }
                continue;
            };
            let Some(f) = f.as_fn() else {
                crate::fail::unsupported(x.sig, "unsupported: this names a static of the program");
            };
            if self.fns[f].cabi != x.cabi {
                crate::fail::unsupported(x.sig, "unsupported: this names a fn of the program that has another ABI");
            }
            let (old, same) = (self.import_of(id.into()), External::Same(f.into()));
            self.set_import(&mut here, id.into(), same);
            // Its code is not there yet: `Walk::far` sees to that, but on wasm; and x86-64 calls what is C's through a
            // slot, which is another instruction, unless it was connected when the image was made. And what the image
            // has connected with something else names that.
            if old != same
                && i < self.base.fns.row()
                && (matches!(old, External::Same(_))
                    || f < self.base.fns
                        && match self.target.arch {
                            crate::target::Arch::Wasm32 => true,
                            crate::target::Arch::X64 => x.cabi,
                            _ => false,
                        })
            {
                self.old.mask.fetch_or(crate::pre::ALL, Relaxed);
            }
        }
        for i in consts.iter().copied().filter(|i| *i < nc && (!known || *i >= lib.1 as usize)) {
            let id = ConstId::new(i);
            let x = &self.consts[id];
            if x.import.is_none() {
                continue;
            }
            let Some(&f) = names.get(
                lits.get(&id.into())
                    .map_or_else(|| self.link_name_of(x), |l| self.external_name(x.name, *l)),
            ) else {
                continue;
            };
            let Some(c) = f.as_static() else {
                crate::fail::unsupported(x.tok - 1, "unsupported: this names a fn of the program");
            };
            if x.val.peek() == 1 {
                crate::fail::unsupported(x.tok - 1, "unsupported: `extern_weak` for a static of the program");
            }
            let (old, same) = (self.import_of(id.into()), External::Same(c.into()));
            self.set_import(&mut here, id.into(), same);
            if old != same && i < self.base.consts.row() {
                self.old.mask.fetch_or(crate::pre::ALL, Relaxed);
            }
        }
        if self.win.no != 0 {
            self.connected.tell(here);
        }
        true
    }
}
