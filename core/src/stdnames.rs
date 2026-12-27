//! What the compiler must know of the names in the library: which are lang items, and which lead to values that need
//! drop.
use crate::{
    glob::{self, *},
    impls::adt_no,
    prelude_of,
};

/// Finds what the compiler must know of core.
pub fn lang_items(g: &G) {
    prelude_of(g, "2021");
    for i in g.own_fns() {
        let f = g.fns.at(i);
        if f.intr != 0 {
            continue;
        }
        f.intr = match (g.name(g.modules[f.module as usize].name), g.name(f.name)) {
            // Of core, whose bodies ask a constant for it.
            ("mem", "size_of") if f.self_ty == Ty::NONE => intr::SIZE,
            ("mem", "align_of") if f.self_ty == Ty::NONE => intr::ALIGN,
            ("mem", "needs_drop") if f.self_ty == Ty::NONE => intr::NEEDS_DROP,
            // `new_unchecked` is none of them, for its check. No types are known here yet.
            ("non_null" | "unique", n) => match n {
                "as_ptr" | "cast" | "from_ref" | "from_mut" | "from" | "from_non_null" => intr::WORD,
                // that of `NonNull<[T]>` has two words
                "as_non_null_ptr" if g.name(g.modules[f.module as usize].name) == "unique" => intr::WORD,
                "as_ref" | "as_mut" => intr::WORDAT,
                "add" | "offset" => intr::WORDADD,
                "eq" => intr::WORDEQ,
                _ => 0,
            },
            ("atomic", "load") => intr::OLOAD,
            ("atomic", "store") => intr::OSTORE,
            ("atomic", "compare_exchange" | "compare_exchange_weak") => intr::OCAS,
            ("atomic", "update" | "try_update" | "fetch_update") => intr::OUPDATE,
            ("atomic", "fence" | "compiler_fence") => intr::OFENCE,
            ("intrinsics_", "attempt") => intr::TRY,
            ("panicking", "panic_fmt") => intr::PANICF,
            ("ptr", "drop_glue") if f.self_ty == Ty::NONE => intr::DROP,
            ("intrinsics_", "stop") => intr::HALT,
            ("intrinsics_", "nowhere") => intr::NOWHERE,
            ("intrinsics_", "aggregate_raw_ptr") => intr::PAIR,
            ("intrinsics_", "ptr_metadata") => intr::META,
            ("intrinsics_", "locate") => intr::LOCATE,
            ("intrinsics_", "caller_location") | ("location", "caller") => intr::CALLER,
            ("intrinsics" | "intrinsics_", _) if f.self_ty == Ty::NONE => intr::OTHER,
            ("simd_", n) if f.self_ty == Ty::NONE && n.starts_with("simd_") => intr::OTHER,
            _ => 0,
        };
    }
    let l = g.lang.get_mut();
    // Fns, by name.
    for i in g.own_fns() {
        let f = &g.fns[i];
        if matches!(g.name(g.modules[f.module as usize].name), "imp" | "pers_") {
            if let Some(k) = g
                .name(f.name)
                .strip_prefix("__")
                .and_then(|n| LANGS.iter().position(|x| *x == n))
            {
                l[k] = i.bits();
            }
        }
    }
    for i in (0..g.traits.len()).map(TraitId::new) {
        let t = &g.traits[i];
        if let Some(lang) = t.lang.get() {
            l[lang as usize] = i.bits();
        }
    }
    for i in (0..g.adts.len()).map(AdtId::new) {
        let t = &g.adts[i];
        if let Some(lang) = t.lang.get() {
            l[lang as usize] = i.bits();
        }
    }
    // Core has no attribute for these.
    let at = |m: u32, n: &str, ns| g.syms.find(n).map_or(Def::NONE, |s| g.lookup(m, s, ns));
    for (la, m, n) in BY_PATH {
        if l[la as usize] != 0 {
            continue;
        }
        let m = at(g.core.0, m, 0);
        let x = if dk(m) == d::MOD {
            at(di(m) as u32, n, 0)
        } else {
            Def::NONE
        };
        l[la as usize] = match dk(x) {
            d::TRAIT => di(x) as u32,
            d::TYPE => adt_no(g, x.ty()).map_or(0, AdtId::bits),
            _ => 0,
        };
    }
}

/// What the compiler must know and rustc finds by other means: module and name.
const BY_PATH: [(La, &str, &str); 12] = [
    (La::NON_NULL, "ptr", "NonNull"),
    (La::DISPLAY, "fmt", "Display"),
    (La::LOWER_HEX, "fmt", "LowerHex"),
    (La::UPPER_HEX, "fmt", "UpperHex"),
    (La::OCTAL, "fmt", "Octal"),
    (La::BINARY, "fmt", "Binary"),
    (La::LOWER_EXP, "fmt", "LowerExp"),
    (La::UPPER_EXP, "fmt", "UpperExp"),
    (La::POINTER, "fmt", "Pointer"),
    (La::FORMATTER, "fmt", "Formatter"),
    (La::FMT_ERROR, "fmt", "Error"),
    (La::NON_ZERO, "num", "NonZero"),
];

/// Marks the names of core through which one gets at types that need drop: of these, and of fns and constants that have
/// such a type somewhere in their own. Methods of these types and of traits for them are not among them, as one must
/// have a value or the name first. Others that give one, as `to_vec` and the `to_owned` of `str`, which is called
/// without a look at that of the trait, are often names of other methods too: these get `gives`, and count when one is
/// called, see `Fx::leads`. A type with only a private pointer to one, as `Context` to a `Waker`, is not one: what its
/// methods return is what counts.
pub fn names_that_drop(g: &'static G) {
    // The real std: all its crates at once.
    let std = g.all_of_std();
    let show = std::env::var("DERUST_DROPS").is_ok();
    let drops = Drops::find(g, std);
    drops.mark_names(show);
    // Marks that core got when it was made: std has a finer rule.
    if std {
        for s in 0..g.syms.count() {
            g.unmark(s as u32, glob::DROPS);
        }
        g.inner_last();
    }
    // The macros that make one, what drops any type, also `dyn`, and the trait whose associated type may be one without
    // a call of its methods.
    let always = ["vec", "format", "drop_in_place", "ToOwned"].map(|n| g.syms.find(n));
    let always: Vec<u32> = always.into_iter().flatten().collect();
    for n in &always {
        mark_drops(g, *n, "", show);
    }
    if std {
        drops.by_module(always, show);
    }
}

fn mark_drops(g: &G, name: u32, what: &str, show: bool) {
    if show {
        eprintln!("{what} {}", g.name(name));
    }
    g.mark(name, glob::DROPS);
}

/// Which types need drop, as far as names lead to them.
struct Drops {
    g: &'static G,
    /// By struct or enum: a value has one of a type parameter in it.
    carry: Vec<bool>,
    /// By struct or enum: it needs drop, or gives values that do.
    own: Vec<bool>,
    /// By associated type of a trait: in some impl it is such a type.
    items: Vec<bool>,
}

impl Drops {
    fn find(g: &'static G, std: bool) -> Drops {
        let mut x = Drops {
            g,
            carry: vec![false; g.adts.len()],
            own: vec![false; g.adts.len()],
            items: vec![false; g.atys.len()],
        };
        while x.more_carry() {}

        for a in g.noisy.lock().unwrap().iter() {
            x.own[a.row()] = true;
        }
        if std {
            for i in 0..g.adts.len() {
                x.own[i] = g.adts[AdtId::new(i)].drop.is_some();
            }
            for i in 0..g.atys.len() {
                x.items[i] = g.opaque(ATyId::new(i));
            }
        }
        let the_box = g.lang[La::BOX as usize] as usize;
        if the_box != 0 {
            x.own[the_box] = true;
        }
        while x.more_types() | x.more_items(std) {}
        x
    }

    /// Finds more for `carry`, if there are.
    fn more_carry(&mut self) -> bool {
        let g = self.g;
        let mut more = false;
        for i in 0..g.adts.len() {
            let a = &g.adts[AdtId::new(i)];
            let mut fields = g.fields.slice(a.f0 as usize, a.nf as usize).iter();
            if !self.carry[i] && a.state == FieldsAre::Read && fields.any(|f| self.carries(f.ty)) {
                self.carry[i] = true;
                more = true;
            }
        }
        more
    }

    /// Finds more structs and enums, by their fields.
    fn more_types(&mut self) -> bool {
        let g = self.g;
        let mut more = false;
        for i in 0..g.adts.len() {
            let a = &g.adts[AdtId::new(i)];
            if self.own[i] || a.state != FieldsAre::Read || a.name == 0 {
                continue;
            }
            let leads = |f: &Field| {
                if g.open(f.vis & !glob::LEAK) {
                    self.within(f.ty)
                } else {
                    self.keeps(f.ty)
                }
            };
            if g.fields.slice(a.f0 as usize, a.nf as usize).iter().any(leads) {
                self.own[i] = true;
                more = true;
            }
        }
        more
    }

    /// Finds more associated types, by impls.
    fn more_items(&mut self, std: bool) -> bool {
        let g = self.g;
        let mut more = false;
        for im in g.timpls.slice(TImplId::at(0), g.timpls.len()) {
            let t = &g.traits[im.tr];
            if im.neg || t.nt == 0 || g.trargs(im.tr, &im.args).iter().any(|t| self.within(*t)) {
                continue;
            }
            // Each is a type + 1, or 0.
            let given = g.iitems.slice((im.items + t.nf + t.nc) as usize, t.nt as usize);
            for (k, given) in given.iter().enumerate() {
                let i = t.t0.row() + k;
                if given.is_none() || self.items[i] || !self.within(given.ty()) {
                    continue;
                }
                // One that gives such values, as an iterator of them, is as if it had them: else each `next` would be a
                // fn that does.
                let me = g.trargs(im.tr, &im.args)[0];
                match g.tys[me.base()] {
                    Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if std && mods(me) == 0 => {
                        more |= !self.own[a.row()];
                        self.own[a.row()] = true;
                    }
                    _ => {
                        self.items[i] = true;
                        more = true;
                    }
                }
            }
        }
        more
    }

    /// Is a type that needs drop anywhere in `t`, also behind a pointer?
    fn within(&self, t: Ty) -> bool {
        if t == Ty::NONE {
            return false;
        }
        let t = if mods(t) != 0 { t.base() } else { t };
        if t.is_prim() {
            return false;
        }
        let any = |s: u32, n: u32| self.g.tylist.slice(s as usize, n as usize).iter().any(|t| self.within(*t));
        match self.g.tys[t] {
            Tk::Struct(a) | Tk::Enum(a) => self.own[a.row()],
            Tk::App(a, s, n) => self.own[a.row()] || any(s, n),
            Tk::Tuple(s, n) => any(s, n),
            Tk::Proj(i, e) => self.items[i.row()] || self.within(e),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => self.within(e),
            _ => false,
        }
    }

    /// Does a value of type `t` have a value of a parameter in it?
    fn carries(&self, t: Ty) -> bool {
        if t == Ty::NONE || mods(t) != 0 || t.is_prim() {
            return false;
        }
        let any = |s: u32, n: u32| self.g.tylist.slice(s as usize, n as usize).iter().any(|t| self.carries(*t));
        match self.g.tys[t] {
            Tk::App(a, s, n) => self.carry[a.row()] && any(s, n),
            Tk::Tuple(s, n) => any(s, n),
            Tk::Array(e, _) | Tk::Slice(e) => self.carries(e),
            Tk::Param(_) | Tk::Proj(..) | Tk::Dyn(..) => true,
            _ => false,
        }
    }

    /// Does one of type `t`, that of a private field, have one that needs drop in it, not only behind a pointer?
    fn keeps(&self, t: Ty) -> bool {
        if t == Ty::NONE || mods(t) != 0 || t.is_prim() {
            return false;
        }
        let any = |s: u32, n: u32| self.g.tylist.slice(s as usize, n as usize).iter().any(|t| self.keeps(*t));
        match self.g.tys[t] {
            Tk::Struct(a) | Tk::Enum(a) => self.own[a.row()],
            Tk::App(a, s, n) => self.own[a.row()] || self.carry[a.row()] && any(s, n),
            Tk::Tuple(s, n) => any(s, n),
            Tk::Array(e, _) | Tk::Slice(e) => self.keeps(e),
            Tk::Proj(..) | Tk::Dyn(..) => self.within(t),
            _ => false,
        }
    }

    /// Marks types, constants and fns, and gives methods and fns `gives`.
    fn mark_names(&self, show: bool) {
        let g = self.g;
        let in_block = |m: u32| g.modules[m as usize].block;
        for i in 0..g.adts.len() {
            let a = &g.adts[AdtId::new(i)];
            if self.own[i] && g.open(a.vis & !glob::LEAK) && !in_block(a.module) {
                mark_drops(g, a.name, "type", show);
            }
        }
        // Nobody gets at one that core keeps to itself; and those have plain names, as `T` or `text`.
        let hidden = |m: u32, n: u32| {
            let e = g.names.get(m, n);
            e.val.is_some() && !g.open(e.vvis)
        };
        for i in 0..g.consts.len() {
            let c = &g.consts[ConstId::new(i)];
            if self.within(c.ty) && !(c.self_ty == Ty::NONE && hidden(c.module, c.name)) {
                mark_drops(g, c.name, "const", show);
            }
        }
        for i in 0..g.fns.len() {
            let f = &g.fns[FnId::new(i)];
            if self.within(f.self_ty) || in_block(f.module) {
                continue;
            }
            // One that takes such a value may be how the type of `x.into()` is known.
            let params = g.tylist.slice(f.params as usize, f.nparams as usize);
            if !self.within(f.ret) && !params.iter().any(|t| self.keeps(*t)) {
                continue;
            }
            g.fns.at(FnId::new(i)).gives = true;
            let method = !f.home.is_own() || f.self_ty != Ty::NONE;
            if method && show {
                eprintln!("method {}", g.name(f.name));
            }
            if !method && !hidden(f.module, f.name) {
                mark_drops(g, f.name, "fn", show);
            }
        }
    }

    /// In std such names are many, as `read`, `Entry` and `Error`. But for most of them one has to name a module that
    /// has them too. So this finds the names of these modules, for `Old::leads`: pairs of a name and that of such a
    /// module. `always`: names that count by themselves.
    fn by_module(&self, mut always: Vec<u32>, show: bool) {
        let g = self.g;
        let leads = |x: Def, vis: u32| {
            x.is_some()
                && g.open(vis)
                && match dk(x) {
                    d::TYPE => self.within(x.ty()),
                    d::ALIAS => self.within(g.aliases[AliasId::of(x)].ty),
                    d::FN => g.fns[FnId::of(x)].gives,
                    d::CONST => self.within(g.consts[ConstId::of(x)].ty),
                    _ => false,
                }
        };
        // By module: one gets at what it has without naming it. That is so for roots and preludes.
        let mut open = vec![false; g.modules.len()];
        for c in g.crates.iter() {
            if matches!(c.name.as_str(), "core" | "alloc" | "std") {
                open[c.root as usize] = true;
            }
        }
        for m in g.prels.iter().chain(g.prelc.iter()) {
            if *m != NONE {
                open[*m as usize] = true;
            }
        }
        // The names that lead to such a type, each with a module that has it; and by module how it is called.
        let (mut found, mut called) = (vec![], vec![vec![]; g.modules.len()]);
        let n = g.syms.count() as u32;
        g.names.each(|e| {
            let (Some(m), s) = (e.owner().as_module(), e.sym()) else {
                return;
            };
            if s >= n || m as usize >= g.modules.len() {
                return;
            }
            if dk(e.ty) == d::MOD && g.open(e.tvis) && !g.crates.iter().any(|c| c.root as usize == di(e.ty)) {
                called[di(e.ty)].push(s);
            }
            if leads(e.ty, e.tvis) || leads(e.val, e.vvis) {
                found.push((s, m));
            }
        });
        // By module: those that have all that it has, by `use it::*`.
        let mut ups = vec![vec![]; g.modules.len()];
        for m in 0..g.modules.len() {
            let mut x = g.modules[m].globs;
            while x != 0 {
                let y = g.globs[x as usize - 1];
                if dk(y.target) == d::MOD {
                    ups[di(y.target)].push(m);
                }
                x = y.next;
            }
        }

        let mut out: Vec<(u32, u32)> = vec![];
        for (s, m) in found {
            // All modules that have it.
            let mut all = vec![m as usize];
            let mut i = 0;
            while i < all.len() {
                for u in &ups[all[i]] {
                    if !all.contains(u) {
                        all.push(*u);
                    }
                }
                i += 1;
            }
            let anywhere = all.iter().any(|m| open[*m]);
            if anywhere {
                always.push(s);
            }
            // Else it is in no module that others can name.
            if anywhere || all.iter().any(|m| !called[*m].is_empty()) {
                g.mark(s, glob::DROPS);
            }
            for m in all {
                out.extend(called[m].iter().map(|c| (s, *c)));
            }
        }
        always.sort_unstable();
        out.sort_unstable();
        out.dedup();
        out.retain(|x| always.binary_search(&x.0).is_err());
        if show {
            for x in &out {
                eprintln!("{} in {}", g.name(x.0), g.name(x.1));
            }
            for s in &always {
                eprintln!("always {}", g.name(*s));
            }
        }
        g.old.get_mut().leads = out;
    }
}

/// The preludes of the real std are globs of globs, and each name that a program does not define goes through them:
/// puts all they have into themselves.
pub fn flat_preludes(g: &'static G) {
    let n = g.modules.len();
    for p in *g.prels {
        let mut from = vec![p];
        let mut i = 0;
        while i < from.len() {
            let mut x = g.modules[from[i] as usize].globs;
            while x != 0 {
                let y = g.globs[x as usize - 1];
                if dk(y.target) == d::MOD {
                    let m = di(y.target) as u32;
                    if !from.contains(&m) {
                        from.push(m);
                    }
                } else {
                    return;
                }
                x = y.next;
            }
            i += 1;
        }
        let mut l = vec![];
        g.names.each(|e| {
            if e.owner()
                .as_module()
                .is_some_and(|m| (m as usize) < n && from[1..].contains(&m))
            {
                l.push(e.sym());
            }
        });
        l.sort_unstable();
        l.dedup();
        g.names.get_mut().reserve(l.len());
        for s in l {
            for ns in 0..2 {
                let x = g.lookup(p, s, ns);
                if x.is_some() {
                    g.names.set(p, s, ns, x);
                }
            }
        }
        g.modules.at(p as usize).globs = 0;
    }
}
