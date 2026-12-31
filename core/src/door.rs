//! The door of the new parts (`core/body`, `core/traits`) over the tables of the compiler: `derust_body::door::Door`
//! and `derust_traits::items::Items` for `G`. Each row is made from today's rows when it is first asked for, and stays.
//! Of lifetimes it tells those that a fn pointer or an object binds, from today's marks (`slots.rs`), and which a
//! struct, enum, trait or associated type has. What it doesn't tell yet: all others, which are erased, and the lifetime
//! parameters of impls and fns, which are not counted, as in today's rows. The bounds of declarations have no
//! `for<..>`.
use crate::glob::*;
use crate::lex::{k, kw, s};
use derust_body::code::AskLater;
use derust_body::door::{Defaults, Door, ObjectLifetime};
use derust_body::items::{self as bi, Def as BodyDef, Head, Member, ModuleId, Space};
use derust_body::token::{LiteralRead, Symbol, Tok};
use derust_traits::env::Envs;
use derust_traits::heads::Bucket;
use derust_traits::ids;
use derust_traits::items::{self as si, LangAssoc, LangTrait, ParamKind, Scheme, Variance};
use derust_traits::known::{Known, Mode, Rules};
use derust_traits::solve::{Asker, Own, Pending};
use derust_traits::term::{Abi, FnHeader, Notes, Global, Kind, Mutability, Primitive, Term};
use derust_traits::terms::Terms;
use numbers::ImplRow;
pub use numbers::{body_row, BodyRow, FnRow};
use rustc_hash::FxHashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
pub use table::Found;
use table::{Marked, Table};

#[path = "door/body.rs"]
mod body;
use body::Scope;
pub use body::{Around, Constant, NotShown};
#[path = "door/checks.rs"]
pub mod checks;
#[path = "door/declared.rs"]
pub mod declared;
pub mod facts;
#[path = "door/fits.rs"]
mod fits;
#[path = "door/formed.rs"]
mod formed;
#[path = "door/habits.rs"]
mod habits;
#[path = "door/heads.rs"]
mod heads;
#[path = "door/judge.rs"]
pub mod judge;
#[path = "door/kept.rs"]
mod kept;
#[path = "door/known_panics.rs"]
mod known_panics;
#[path = "door/lifetimes_fit.rs"]
mod lifetimes_fit;
#[path = "door/must_use.rs"]
mod must_use;
#[path = "door/numbers.rs"]
mod numbers;
#[path = "door/objects.rs"]
mod objects;
#[path = "door/opaque.rs"]
mod opaque;
#[path = "door/packed.rs"]
mod packed;
#[path = "door/params.rs"]
pub mod params;
#[path = "door/private.rs"]
mod private;
#[path = "door/rows.rs"]
pub mod rows;
#[path = "door/said.rs"]
mod said;
#[path = "door/search.rs"]
mod search;
#[path = "door/solver.rs"]
mod solver;
#[path = "door/std_calls.rs"]
pub mod std_calls;
#[path = "door/survey.rs"]
pub mod survey;
#[path = "door/table.rs"]
mod table;
#[path = "door/erased.rs"]
pub mod erased;
pub use erased::{FOREIGN, VARIADIC};
#[path = "door/tokens.rs"]
pub mod tokens;
#[path = "door/transmutes.rs"]
mod transmutes;
#[path = "door/unnamed.rs"]
mod unnamed;
#[path = "door/variances.rs"]
mod variances;

// Its planted mistakes are for its own tests. Cargo turns them on for our unit tests as well, if it builds all in one
// go; those are no compiler that anybody gets.
#[cfg(not(test))]
const _: () = assert!(!derust_traits::trial::IS_ON);

/// What a list of bounds comes to.
struct Followed {
    /// With what the traits in them demand.
    all: Box<[Scheme]>,
    /// These, with what the associated types in them are at this stage, as with the solver's own answers.
    env: ids::EnvId,
}

/// All that the new parts have been told about a crate, and what the solver has found out from it.
pub struct Answers {
    notes: Notes,
    envs: Envs,
    known: [std::sync::OnceLock<Known>; Known::TABLES],
    lang: si::Lang,
    body_lang: bi::Lang,
    sees: ids::Crates,
    /// What a body of another crate sees that is read here, by its number in `G::crates`.
    others_see: Vec<std::sync::OnceLock<ids::Crates>>,
    edition: u32,
    /// Those that the crate has turned on.
    features: FxHashSet<u32>,
    /// Traits of which some impl is for some of the types of another one.
    special: FxHashSet<ids::TraitId>,

    heads: heads::Heads,
    headers: Arc<said::Headers>,
    said: Arc<said::Said>,
    /// For a caller, or a constant, and a callee: does it lack features that the callee has?
    lacks_features: Found<(Option<FnId>, FnId), bool>,
    /// Strings and byte strings.
    strings: Found<Symbol, derust_body::token::Literal>,
    /// What a name is in a module; `Def::NONE`: nothing. `None`: several things.
    names: Found<(ModId, Space, Symbol), Option<Def>>,
    has_private_types: std::sync::OnceLock<bool>,
    /// For a type and a module: which type in there can't be named here.
    private_types: Found<(Term, ModId), Option<AdtId>>,
    /// Fns of libraries that need a feature.
    marked: Table<bool>,
    deprecated: Table<bool>,
    /// Fns of the library that rustc knows something about.
    std_fns: Table<Option<std_calls::Known>>,
    asked_of_objects: Table<(Vec<ids::AssocId>, Vec<(ids::AssocId, Term)>)>,
    /// Fns, types and traits whose values should be used.
    must_use: Found<Def, bool>,
    /// See `G::revealed`.
    revealed: Found<(Ty, Ty), Ty>,
    /// How a field of a tuple is named.
    numbers: Found<u32, String>,
    type_params: Table<Vec<(u32, ParamKind)>>,
    trait_params: Table<Vec<(u32, ParamKind)>>,
    /// See `G::relaxed_params`.
    relaxed: Table<u64>,
    /// Of traits and associated types with their lifetimes, as the new parts number them.
    trait_kinds: Table<Vec<ParamKind>>,
    assoc_kinds: Table<Vec<ParamKind>>,
    // For the solver.
    traits: Table<si::Trait>,
    /// Whether they allow objects, which takes the signatures of all their fns.
    objects: Table<bool>,
    assocs: Table<si::Assoc>,
    adts: Table<si::Adt>,
    variances: Table<Box<[Variance]>>,
    opaques: Table<si::Opaque>,
    /// By `ids::FnId`.
    fns: Marked<si::FnItem>,
    /// By `ids::ImplId`, as `inherent_impls`.
    impls: Marked<si::Impl>,
    values: Found<(ids::ImplId, ids::AssocId), Option<si::AssocValue>>,
    buckets: Found<(ids::TraitId, Option<Head>), Bucket>,
    // For bodies.
    /// By `ids::FnId`.
    body_fns: Marked<bi::Func>,
    /// By the bounds of an item, as they are written.
    followed: Found<Vec<Scheme>, Followed>,
    body_adts: Table<bi::Adt>,
    /// Of those whose fields are just being read, for a length in one of them that names the type itself.
    unfinished: (Table<si::Adt>, Table<bi::Adt>),
    body_traits: Table<bi::Trait>,
    consts: Table<bi::Const>,
    aliases: Table<bi::Alias>,
    object_lifetimes: Found<(Defaults, u32), Option<ObjectLifetime>>,
    inherent_impls: Marked<bi::Inherent>,
    inherent: Found<(Head, Symbol), Vec<Member>>,
    defaults: Found<(Defaults, u32), Option<Scheme>>,
    in_scope: Found<body::WithName, Vec<ids::TraitId>>,
    bodies: Table<body::Entered>,
    /// The expressions of constants, in the order in which they came.
    constants: table::Row<body::Entered>,
    /// Where the names of declarations are looked up while these are read.
    declarations: table::Row<body::Scope>,
    /// By the module of the block.
    blocks_in_bodies: Table<body::Scope>,
    modules: Table<body::Scope>,
    /// What is behind opaque types of this crate, from the bodies that say it.
    hidden: Table<Scheme>,
    /// What bodies have asked that hangs on such types.
    later: Mutex<Vec<AskLater>>,
    /// The number of the next closure or coroutine; 0 is none. Nothing that is written hangs on which one gets which.
    closures: AtomicU32,
    /// Those of bodies that are read here, and what they keep while they rest, told when their body has been read.
    coroutines: Table<si::Coroutine>,
    /// Those of other crates, by row.
    foreign_coroutines: Table<si::Coroutine>,
    resting: Table<Vec<Scheme>>,
    /// Those that keep others, with the place in the text where each begins.
    nested: Mutex<Vec<(ids::CoroutineId, u32)>>,
}

const PRIMITIVES: [(Ty, Primitive); 20] = [
    (t::NEVER, Primitive::Never),
    (t::BOOL, Primitive::Bool),
    (t::CHAR, Primitive::Char),
    (t::STR, Primitive::Str),
    (t::I8, Primitive::I8),
    (t::I16, Primitive::I16),
    (t::I32, Primitive::I32),
    (t::I64, Primitive::I64),
    (t::I128, Primitive::I128),
    (t::ISIZE, Primitive::Isize),
    (t::U8, Primitive::U8),
    (t::U16, Primitive::U16),
    (t::U32, Primitive::U32),
    (t::U64, Primitive::U64),
    (t::U128, Primitive::U128),
    (t::USIZE, Primitive::Usize),
    (t::F16, Primitive::F16),
    (t::F32, Primitive::F32),
    (t::F64, Primitive::F64),
    (t::F128, Primitive::F128),
];
fn type_of(primitive: Primitive) -> Ty {
    PRIMITIVES.iter().find(|p| p.1 == primitive).expect("all are in the list").0
}

/// Lifetimes are erased in all types here, so what is written is no more than that.
fn same(term: Term) -> Scheme {
    Scheme { erased: term, written: term }
}
/// Whether the solver may find this impl.
fn is_listed(g: &G, im: &TImpl) -> bool {
    !(im.part || im.neg && !g.is_auto(im.tr))
}

impl Answers {
    /// `None`: a crate without our core, which lacks some item that the new parts know by its path. `before`: those of
    /// the last stage in which somebody asked. What a header says is not read again. `all_declared`: there all types had
    /// their fields and all traits and impls their rows; then no text of a declaration is.
    fn new(g: &G, before: Option<&Answers>, all_declared: bool) -> Option<Answers> {
        let trait_id = |tr: TraitId| ids::TraitId(tr.bits());
        let body_lang = match before {
            Some(before) => before.body_lang,
            None => bi::Lang::by_path(|path| item_at(g, path)).ok()?,
        };
        let lang = si::Lang {
            sized: g.lang_trait(La::TSIZED).map(trait_id),
            copy: Some(trait_id(COPY)),
            future: g.lang_trait(La::FUTURE).map(trait_id),
            future_output: g.lang_trait(La::FUTURE).map(|tr| ids::AssocId(g.traits[tr].t0.bits())),
            dyn_metadata: Some(g.lang[La::DYNMETA as usize].peek()).filter(|n| *n != 0).map(ids::AdtId),
        };
        // Those of other crates stay as they were for the first of these.
        let mut special = before.map(|before| before.special.clone()).unwrap_or_default();
        let note = |i: TImplId| {
            let im = &g.timpls[i];
            if im.par.is_some() && is_listed(g, im) {
                special.insert(trait_id(im.tr));
            }
        };
        match before {
            Some(_) => g.own_timpls().for_each(note),
            None => g.all_impls().for_each(note),
        }
        Some(Answers {
            envs: Envs::new(&g.terms, lang.sized),
            // The tables of what is known are new, so this is.
            notes: Notes::default(),
            known: Default::default(),
            lang,
            body_lang,
            sees: [numbers::crate_number(false), numbers::crate_number(true), numbers::LIBRARY]
                .into_iter()
                .chain((0..g.crates.len()).map(numbers::other_crate))
                .collect(),
            others_see: g.crates.iter().map(|_| Default::default()).collect(),
            edition: g.crates.last().and_then(|c| c.edition.parse().ok()).unwrap_or(2021),
            features: g.mac.named.lock().unwrap().iter().copied().collect(),
            special,
            heads: heads::Heads::new(),
            headers: before.map_or_else(|| Arc::new(said::Headers::new()), |before| before.headers.clone()),
            said: before
                .filter(|_| all_declared)
                .map_or_else(|| Arc::new(said::Said::new()), |before| before.said.clone()),
            private_types: Found::new(),
            names: Found::new(),
            strings: Found::new(),
            lacks_features: Found::new(),
            has_private_types: Default::default(),
            marked: Table::new(),
            deprecated: Table::new(),
            std_fns: Table::new(),
            asked_of_objects: Table::new(),
            must_use: Found::new(),
            revealed: Found::new(),
            numbers: Found::new(),
            type_params: Table::new(),
            trait_params: Table::new(),
            relaxed: Table::new(),
            trait_kinds: Table::new(),
            assoc_kinds: Table::new(),
            traits: Table::new(),
            objects: Table::new(),
            assocs: Table::new(),
            adts: Table::new(),
            variances: Table::new(),
            opaques: Table::new(),
            fns: Marked::new(),
            impls: Marked::new(),
            values: Found::new(),
            buckets: Found::new(),
            body_fns: Marked::new(),
            followed: Found::new(),
            body_adts: Table::new(),
            unfinished: (Table::new(), Table::new()),
            body_traits: Table::new(),
            consts: Table::new(),
            aliases: Table::new(),
            inherent_impls: Marked::new(),
            inherent: Found::new(),
            defaults: Found::new(),
            object_lifetimes: Found::new(),
            in_scope: Found::new(),
            bodies: Table::new(),
            constants: table::Row::new(),
            declarations: table::Row::new(),
            blocks_in_bodies: Table::new(),
            modules: Table::new(),
            hidden: Table::new(),
            later: Mutex::default(),
            closures: AtomicU32::new(1),
            nested: Mutex::default(),
            resting: Table::new(),
            coroutines: Table::new(),
            foreign_coroutines: Table::new(),
        })
    }
}

/// The trait or type of the library with this path.
fn item_at(g: &G, path: &str) -> Option<u32> {
    let known = match path {
        "core::marker::Copy" => Some(COPY),
        "core::clone::Clone" => Some(CLONE),
        "core::ops::drop::Drop" => Some(DROP),
        "core::ops::function::FnOnce" => Some(FNONCE),
        "core::ops::function::FnMut" => Some(FNMUT),
        "core::ops::function::Fn" => Some(FN),
        "core::marker::Sized" => g.lang_trait(La::TSIZED),
        _ => None,
    };
    if let Some(tr) = known {
        return Some(tr.bits());
    }
    if path == "alloc::boxed::Box" {
        return Some(g.lang[La::BOX as usize].peek()).filter(|n| *n != 0);
    }
    let (home, name) = path.rsplit_once("::")?;
    let name = g.syms.find(name)?;
    let is_home = |m: ModId| (g.in_lib(m) || g.old.making) && g.path_of(g.real(m)) == home;
    let mut traits = TraitId::at(0).run(g.traits.len() as u32);
    let mut adts = AdtId::at(0).run(g.adts.len() as u32);
    let of_trait = traits.find(|t| g.traits[*t].name == name && is_home(g.traits[*t].module));
    let mut of_adt = || adts.find(|a| g.adts[*a].name == name && is_home(g.adts[*a].module));
    of_trait.map(|t| t.bits()).or_else(|| of_adt().map(|a| a.bits()))
}

/// The answers at each stage of the declarations: what is told while they are read, for a constant that one of them
/// needs, is not all that there is. The last ones are for the bodies.
#[derive(Default)]
pub struct Doors([std::sync::OnceLock<Option<Box<Answers>>>; 6]);

/// In the stages from this one on all that is declared has its rows, but for the signatures of fns, which are read when
/// somebody asks.
const ALL_DECLARED: usize = 3;

impl G {
    #[inline]
    fn stage(&self) -> usize {
        self.ready.peek() as usize + self.sigs.peek() as usize + self.has_unnamed.peek() as usize
    }
    /// Those of this stage, if somebody has asked for them.
    fn door_now(&self) -> &std::sync::OnceLock<Option<Box<Answers>>> {
        &self.doors.0[self.stage()]
    }
    #[inline]
    fn answers_now(&self) -> Option<&Answers> {
        self.door_now().get_or_init(|| self.new_answers()).as_deref()
    }
    #[cold]
    fn new_answers(&self) -> Option<Box<Answers>> {
        let stages = self.doors.0[..self.stage()].iter().enumerate().rev();
        let mut before = stages.filter_map(|(stage, door)| Some((stage, door.get()?.as_deref()?)));
        let (stage, before) = before.next().unzip();
        Answers::new(self, before, stage >= Some(ALL_DECLARED)).map(Box::new)
    }
    /// Can the new parts work for this crate at all?
    pub fn has_door(&self) -> bool {
        self.answers_now().is_some()
    }
    #[inline]
    fn answers(&self) -> &Answers {
        self.answers_now().expect("without core nothing is declared that needs these")
    }
    /// The row of `a` in `table`, or in `unfinished` while its fields are just being read.
    fn row_of_type<'a, T>(
        &'a self,
        a: AdtId,
        table: &'a Table<T>,
        unfinished: &'a Table<T>,
        make: impl FnOnce(&Adt) -> T,
    ) -> &'a T {
        if let Some(row) = table.there(a.bits()) {
            return row;
        }
        // Before the row is begun: a length among them may need it, too.
        let of = self.with_fields(a);
        let table = if of.state == FieldsAre::Read { table } else { unfinished };
        table.get(a.bits(), || make(of))
    }
    /// The fields of `a` are there, unless they are just being read.
    fn with_fields(&self, a: AdtId) -> &Adt {
        if self.adts[a].state == FieldsAre::Unread {
            crate::fields::need(self, a);
        }
        &self.adts[a]
    }
    /// The signature of `f` is there.
    fn with_signature(&self, f: FnId) -> &Func {
        if !self.sigs.peek() {
            crate::decls::early_sig(self, f);
        }
        &self.fns[f]
    }
}
