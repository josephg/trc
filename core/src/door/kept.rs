//! What declarations say, as words in an image: whoever stands on that image reads no text of its items again. A word is
//! a term, a name or a count, so it means the same to all.
//!
//! Each item has a record at `said` of its row: parts, each behind its length, in the order of `Part`.
use super::declared::{Header, OfItem, Signature};
use super::*;
use derust_body::{items::ConstParam, ty_parse::Demands};

/// The words are written by one thread, when all that the crate declares is known.
pub struct Out(Vec<u32>);
/// What is still to be read.
pub(super) struct In<'a>(&'a [u32]);
impl In<'_> {
    fn word(&mut self) -> u32 {
        let (first, rest) = self.0.split_first().expect("it was written the same way");
        self.0 = rest;
        *first
    }
}

/// Something that can be kept so.
pub(super) trait Kept: Sized {
    fn put(&self, out: &mut Vec<u32>);
    fn get(from: &mut In<'_>) -> Self;
}
impl Kept for u32 {
    fn put(&self, out: &mut Vec<u32>) {
        out.push(*self)
    }
    fn get(from: &mut In<'_>) -> Self {
        from.word()
    }
}
macro_rules! words { ($($t:ty: $x:ident => $word:expr, $w:ident => $of:expr;)*) => { $(
    impl Kept for $t {
        fn put(&self, out: &mut Vec<u32>) {
            let $x = self;
            out.push($word)
        }
        fn get(from: &mut In<'_>) -> Self {
            let $w = from.word();
            $of
        }
    }
)* } }
words! {
    Term: x => x.word(), w => Term::of_word(w);
    Symbol: x => x.0, w => Symbol(w);
    usize: x => *x as u32, w => w as usize;
    bool: x => *x as u32, w => w != 0;
    ids::TraitId: x => x.0, w => ids::TraitId(w);
    ParamKind: x => *x as u32, w => [ParamKind::Lifetime, ParamKind::Type, ParamKind::Const][w as usize];
    Space: x => *x as u32, w => [Space::Types, Space::Values, Space::Lifetimes][w as usize];
}
impl<T: Kept> Kept for Vec<T> {
    fn put(&self, out: &mut Vec<u32>) {
        out.push(self.len() as u32);
        self.iter().for_each(|x| x.put(out))
    }
    fn get(from: &mut In<'_>) -> Self {
        (0..from.word()).map(|_| T::get(from)).collect()
    }
}
impl<T: Kept> Kept for Option<T> {
    fn put(&self, out: &mut Vec<u32>) {
        self.is_some().put(out);
        if let Some(x) = self {
            x.put(out)
        }
    }
    fn get(from: &mut In<'_>) -> Self {
        bool::get(from).then(|| T::get(from))
    }
}
impl<A: Kept, B: Kept> Kept for (A, B) {
    fn put(&self, out: &mut Vec<u32>) {
        self.0.put(out);
        self.1.put(out)
    }
    fn get(from: &mut In<'_>) -> Self {
        (A::get(from), B::get(from))
    }
}
/// The names of a header are all of its parameters.
impl Kept for (Space, Symbol, BodyDef) {
    fn put(&self, out: &mut Vec<u32>) {
        self.0.put(out);
        self.1.put(out);
        let (kind, is) = match self.2 {
            BodyDef::Lifetime(is) => (0, is.word()),
            BodyDef::Param(n) => (1, n),
            BodyDef::ConstParam(n) => (2, n),
            other => unreachable!("no parameter: {other:?}"),
        };
        out.extend([kind, is])
    }
    fn get(from: &mut In<'_>) -> Self {
        let (space, name) = (Space::get(from), Symbol::get(from));
        let (kind, is) = (from.word(), from.word());
        (space, name, match kind {
            0 => BodyDef::Lifetime(Term::of_word(is)),
            1 => BodyDef::Param(is),
            _ => BodyDef::ConstParam(is),
        })
    }
}
/// Structs whose fields all are.
macro_rules! kept { ($($t:ident { $($field:ident)* })*) => { $(
    impl Kept for $t {
        fn put(&self, out: &mut Vec<u32>) {
            let $t { $($field),* } = self;
            $($field.put(out);)*
        }
        fn get(from: &mut In<'_>) -> Self {
            $(let $field = Kept::get(from);)*
            $t { $($field),* }
        }
    }
)* } }
kept! {
    Header { kinds clauses relaxed implied names of me }
    Signature { header outer pointer parts late captures gives of_opaques has_self names_type_of_self unnamed spots }
    OfItem { header needs bounds relaxed value of_opaques }
}
kept! { ConstParam { number ty } }
impl Kept for super::declared::Spots {
    fn put(&self, _: &mut Vec<u32>) {}
    fn get(_: &mut In<'_>) -> Self {
        Self::default()
    }
}
impl Kept for Demands {
    fn put(&self, out: &mut Vec<u32>) {
        self.clauses.put(out);
        self.relaxed.put(out);
        self.implied.put(out)
    }
    fn get(from: &mut In<'_>) -> Self {
        let mut said = Demands::default();
        (said.clauses, said.relaxed, said.implied) = (Vec::get(from), Vec::get(from), Vec::get(from));
        said
    }
}

/// The parts of a record, each by its place in it.
pub mod part {
    /// Of a trait, an impl and a type: its header. Of an alias that and its type. Of a fn: its signature. Of an
    /// associated type: what its trait says.
    pub const HEAD: usize = 0;
    /// Of a type: its fields. Of an impl: what its associated types are, each by its name.
    pub const INSIDE: usize = 1;
    /// Of a trait: those that stand directly above it.
    pub const ABOVE: usize = 1;
    /// What parameters of a type, a trait or an alias are if they are left out, each by its number.
    pub const DEFAULTS: usize = 2;
    /// Of these the types of the constants among the parameters.
    pub const CONSTS: usize = 3;
    /// Of a trait: the bound by which each of those above it stands there, see `G::bound_above`.
    pub const BOUNDS: usize = 4;
}

/// Where the record of an item begins.
enum Place {
    Trait(TraitId, u32),
    Item(ATyId, u32),
    Type(AdtId, u32),
    Alias(AliasId, u32),
    Impl(ImplId, u32),
    Fn(FnId, u32),
}

impl Out {
    /// A record that begins now, with this part; 0 is no record.
    fn begin(&mut self, g: &G) -> u32 {
        (g.declarations.len() + self.0.len()) as u32
    }
    fn part<T: Kept>(&mut self, part: Option<&T>) {
        let at = self.0.len();
        self.0.push(0);
        if let Some(part) = part {
            part.put(&mut self.0);
            self.0[at] = (self.0.len() - at) as u32
        }
    }
}
impl G {
    /// Where the record is of something whose parameters may have defaults.
    pub(super) fn record_of(&self, of: Defaults) -> u32 {
        match of {
            Defaults::Adt(a) => self.adts[AdtId::at(a.0)].said,
            Defaults::Trait(tr) => self.traits[TraitId::at(tr.0)].said,
            Defaults::Alias(a) => self.aliases[AliasId::at(a.0)].said,
        }
    }
    /// Part `n` of the record at `at`, if an image has it.
    pub(super) fn kept<T: Kept>(&self, at: u32, n: usize) -> Option<T> {
        if at == 0 {
            return None;
        }
        let mut at = at as usize;
        for _ in 0..n {
            at += self.declarations[at].max(1) as usize
        }
        let len = self.declarations[at] as usize;
        (len != 0).then(|| T::get(&mut In(&self.declarations.slice(at + 1, len - 1))))
    }
    /// Record 0 is none.
    fn begin_declarations(&self) {
        if self.declarations.len() == 0 {
            self.declarations.extend(&[0]);
        }
    }
    /// Keeps what an alias or an impl says of this opaque type in it: the type for the parameters there, and clauses.
    pub(super) fn keep_opaque(&self, it: ATyId, said: &(Term, Vec<Term>)) {
        self.begin_declarations();
        let mut out = Out(vec![]);
        self.atys.at(it).said = out.begin(self);
        out.part(Some(said));
        self.declarations.extend(&out.0);
    }
    /// For an image that is about to be written: what the items of this crate say. What can't be read has no record: who
    /// asks for that reads the text, and is told why.
    pub fn keep_declarations(&self) {
        if !self.has_door() {
            return;
        }
        let g = self;
        let mut places = vec![];
        g.begin_declarations();
        let known = g.declarations.len();
        let mut out = Out(vec![]);
        // Those that the compiler itself knows come before the first crate, whose record comes first.
        let is_first = g.traits[TraitId::new(0)].said == 0;
        let traits = (if is_first { 0 } else { g.base.traits.row() }..g.traits.len()).map(TraitId::new);
        let defaults = |of: Defaults, count: usize| -> Vec<(u32, Term)> {
            let default = |n: u32| Some((n, crate::fail::unless_wrong(|| Door::default_of(g, of, n)).flatten()?.written));
            (0..count as u32).filter_map(default).collect()
        };
        let consts = |of: Defaults, head: Option<&Header>| {
            let has_some = head.is_some_and(|head| head.kinds.contains(&ParamKind::Const));
            has_some.then(|| crate::fail::unless_wrong(|| g.listed_generics(of).consts.to_vec())).flatten()
        };
        let ask = |read: &mut dyn FnMut()| _ = guard(|| read());
        for tr in traits {
            let (mut head, mut above) = (None, None);
            ask(&mut || head = Some(g.header_of_trait(tr)));
            ask(&mut || above = Some(g.traits_above(tr).to_vec()));
            places.push(Place::Trait(tr, out.begin(g)));
            out.part(head);
            out.part(above.as_ref());
            let count = head.map_or(0, |head| head.kinds.len());
            let of = Defaults::Trait(ids::TraitId(tr.bits()));
            out.part(Some(&defaults(of, count)));
            out.part(consts(of, head).as_ref());
            let mut bounds: Vec<Option<Vec<Term>>> = vec![None; above.map_or(0, |above| above.len())];
            for (n, bound) in bounds.iter_mut().enumerate() {
                ask(&mut || *bound = Some(g.bound_above(tr, n).to_vec()));
            }
            out.part(Some(&bounds));
            for it in g.traits[tr].t0.run(g.traits[tr].nt).filter(|it| g.atys[*it].name != s::IMPL) {
                let mut said = None;
                ask(&mut || said = Some(g.read_item(it)));
                places.push(Place::Item(it, out.begin(g)));
                out.part(said.as_ref());
            }
        }
        for a in g.own_adts().filter(|a| g.adts[*a].is_written()) {
            let (mut head, mut fields) = (None, None);
            ask(&mut || head = Some(g.head_of_type(a)));
            ask(&mut || fields = g.fields_of_type(a).map(|read| &read.1));
            places.push(Place::Type(a, out.begin(g)));
            out.part(head);
            out.part(fields);
            let count = head.map_or(0, |head| head.kinds.len());
            let of = Defaults::Adt(ids::AdtId(a.bits()));
            out.part(Some(&defaults(of, count)));
            out.part(consts(of, head).as_ref());
        }
        for a in g.own_aliases() {
            let mut read = None;
            ask(&mut || read = Some(g.read_alias(a)));
            let count = read.as_ref().map_or(0, |read| read.0.kinds.len());
            let of_it = defaults(Defaults::Alias(ids::AliasId(a.bits())), count);
            places.push(Place::Alias(a, out.begin(g)));
            out.part(read.as_ref());
            out.part(None::<&u32>);
            out.part(Some(&of_it));
            out.part(consts(Defaults::Alias(ids::AliasId(a.bits())), read.as_ref().map(|read| &read.0)).as_ref());
        }
        for i in (g.base.impls.row()..g.lib_impls.len()).map(ImplId::new) {
            let id = WrittenId::at(i.bits());
            let mut head = None;
            ask(&mut || head = Some(g.header_of_impl(id)));
            places.push(Place::Impl(i, out.begin(g)));
            out.part(head);
            let mut values = vec![];
            for item in g.items(&g.lib_impls[i]).iter().filter(|item| dk(item.1) == d::ATYPE) {
                ask(&mut || values.extend(g.read_value(id, item.0).map(|value| (item.0, value))));
            }
            out.part(Some(&values));
        }
        for f in g.own_fns().filter(|f| g.has_text(*f)) {
            let mut read = None;
            ask(&mut || read = Some(g.signature_of_fn(f)));
            places.push(Place::Fn(f, out.begin(g)));
            out.part(read);
        }
        assert!(g.declarations.len() == known, "a row that is made now would move the records");
        g.declarations.extend(&out.0);
        // Not before: who asks for one of them in between has to read the text.
        for place in places {
            match place {
                Place::Trait(id, at) => g.traits.at(id).said = at,
                Place::Item(id, at) => g.atys.at(id).said = at,
                Place::Type(id, at) => g.adts.at(id).said = at,
                Place::Alias(id, at) => g.aliases.at(id).said = at,
                Place::Impl(id, at) => g.lib_impls.at(id).said = at,
                Place::Fn(id, at) => g.fns.at(id).said = at,
            }
        }
    }
}
