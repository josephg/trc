//! Reads the files of the driver. Each line is a word that says what it is, then numbers: `D n HASH PATH` numbers an
//! item and `T n ..` a term for the rest of the file, and what follows speaks of these. A list is its length and its
//! members.
use crate::{asked::Asked, ItemNumber, World};
use derust_traits::{env::Envs, heads::Head, ids::*, items::*, term::*, terms::Terms};
use rustc_hash::FxHashSet;
use std::{fs, io, path::Path, str::SplitAsciiWhitespace};

/// Lifetimes that only the signature of a function binds have numbers from here on.
pub(crate) const FIRST_LATE: u32 = 1000;
/// In the upper half of a constant whose lower half is a number of `World::texts`.
const NO_NUMBER: u32 = u32::MAX;

/// What the numbers of a file stand for. 0 is nobody.
struct Numbered {
    items: Vec<ItemNumber>,
    terms: Vec<Term>,
}

/// What is left of a line.
pub struct Words<'a> {
    /// The whole line.
    pub line: &'a str,
    words: SplitAsciiWhitespace<'a>,
    numbered: &'a Numbered,
}

impl<'a> Words<'a> {
    pub fn next(&mut self) -> Option<&'a str> {
        self.words.next()
    }
    pub fn word(&mut self) -> &'a str {
        self.next().unwrap_or("")
    }
    pub fn number(&mut self) -> usize {
        self.word().parse().unwrap_or(0)
    }
    pub fn flag(&mut self) -> bool {
        self.word() == "1"
    }
    /// A word of one letter.
    pub fn letter(&mut self) -> char {
        self.word().chars().next().unwrap_or('?')
    }
    pub fn item(&mut self) -> ItemNumber {
        let i = self.number();
        self.numbered.items[i]
    }
    pub fn term(&mut self) -> Term {
        let i = self.number();
        self.numbered.terms[i]
    }
    pub fn maybe_term(&mut self) -> Option<Term> {
        match self.number() {
            0 => None,
            i => Some(self.numbered.terms[i]),
        }
    }
    pub fn item_at(&self, word: &str) -> ItemNumber {
        self.numbered.items[word.parse::<usize>().expect("the number of an item")]
    }
    pub fn term_at(&self, word: &str) -> Term {
        self.numbered.terms[word.parse::<usize>().expect("the number of a term")]
    }
    pub fn list<X>(&mut self, mut one: impl FnMut(&mut Self) -> X) -> Vec<X> {
        let len = self.number();
        (0..len).map(|_| one(self)).collect()
    }
    fn terms(&mut self) -> Vec<Term> {
        self.list(Self::term)
    }
    /// `a:b`.
    fn pair(&mut self) -> (&'a str, &'a str) {
        self.word().split_once(':').expect("two words with a colon")
    }
    /// An item and how many lifetimes it binds.
    fn item_and_lifetimes(&mut self) -> (ItemNumber, u16) {
        let (item, lifetimes) = self.pair();
        (self.item_at(item), lifetimes.parse().expect("a number of lifetimes"))
    }
    fn index(&mut self) -> u32 {
        self.number() as u32
    }
    fn mutability(&mut self) -> Mutability {
        if self.flag() {
            Mutability::Mut
        } else {
            Mutability::Not
        }
    }
    /// A letter for each parameter, and a point.
    fn params(&mut self) -> Box<[ParamKind]> {
        let letters = self.word().trim_end_matches('.');
        let kind = |letter| match letter {
            'r' => ParamKind::Lifetime,
            't' => ParamKind::Type,
            'c' => ParamKind::Const,
            _ => panic!("a parameter of the kind {letter}"),
        };
        letters.chars().map(kind).collect()
    }
    fn rest(&mut self) -> Vec<Term> {
        std::iter::from_fn(|| self.next())
            .collect::<Vec<_>>()
            .into_iter()
            .map(|w| self.term_at(w))
            .collect()
    }
}

impl World {
    /// The world of all files of a folder: std first, then the others by name.
    pub fn read_all(folder: &Path) -> io::Result<World> {
        let mut files = vec![];
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "world") {
                files.push(path);
            }
        }
        files.sort_by_key(|path| (!path.ends_with("std.world"), path.clone()));
        let mut world = World::new();
        for path in files {
            world.read_items(&path)?;
        }
        world.work_out_variances();
        Ok(world)
    }
    /// The world of one small program: std and itself.
    pub fn read_one(folder: &Path, name: &str) -> io::Result<World> {
        let mut world = World::new();
        for name in ["std", name] {
            let path = folder.join(format!("{name}.world"));
            if path.exists() {
                world.read_items(&path)?;
            }
        }
        world.work_out_variances();
        Ok(world)
    }
    fn read_items(&mut self, path: &Path) -> io::Result<()> {
        self.read(path, |_, _, _| {})
    }

    /// Reads one file. What it says about items goes into the world, all other lines to `other`, with their first word.
    pub fn read(&mut self, path: &Path, mut other: impl FnMut(&mut World, &str, &mut Words)) -> io::Result<()> {
        let text = fs::read_to_string(path)?;
        let mut numbered = Numbered { items: vec![ItemNumber(0)], terms: vec![self.terms.erased()] };
        for line in text.lines() {
            let mut words = line.split_ascii_whitespace();
            let what = words.next().unwrap_or("");
            let mut words = Words { line, words, numbered: &numbered };
            match what {
                "D" => {
                    words.next();
                    let hash = u128::from_str_radix(words.word(), 16).expect("the hash of an item");
                    let item = self.item(hash, words.next().unwrap_or("?"));
                    numbered.items.push(item);
                }
                "T" => {
                    words.next();
                    let term = self.term(&mut words);
                    numbered.terms.push(term);
                }
                "trait" => self.read_trait(&mut words),
                "assoc" => self.read_assoc(&mut words),
                "adt" => self.read_adt(&mut words),
                "impl" => self.read_impl(&mut words),
                "opaque" => self.read_opaque(&mut words),
                "fn" => self.read_function(&mut words),
                "cor" => self.read_coroutine(&mut words),
                // Which coroutine an `async` closure makes: nothing asks for it.
                "coc" => {}
                "env" => self.read_env(&mut words),
                "sees" => self.read_sees(path, &mut words),
                _ => other(self, what, &mut words),
            }
        }
        Ok(())
    }

    fn item(&mut self, hash: u128, path: &str) -> ItemNumber {
        if let Some(&there) = self.by_hash.get(&hash) {
            return there;
        }
        let new = ItemNumber(self.items.len() as u32);
        let krate = self.krate((hash >> 64) as u64);
        self.by_hash.insert(hash, new);
        self.items.push(crate::ItemInfo { hash, path: path.into(), krate });
        new
    }
    fn krate(&mut self, id: u64) -> CrateId {
        let next = CrateId(self.crates.len() as u32);
        *self.crates.entry(id).or_insert(next)
    }
    fn scheme(&self, written: Term) -> Scheme {
        Scheme { erased: Terms::new(&self.terms).erase(written), written }
    }
    /// Each once.
    fn schemes(&self, all: Vec<Term>) -> Vec<Scheme> {
        let mut seen = FxHashSet::default();
        all.into_iter().filter(|&t| seen.insert(t)).map(|t| self.scheme(t)).collect()
    }

    fn term(&mut self, w: &mut Words) -> Term {
        let kind = match w.word() {
            // lifetimes
            "re" => Kind::Erased,
            "rs" => Kind::Static,
            "rp" => Kind::Named(w.index()),
            "rl" => self.late_lifetime(w),
            "rv" => Kind::LifetimeVar(w.index()),
            "rb" => {
                let (depth, i) = w.pair();
                Kind::Bound(depth.parse().expect("a depth"), i.parse().expect("a place"))
            }
            // types
            "p" => {
                let name = w.word();
                let which = Primitive::ALL.into_iter().find(|p| p.name() == name).expect("a primitive type");
                return self.terms.primitive(which);
            }
            "adt" => Kind::Adt(AdtId(w.item().0)),
            "foreign" => Kind::Foreign(ForeignId(w.item().0)),
            "array" => Kind::Array,
            "slice" => Kind::Slice,
            "ptr" => Kind::Pointer(w.mutability()),
            "ref" => Kind::Ref(w.mutability()),
            "tup" => Kind::Tuple,
            "fnd" => Kind::Function(FnId(w.item().0)),
            "fnp" => self.fn_pointer(w.word()),
            "clo" => Kind::Closure(ClosureId(w.item().0)),
            "coc" => Kind::AsyncClosure(AsyncClosureId(w.item().0)),
            "cor" => Kind::Coroutine(CoroutineId(w.item().0)),
            "cow" => Kind::Witness(CoroutineId(w.item().0)),
            "dyn" => Kind::Dyn,
            "dt" => {
                let (id, lifetimes) = w.item_and_lifetimes();
                Kind::DynTrait(TraitId(id.0), lifetimes)
            }
            "dp" => {
                let (id, lifetimes) = w.item_and_lifetimes();
                Kind::DynAssoc(AssocId(id.0), lifetimes)
            }
            "da" => Kind::DynAuto(TraitId(w.item_and_lifetimes().0 .0)),
            "proj" | "cproj" => Kind::Assoc(AssocId(w.item().0)),
            "opq" => Kind::Opaque(OpaqueId(w.item().0)),
            "free" | "inh" => Kind::Alias(AliasId(w.item().0)),
            "PT" | "PC" => Kind::Param(w.index()),
            // The type, and in place of its two ends the text that rustc has for the pattern.
            "pat" => {
                let text = self.text(w.word());
                let mut children = w.rest();
                let of = children[0];
                children.push(self.terms.make(Kind::Value(text, NO_NUMBER), &[of]));
                return self.terms.make(Kind::Pattern, &children);
            }
            "ub" => Kind::UnsafeBinder(w.number() as u16),
            "err" | "cerr" => Kind::Error,
            // A type that `for` binds is unstable.
            "tb" => {
                w.next();
                Kind::Error
            }
            "V" => Kind::TypeVar(w.index()),
            "VI" => Kind::IntVar(w.index()),
            "VF" => Kind::FloatVar(w.index()),
            "VC" => Kind::ConstVar(w.index()),
            // constants
            "cu" => Kind::Unevaluated(ConstId(w.item().0)),
            // `BITS/BYTES`, or how rustc shows it.
            "cv" => {
                let word = w.word();
                let bits = word.split_once('/').and_then(|(bits, _)| u128::from_str_radix(bits, 16).ok());
                let children = w.rest();
                return match bits {
                    Some(bits) => self.terms.value(bits, children[0]),
                    None => {
                        let text = self.text(word);
                        self.terms.make(Kind::Value(text, NO_NUMBER), &children)
                    }
                };
            }
            // goals
            "tr" => Kind::Trait(TraitId(w.item().0)),
            "ntr" => Kind::NotTrait(TraitId(w.item().0)),
            "pj" => Kind::Equal,
            "ro" => Kind::Outlives,
            "to" => Kind::TypeOutlives,
            "cht" => Kind::ConstHasType,
            "wf" => Kind::WellFormed,
            "dync" => Kind::DynCompatible(TraitId(w.item().0)),
            "sub" => Kind::Subtype,
            "coe" => Kind::Coerce,
            "ceq" => Kind::ConstEqual,
            "amb" => Kind::Ambiguous,
            "for" => Kind::ForAll(w.number() as u16),
            _ => return self.terms.make(Kind::Other, &[]),
        };
        self.terms.make(kind, &w.rest())
    }
    /// A lifetime parameter that only the signature of a function binds: it gets a number behind those of all items.
    fn late_lifetime(&mut self, w: &mut Words) -> Kind {
        let (function, name) = w.pair();
        let function = w.item_at(function).0;
        let name = match name.parse::<usize>() {
            Ok(_) => w.item_at(name).0.to_string(),
            Err(_) => name.to_string(),
        };
        Kind::Named(FIRST_LATE + self.text(&format!("{function}:{name}")))
    }
    fn text(&mut self, text: &str) -> u32 {
        let next = self.texts.len() as u32;
        *self.texts.entry(text.into()).or_insert(next)
    }
    /// `SAFE,VARIADIC,ABI:LIFETIMES`.
    fn fn_pointer(&self, word: &str) -> Kind {
        let (header, lifetimes) = word.rsplit_once(':').expect("the number of lifetimes");
        let mut parts = header.splitn(3, ',');
        let safe = parts.next() == Some("1");
        let variadic = parts.next() == Some("1");
        let abi = Abi::of(parts.next().expect("an ABI"));
        Kind::FnPointer(FnHeader { abi, safe, variadic }, lifetimes.parse().expect("a number of lifetimes"))
    }

    fn read_trait(&mut self, w: &mut Words) {
        let id = TraitId(w.item().0);
        if self.traits.contains(id) {
            return;
        }
        let flags = w.word();
        let lang = lang_trait(w.word());
        match lang {
            Some(LangTrait::Sized) => {
                assert!(
                    self.lang.sized.is_none() && self.envs.len() == 1,
                    "sets of bounds were made before `Sized` was known"
                );
                self.lang.sized = Some(id);
                self.envs = Envs::new(&self.terms, Some(id));
            }
            Some(LangTrait::Copy) => self.lang.copy = Some(id),
            Some(LangTrait::Future) => self.lang.future = Some(id),
            _ => {}
        }
        let params = w.params();
        let supers = self.schemes(w.terms());
        let clauses = self.schemes(w.terms());
        let items = w.list(|w| AssocId(w.item().0));
        let row = Trait {
            is_auto: flags.contains('a'),
            is_coinductive: flags.contains('c'),
            is_marker: flags.contains('m'),
            is_implicit: flags.contains('i'),
            is_fundamental: flags.contains('f'),
            is_dyn_compatible: flags.contains('d'),
            is_alias: flags.contains('l'),
            lang,
            params,
            supers,
            clauses,
            items,
        };
        self.traits.insert(id, row);
    }

    fn read_assoc(&mut self, w: &mut Words) {
        let id = AssocId(w.item().0);
        if self.assocs.contains(id) {
            return;
        }
        let of = TraitId(w.item().0);
        let is_type = w.flag();
        let lang = match w.word() {
            "FnOnceOutput" => Some(LangAssoc::FnOnceOutput),
            "FutureOutput" => {
                self.lang.future_output = Some(id);
                Some(LangAssoc::FutureOutput)
            }
            "AsyncFnOnceOutput" => Some(LangAssoc::AsyncFnOutput),
            "CallOnceFuture" => Some(LangAssoc::CallOnceFuture),
            "CallRefFuture" => Some(LangAssoc::CallRefFuture),
            "CoroutineYield" => Some(LangAssoc::CoroutineYield),
            "CoroutineReturn" => Some(LangAssoc::CoroutineReturn),
            "Metadata" => Some(LangAssoc::Metadata),
            "Discriminant" => Some(LangAssoc::Discriminant),
            other if other.starts_with("Async") || other.starts_with("Call") => Some(LangAssoc::OfAsyncFn),
            _ => None,
        };
        let params = w.params();
        let bounds = self.schemes(w.terms());
        let inner_bounds = self.schemes(w.terms());
        let clauses = self.schemes(w.terms());
        self.assocs
            .insert(id, Assoc { of, lang, is_type, params, bounds, inner_bounds, clauses });
    }

    fn read_adt(&mut self, w: &mut Words) {
        let id = AdtId(w.item().0);
        if self.adts.contains(id) {
            return;
        }
        let flags = w.word();
        let params = w.params();
        let sized = w.maybe_term().map(|t| self.scheme(t));
        let meta_sized = w.maybe_term().map(|t| self.scheme(t));
        let last = w.terms().first().map(|&t| self.scheme(t));
        let discriminant = w.maybe_term();
        let fields = self.schemes(w.terms());
        let clauses = self.schemes(w.terms());
        if self.path(ItemNumber(id.0)) == "core::ptr::metadata::DynMetadata" {
            self.lang.dyn_metadata = Some(id);
        }
        let row = Adt {
            is_struct: flags.contains('s'),
            is_phantom: flags.contains('p'),
            is_manually_drop: flags.contains('m'),
            has_unsafe_fields: flags.contains('x'),
            is_fundamental: flags.contains('f'),
            params,
            variances: Box::new([]),
            sized,
            meta_sized,
            discriminant,
            last,
            fields,
            clauses,
        };
        self.adts.insert(id, row);
    }

    fn read_opaque(&mut self, w: &mut Words) {
        let id = OpaqueId(w.item().0);
        if self.opaques.contains(id) {
            return;
        }
        w.next();
        let hidden = w.maybe_term().map(|t| self.scheme(t));
        let bounds = self.schemes(w.terms());
        let inner_bounds = self.schemes(w.terms());
        let clauses = self.schemes(w.terms());
        self.opaques.insert(id, Opaque { hidden, bounds, inner_bounds, clauses });
    }

    fn read_function(&mut self, w: &mut Words) {
        let id = FnId(w.item().0);
        if self.functions.contains(id) {
            return;
        }
        let is_callable = w.flag();
        w.next();
        let signature = self.scheme(w.term());
        let clauses = self.schemes(w.terms());
        self.functions.insert(id, FnItem { is_callable, signature, clauses });
    }

    fn read_coroutine(&mut self, w: &mut Words) {
        let id = CoroutineId(w.item().0);
        let kind = w.word();
        let kind = if kind.contains("(Async,") {
            CoroutineKind::Async
        } else if kind.contains("(Gen,") {
            CoroutineKind::Gen
        } else if kind.contains("(AsyncGen,") {
            CoroutineKind::AsyncGen
        } else {
            CoroutineKind::Coroutine
        };
        let is_movable = w.flag();
        w.next();
        let hidden = w.terms().into_iter().map(|t| self.scheme(t)).collect();
        if !self.coroutines.contains(id) {
            self.coroutines.insert(id, Coroutine { kind, is_movable, hidden });
        }
    }

    fn read_impl(&mut self, w: &mut Words) {
        const DEFAULT: usize = 1;
        const UNSIZED: usize = 2;
        let item = w.item();
        let id = self.number_impl(item);
        if self.impl_row(id).is_some() {
            return;
        }
        let flags = w.number();
        let params = w.params();
        let head = self.scheme(w.term());
        let wider = w
            .list(Words::item)
            .into_iter()
            .map(|item| self.number_impl(item))
            .collect::<Vec<_>>();
        let clauses = self.schemes(w.terms());
        let values = w.list(|w| {
            let of = AssocId(w.item().0);
            let value = w.maybe_term().map(|t| self.scheme(t));
            let is_final = w.flag();
            let is_own = w.item() == item;
            (of, AssocValue { value, is_final, is_own })
        });
        let (of, is_negative) = match self.terms.kind(head.written) {
            Kind::Trait(of) => (of, false),
            Kind::NotTrait(of) => (of, true),
            kind => panic!("an impl of {kind:?}"),
        };
        if !wider.is_empty() {
            self.special.insert(of);
        }
        let row = Impl {
            krate: self.items[item.0 as usize].krate,
            of,
            is_negative,
            is_default: flags & DEFAULT != 0,
            is_for_unsized: flags & UNSIZED != 0,
            params,
            head,
            clauses,
            wider,
            values: values.into_iter().collect(),
        };
        self.impls[id.0 as usize].row = Some(row);
        let terms = Terms::new(&self.terms);
        let bucket = match Head::of(&terms, terms.child(head.erased, 0)) {
            Some(first) => self.by_head.entry((of, first)).or_default(),
            None => self.blanket.get_or_insert_with(of, Default::default),
        };
        bucket.add(&terms, head.erased, id);
    }

    /// The bounds of an item. Those that only say something of lifetimes are kept apart.
    fn read_env(&mut self, w: &mut Words) {
        let item = w.item();
        let clauses = w.terms();
        if self.item_envs.contains_key(&item) {
            return;
        }
        let terms = Terms::new(&self.terms);
        let counts = |&clause: &Term| {
            let inner = match terms.kind(clause) {
                Kind::ForAll(_) => terms.child(clause, 0),
                _ => clause,
            };
            matches!(terms.kind(inner), Kind::Trait(_) | Kind::NotTrait(_) | Kind::Equal)
        };
        let (clauses, others): (Vec<Term>, Vec<Term>) = clauses.into_iter().partition(counts);
        let outlive = |&clause: &Term| matches!(self.terms.kind(clause), Kind::Outlives | Kind::TypeOutlives);
        let outlives = self.schemes(others.into_iter().filter(outlive).collect());
        if !outlives.is_empty() {
            self.item_outlives.insert(item, outlives);
        }
        let env = self.envs.add(&self.terms, self.schemes(clauses));
        self.item_envs.insert(item, env);
    }

    /// The crates that this one sees, itself first.
    fn read_sees(&mut self, path: &Path, w: &mut Words) {
        let name: Box<str> = path.file_stem().and_then(|n| n.to_str()).expect("the name of a crate").into();
        let mut all = vec![];
        while let Some(id) = w.next() {
            all.push(self.krate(u64::from_str_radix(id, 16).expect("the number of a crate")));
        }
        if let (Some(&me), false) = (all.first(), &*name == "std") {
            self.crate_names.insert(me, name.clone());
        }
        self.sees.insert(name, all.into_iter().collect());
    }

    /// The questions of a file, with rustc's answers.
    pub fn read_asked(&mut self, folder: &Path, name: &str, from: crate::asked::From) -> io::Result<Asked> {
        Asked::read(self, folder, name, from)
    }
}

pub(crate) fn lang_trait(name: &str) -> Option<LangTrait> {
    Some(match name {
        "Sized" => LangTrait::Sized,
        "MetaSized" => LangTrait::MetaSized,
        "Copy" => LangTrait::Copy,
        "Clone" | "TrivialClone" => LangTrait::Clone,
        "Fn" => LangTrait::Fn(ClosureKind::Fn),
        "FnMut" => LangTrait::Fn(ClosureKind::FnMut),
        "FnOnce" => LangTrait::Fn(ClosureKind::FnOnce),
        "AsyncFn" => LangTrait::AsyncFn(ClosureKind::Fn),
        "AsyncFnMut" => LangTrait::AsyncFn(ClosureKind::FnMut),
        "AsyncFnOnce" => LangTrait::AsyncFn(ClosureKind::FnOnce),
        "AsyncFnKindHelper" => LangTrait::AsyncFnKindHelper,
        "Future" => LangTrait::Future,
        "Iterator" => LangTrait::Iterator,
        "FusedIterator" => LangTrait::FusedIterator,
        "AsyncIterator" => LangTrait::AsyncIterator,
        "Coroutine" => LangTrait::Coroutine,
        "DiscriminantKind" => LangTrait::DiscriminantKind,
        "PointeeTrait" => LangTrait::Pointee,
        "Tuple" => LangTrait::Tuple,
        "FnPtrTrait" => LangTrait::FnPtr,
        "Destruct" => LangTrait::Destruct,
        "Unsize" => LangTrait::Unsize,
        "BikeshedGuaranteedNoDrop" => LangTrait::NoDrop,
        "TransmuteTrait" => LangTrait::Transmute,
        "Field" => LangTrait::Field,
        "TryAsDyn" => LangTrait::TryAsDyn,
        "Unpin" => LangTrait::Unpin,
        _ => return None,
    })
}
