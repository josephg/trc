//! What a walk finds: the lists of items, `Piece`, and what else matters of a chunk. `enter` copies them into the
//! tables.
use super::place::*;
use crate::{glob::*, load::File, mac::syntax::Around, mac::*};

/// A name that an item defines in `module`. `tok`: where it is written.
#[derive(Clone, Copy)]
pub struct Name {
    pub module: ModuleRef,
    pub sym: u32,
    pub ty: Def,
    pub val: Def,
    pub vis: VisRef,
    pub tok: u32,
}

/// Something that is said of a fn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum FnMark {
    /// `extern "C" fn`, not in an `extern` block.
    C,
    /// In a block that is `extern "Rust"`.
    RustBlock,
    /// `extern "win64"` and the like: `Func::win`.
    Win,
    Const,
    Async,
    Unsafe,
    /// `#[rustc_intrinsic]`
    Intrinsic,
    TrackCaller,
    TargetFeature,
    /// There are items in its body.
    HasItems,
}
/// A set of them.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct FnMarks(u16);

impl FnMarks {
    pub fn has(self, mark: FnMark) -> bool {
        self.0 >> mark as u8 & 1 != 0
    }
    pub fn add(&mut self, mark: FnMark) {
        self.0 |= 1 << mark as u8;
    }
    pub fn add_if(&mut self, holds: bool, mark: FnMark) {
        self.0 |= (holds as u16) << mark as u8;
    }
    pub fn add_all(&mut self, others: FnMarks) {
        self.0 |= others.0;
    }
}

/// In `Func::inl`, next to the bits of inline.rs: a fn of a library that may need a feature, see `mark`.
pub const NEWFN: u8 = 16;
/// A fn: what the walk knows of it. A third of a `Func`, as writing to fresh memory is most of the work here.
#[derive(Clone, Copy)]
pub struct FoundFn {
    pub name: u32,
    pub module: ModuleRef,
    pub sig: u32,
    /// The `{`, if it has a body.
    pub body: Option<u32>,
    pub gt: u32,
    /// The trait of the piece that it is an item of.
    pub of_trait: Maybe<TraitId>,
    pub marks: FnMarks,
    /// `Func::inl`
    pub inl: u8,
    /// In an `extern` block: what that says, by its number in `calls::ABIS`.
    pub abi: u8,
}

#[derive(Clone, Copy, PartialEq)]
pub enum FoundConstKind {
    Const,
    Static {
        is_mut: bool,
        is_thread_local: bool,
    },
    /// A static in an `extern` block.
    Foreign {
        is_mut: bool,
        /// `safe static`
        is_safe: bool,
        /// `#[linkage = "extern_weak"]`
        is_weak: bool,
    },
}
/// A constant or a static.
#[derive(Clone, Copy)]
pub struct FoundConst {
    pub name: u32,
    pub module: ModuleRef,
    pub tok: u32,
    /// The trait of the piece that it is an item of.
    pub of_trait: Maybe<TraitId>,
    pub kind: FoundConstKind,
}

/// An item of an impl.
#[derive(Clone, Copy)]
pub struct FoundAssoc {
    pub name: u32,
    pub item: Def,
    pub vis: VisRef,
}

/// What the linker calls an item, or what else it is to it.
#[derive(Clone, Copy)]
pub struct Export {
    pub item: LinkedBits,
    /// As in `G::exports` and `G::firsts`: a literal, `NONE` for the name of the item itself, or one of the numbers of
    /// linknames.rs that say something else.
    pub name: u32,
}

/// A `macro`.
#[derive(Clone, Copy)]
pub struct FoundMacro {
    pub is: &'static Macro,
    pub module: ModuleRef,
    pub vis: VisRef,
    /// Where its name is.
    pub tok: u32,
}

/// The items in a stretch of tokens, in the order of the source. All numbers in it count from its start, those of
/// modules from that of the chunk.
#[derive(Default)]
pub struct Piece {
    pub names: Vec<Name>,
    pub fns: Vec<FoundFn>,
    pub consts: Vec<FoundConst>,
    pub adts: Vec<Adt>,
    pub variants: Vec<Variant>,
    pub aliases: Vec<Alias>,
    pub traits: Vec<Trait>,
    pub atys: Vec<AType>,
    pub titems: Vec<TItem>,
    pub impls: Vec<Impl>,
    pub assoc: Vec<FoundAssoc>,
    pub exports: Vec<Export>,
    pub imports: Vec<Import>,
    pub steps: Vec<Step>,
    pub macros: Vec<FoundMacro>,
    /// How many of `imports` are an `extern crate`.
    pub xcrates: usize,
    /// How many items are in inherent impls, and how many impls are of a trait.
    pub inherent: u32,
    pub trait_impls: u32,
    /// Does something derive `Copy` without `Clone`? See `G::hc`.
    pub has_lone_copy: bool,
    /// The macro call that comes next.
    pub hole: Option<Hole>,
    /// Those that a `cfg` cuts out: see `Shared::cut`.
    pub cuts: Vec<(u32, Around)>,
}

/// How long the lists of a piece were, to take back what came after that.
#[derive(Clone, Copy)]
pub struct Lengths([usize; 15]);

impl Piece {
    /// With room for `n` fns: growing the lists step by step costs more than all else that a small macro does.
    pub fn with_room(n: usize) -> Self {
        Piece { names: Vec::with_capacity(n), fns: Vec::with_capacity(n), ..Default::default() }
    }
    pub fn lengths(&self) -> Lengths {
        Lengths([
            self.names.len(),
            self.fns.len(),
            self.consts.len(),
            self.adts.len(),
            self.variants.len(),
            self.aliases.len(),
            self.traits.len(),
            self.atys.len(),
            self.titems.len(),
            self.impls.len(),
            self.assoc.len(),
            self.exports.len(),
            self.imports.len(),
            self.steps.len(),
            self.macros.len(),
        ])
    }
    /// Takes back what came after they were as long as this.
    pub fn cut_to(&mut self, lengths: Lengths) {
        let Lengths(
            [names, fns, consts, adts, variants, aliases, traits, atys, titems, impls, assoc, exports, imports, steps, macros],
        ) = lengths;
        self.names.truncate(names);
        self.fns.truncate(fns);
        self.consts.truncate(consts);
        self.adts.truncate(adts);
        self.variants.truncate(variants);
        self.aliases.truncate(aliases);
        self.traits.truncate(traits);
        self.atys.truncate(atys);
        self.titems.truncate(titems);
        self.impls.truncate(impls);
        self.assoc.truncate(assoc);
        self.exports.truncate(exports);
        self.imports.truncate(imports);
        self.steps.truncate(steps);
        self.macros.truncate(macros);
    }
    /// How many entries of `Names` its items will ever have: here, by imports (without the scopes of traits), and by
    /// impls.
    pub fn entries(&self) -> usize {
        self.names.len()
            + self.traits.len()
            + self.variants.len()
            + self.titems.len()
            + self.imports.len()
            + self.xcrates
            + (self.inherent + self.trait_impls) as usize
    }
}

/// What a walk leaves for later at token `p`, as it needs macros that are not known yet: a call between items, an item
/// with macros among its attributes, or one with calls in it that may make items.
#[derive(Clone, Copy)]
pub struct Hole {
    pub p: u32,
    pub module: ModuleRef,
    /// Where macros are looked up from there, and up to which one in the order of the source: `X::until`. Those of a
    /// chunk are known once all chunks are in a row.
    pub scope: TextScope,
    pub order: u32,
    /// In how many expansions it is.
    pub depth: u32,
    /// Is there a `macro_rules` in its arguments?
    pub has_rules: bool,
    /// Is `scope` an entry of its own? See `Scope::wait`.
    pub has_entry: bool,
}
impl Hole {
    /// What was in scope before it.
    pub fn before(&self, g: &G) -> TextScope {
        if self.has_entry {
            self.scope.before(g)
        } else {
            self.scope
        }
    }
}

/// What matters for the textual scope of macros, in the order of the source.
pub enum Mark {
    /// A module or a block starts.
    Open {
        macro_use: bool,
    },
    /// It ends in front of this token.
    Close(u32),
    /// A `macro_rules!`, and the token behind it.
    Macro(&'static Macro, u32),
    /// The next hole of the chunk.
    Hole,
    /// The file of a module, from this token on.
    Start {
        at: u32,
        macro_use: bool,
    },
    Uses(MacroUses),
}
/// `#[macro_use] extern crate krate;`, or `#[macro_use(a, b)]`: where the names of the only ones are.
pub struct MacroUses {
    pub krate: u32,
    pub only: Option<Vec<u32>>,
}

/// What a walk of tokens starts with.
#[derive(Clone, Copy, PartialEq)]
pub enum Begins {
    Crate,
    /// The file of a module.
    File,
    /// Something in a file.
    Middle,
}
/// What `walk` was called with, but for the first token, which is `Chunk::walk_from`.
#[derive(Clone, Copy)]
pub struct WalkArgs {
    pub end: u32,
    pub begins: Begins,
}

/// What the walk of a chunk finds. `mod x;` counts as `mod x { .. }` and ends a chunk within, whatever is in the file.
#[derive(Default)]
pub struct Chunk {
    pub mods: Vec<Module>,
    /// The module at its end.
    pub end: ModuleRef,
    pub marks: Vec<Mark>,
    pub pieces: Vec<Piece>,
    /// The `mod x;` that it ends with.
    pub kid: Option<Kid>,
    /// `#[path]` of modules that are not files.
    pub paths: Vec<PathOf>,
    /// It is the start of a file that `#![cfg]` takes away.
    pub is_off: bool,
    /// It is the start of a file with `#![no_implicit_prelude]`.
    pub is_bare: bool,
    /// It is the start of this one.
    pub file: Option<&'static File>,
    /// Where the walk that found it began, and how many it had found before.
    pub walk_from: u32,
    pub nth: usize,
    /// Of the first chunk of a walk.
    pub args: Option<WalkArgs>,
    /// Calls of macros in bodies with what may be items in the arguments.
    pub calls: Vec<u32>,
    /// Has `unname` been called?
    pub is_unnamed: bool,
}
/// `mod name;` at `tok`, with the literal of its `#[path]`.
#[derive(Clone, Copy)]
pub struct Kid {
    pub tok: u32,
    pub name: u32,
    pub path: Option<u32>,
}
/// `#[path]` of a module of a chunk, by its number there.
#[derive(Clone, Copy)]
pub struct PathOf {
    pub module: u32,
    pub path: u32,
}
/// A module around a place in a file, for the folder that `mod x;` means there.
#[derive(Clone, Copy)]
pub struct Folder {
    /// `None`: it is a block.
    pub name: Option<u32>,
    pub path: Option<u32>,
}
impl Chunk {
    /// From the modules in the file around its start to those around its end.
    pub fn around(&self, folders: &mut Vec<Folder>) {
        let (mut m, mut new) = (self.end, vec![]);
        let levels = loop {
            let number = match m.get() {
                Near::Own(number) => number,
                Near::Out(levels) => break levels,
                Near::Final(_) => unreachable!("a chunk knows no final numbers of the modules around it"),
            };
            let module = &self.mods[number as usize];
            new.push(Folder {
                name: (!module.block).then_some(module.name),
                path: self.paths.iter().find(|p| p.module == number).map(|p| p.path),
            });
            m = ModuleRef::of_bits(module.parent);
        };
        folders.truncate(folders.len().saturating_sub(levels as usize));
        folders.extend(new.into_iter().rev());
    }
    /// Takes back the name of the module at its end.
    pub fn unname(&mut self) {
        self.is_unnamed = true;
        self.pieces.last_mut().unwrap().names.pop();
    }
}
