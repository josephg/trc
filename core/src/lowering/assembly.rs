//! `asm!`, `naked_asm!` in a body: `builtin # asm(..)`, which the macros of the library make.
//!  For the reader it is a call. `asm!("..", in(reg) a, out(reg) b, inout(reg) c)` becomes `{ (b, c,) =
//! core::intrinsics_::assembly::<N, _, _>((a, c,)); }`, so all rules for types, moves and variables without a value are
//! those of calls and assignments. `N` leads back to what stands here: the text, and which registers the operands have.
//!
//! In the instructions, values go through a block of memory: it is filled first, then there is a call of `asm_(block,
//! code)`, for which the generator puts the code between loads and stores of the registers, and after it the results
//! are read. So for all passes in between it is a call that knows the address of the block.
use super::made::{cut, CORE};
use super::unfold::{Around, Unfolder};
use super::*;
use crate::asm::{Assembled, Class};
use crate::itemattrs;
use crate::target::Arch;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// What an operand is, beside its register.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Register,
    /// `const` and `sym`: put into the text when the code is made. By place in the text, once it stands there.
    Late(Option<usize>),
    /// Which `label` it is.
    Label(usize),
}
#[derive(Clone, Debug)]
struct Operand {
    at: u32,
    name: Option<u32>,
    kind: Kind,
    class: Class,
    register: Option<u32>,
    /// It was written with its register, so the text can't name it.
    is_named: bool,
    /// Which argument of the call it is, and which of its results.
    input: Option<usize>,
    output: Option<usize>,
    /// It comes out, if only to be forgotten; and once all have been read.
    is_out: bool,
    is_late: bool,
    is_used: bool,
}
impl Operand {
    fn new(at: u32, name: Option<u32>, kind: Kind, class: Class) -> Operand {
        Operand {
            at,
            name,
            kind,
            class,
            register: None,
            is_named: false,
            input: None,
            output: None,
            is_out: false,
            is_late: false,
            is_used: false,
        }
    }
    fn only_goes_in(&self) -> bool {
        self.input.is_some() && !self.is_out
    }
    fn only_comes_late(&self) -> bool {
        self.is_late && self.input.is_none()
    }
}

/// Where the assembly stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Whose {
    Body,
    /// It is all of the fn.
    Naked,
    /// The same, and only what a name for the linker leads to does something. Directives that make a name are not
    /// there.
    Global,
}
/// One `asm!` of the body that is read.
#[derive(Clone)]
pub(super) struct Assembly {
    at: u32,
    operands: Vec<Operand>,
    text: String,
    is_naked: bool,
    /// Its text waits for the types of the operands.
    is_global: bool,
    options: u32,
    labels: usize,
    /// Of a `global_asm!`: the name whose label is where the code begins.
    stands_for: Option<String>,
    /// If the text gives several names to others, each has a fn of its own: the first of these has the code for all, and
    /// the others jump into it. A text can have hundreds of names and megabytes.
    first: Option<FnId>,
    /// Nothing comes back from it, and it has no labels.
    never_ends: bool,
    /// How many bytes each operand has in the block.
    slot: u32,
}

/// Of a `global_asm!` with several names.
pub struct Labels {
    /// The name of the first of the fns that stand for it, which has the code.
    first: String,
    /// Where in that the names are.
    at: std::collections::HashMap<String, u32>,
}
/// What names for the linker have in front.
fn mark_of_names(g: &G) -> &'static str {
    if g.target.os == "macos" { "_" } else { "" }
}

/// What `options` may say, by bit.
const OPTIONS: [&str; 9] =
    ["pure", "nomem", "readonly", "preserves_flags", "noreturn", "nostack", "att_syntax", "raw", "may_unwind"];
const PURE: u32 = 1;
const NOMEM: u32 = 2;
const READONLY: u32 = 4;
const NORETURN: u32 = 16;
const ATT: u32 = 64;
const RAW: u32 = 128;
const UNWIND: u32 = 256;

/// The label in the text for a block of the program.
fn way(n: usize) -> String {
    format!(".Lway{n}")
}
/// Which registers those of the class are for `asm_`.
fn bank(class: Class) -> u32 {
    match class {
        Class::Reg | Class::Byte | Class::Abcd => 0,
        Class::Vreg | Class::Low | Class::Clobber | Class::Const | Class::Label => 1,
        Class::Ymm => 2,
        Class::Zmm => 3,
        Class::Mask => 4,
    }
}
fn in_assembly(message: String) -> String {
    if message.starts_with("unsupported") {
        message
    } else {
        format!("in `asm!`: {message}")
    }
}

/// Where the values of the operands are in the text of the program.
#[derive(Default)]
struct Parts {
    /// Places that are lent before the call, as what leads there may do something: `inout(reg) *f()`.
    lent: Vec<Range<u32>>,
    inputs: Vec<Part>,
    outputs: Vec<Part>,
    labels: Vec<Range<u32>>,
}
enum Part {
    Text(Range<u32>),
    /// It has to be known before the program runs.
    Constant(Range<u32>),
    /// Of a static or fn, the address.
    Symbol(Range<u32>),
    /// What `Parts::lent` has here.
    Lent(usize),
    /// The first of the fns that stand for a `global_asm!`: the one that `__global_asm` writes.
    First,
}

impl Unfolder<'_, '_> {
    /// The tokens for the `asm!` whose name is at `q`, for the reader: where to go on.
    pub(super) fn assembly(&mut self, q: u32) -> Result<u32, NotTaken> {
        let g = self.g;
        let after = g.behind_tree(q + 1);
        let kind = match g.name(g.tok(q).payload()) {
            "naked_asm" => Whose::Naked,
            "global_asm" => Whose::Global,
            _ => Whose::Body,
        };
        if !matches!(g.target.arch, Arch::Arm64 | Arch::X64) {
            fail(q, "unsupported: `asm!` for this target");
        }
        let (assembly, options, parts) = match self.further_entry(q, q + 2..after - 1, kind) {
            Some(entry) => entry,
            None => self.read_assembly(q, q + 2..after - 1, kind),
        };
        let ends = (assembly.never_ends, options & NORETURN != 0);
        self.assemblies.push(assembly);
        self.write_assembly(q, self.assemblies.len() - 1, kind, ends, parts)?;
        Ok(after)
    }

    /// The body of a fn that stands for one more name in a `global_asm!`: a jump to there in the code of the first of
    /// them. A text can have hundreds of names and megabytes, so it is not read for each. `None`: this is the first, or
    /// the text has to be read here all the same.
    #[cold]
    fn further_entry(&mut self, at: u32, of: Range<u32>, whose: Whose) -> Option<(Assembly, u32, Parts)> {
        let g = self.g;
        // The linker adds a distance to an address only there.
        if whose != Whose::Global || g.target.arch != Arch::X64 {
            return None;
        }
        let own = self.global_name()?;
        let labels = g.asm_labels.lock().unwrap().entry(at).or_default().clone();
        let labels = labels.get_or_init(|| self.labels_of(at, of)).as_ref()?;
        if own == labels.first {
            return None;
        }
        let distance = labels.at.get(&format!("{}{own}", mark_of_names(g)))?;
        let mut first = Operand::new(at, None, Kind::Late(Some(0)), Class::Const);
        (first.input, first.is_used) = (Some(0), true);
        let assembly = Assembly {
            at,
            is_naked: true,
            is_global: false,
            options: NORETURN,
            labels: 0,
            stands_for: None,
            never_ends: true,
            slot: crate::asm::slot(g.target, false),
            operands: vec![first],
            text: crate::asm::far_entry(*distance),
        };
        Some((assembly, NORETURN, Parts { inputs: vec![Part::First], ..Parts::default() }))
    }
    /// Where the names of the `global_asm!` at `at` lead to, if there are several and no operand has a say in it. What
    /// is wrong in the text is told when it is read for the first of them.
    fn labels_of(&mut self, at: u32, of: Range<u32>) -> Option<Labels> {
        let g = self.g;
        let mark = mark_of_names(g);
        let names = crate::asm::globals(&self.assembly_text(of.clone()).0);
        let first = names.first().filter(|_| names.len() > 1)?;
        let first = first.strip_prefix(mark).unwrap_or(first).to_string();
        let (assembly, _, _) = self.read_assembly(at, of, Whose::Global);
        if !assembly.operands.is_empty() {
            return None;
        }
        let whole = Assembly { stands_for: Some(first.clone()), ..assembly }.as_global(g, &[]);
        Some(Labels { first, at: crate::asm::assemble(g.target, &whole.text).ok()?.entries })
    }

    fn read_assembly(&mut self, at: u32, of: Range<u32>, whose: Whose) -> (Assembly, u32, Parts) {
        let g = self.g;
        let is_naked = whose != Whose::Body;
        let me = if whose == Whose::Global {
            "global_asm"
        } else {
            "naked_asm"
        };
        let (text, rest) = self.assembly_text(of.clone());
        let mut operands: Vec<Operand> = vec![];
        let mut parts = Parts::default();
        let (mut options, mut has_abi) = (0, false);
        for arg in arguments(g, rest, of.end) {
            let Some(arg) = self.without_attributes(arg) else {
                continue;
            };
            let at = arg.start;
            let word = |q: u32| match g.tok(q).kind() {
                k::IDENT | k::KW => g.name(g.tok(q).payload()),
                _ => "",
            };
            let is_named = g.tok(at).kind() == k::IDENT && g.tok(at + 1) == k::EQ;
            let name = is_named.then(|| g.tok(at).payload());
            if name.is_some() && operands.iter().any(|operand| operand.name == name) {
                fail(at, format!("duplicate argument named `{}`", word(at)));
            }
            let first = if is_named { at + 2 } else { at };
            let what = word(first);
            if is_naked && !matches!(what, "const" | "sym" | "options") {
                fail(at, format!("the `{what}` operand cannot be used with `{me}!`"));
            }
            let value = first + 1..arg.end;
            match what {
                "options" if name.is_none() => options |= self.assembly_options(value, options, is_naked),
                "clobber_abi" if name.is_none() => {
                    self.check_abi(value);
                    has_abi = true;
                }
                "in" | "out" | "lateout" | "inout" | "inlateout" => {
                    let mut operand = Operand::new(at, name, Kind::Register, Class::Reg);
                    operand.is_out = what.ends_with("out");
                    operand.is_late = what.ends_with("lateout");
                    let value = self.assembly_register(value, &mut operand);
                    parts.take(g, value, what.starts_with("in"), &mut operand);
                    operands.push(operand);
                }
                "const" | "sym" => {
                    let mut operand = Operand::new(at, name, Kind::Late(None), Class::Const);
                    operand.input = Some(parts.inputs.len());
                    parts.inputs.push(if what == "sym" {
                        Part::Symbol(value)
                    } else {
                        Part::Constant(value)
                    });
                    operands.push(operand);
                }
                "label" => {
                    if g.tok(value.start).kind() != k::LC {
                        fail(value.start, "expected `{`");
                    }
                    operands.push(Operand::new(at, name, Kind::Label(parts.labels.len()), Class::Label));
                    parts.labels.push(value);
                }
                _ => fail(
                    first,
                    "expected one of `clobber_abi`, `const`, `in`, `inlateout`, `inout`, `label`, `lateout`, \
                    `options`, `out`, or `sym`",
                ),
            }
        }
        if is_naked {
            options |= NORETURN;
        }
        self.check_options(at, options, &operands, has_abi);
        if !parts.labels.is_empty() {
            // One more tells which of the blocks is next.
            let mut next = Operand::new(at, None, Kind::Register, Class::Reg);
            (next.is_out, next.is_late, next.is_named, next.is_used) = (true, true, true, true);
            next.output = Some(parts.outputs.len());
            operands.push(next);
        }
        let mut assembly = Assembly {
            at,
            is_naked,
            is_global: whose == Whose::Global,
            options,
            labels: parts.labels.len(),
            stands_for: (whose == Whose::Global).then(|| self.global_name()).flatten(),
            first: None,
            never_ends: options & NORETURN != 0 && parts.labels.is_empty(),
            slot: crate::asm::slot(g.target, operands.iter().any(|operand| operand.class == Class::Zmm)),
            operands,
            text,
        };
        assembly.choose_registers(g);
        // The names of fns in it are needed first: see `lowered`.
        if whose == Whose::Global {
            let is_shared = assembly.operands.is_empty() && g.target.arch == Arch::X64 && assembly.stands_for.is_some();
            if is_shared && crate::asm::globals(&assembly.text).len() > 1 {
                assembly.first = self.first_of_global();
            }
            return (assembly, options, parts);
        }
        assembly.write_text(g);
        if let Some(operand) = assembly.operands.iter().find(|operand| !operand.is_used && !operand.is_named) {
            let is_named = operand.name.is_some();
            fail(
                operand.at,
                if is_named {
                    "named argument never used"
                } else {
                    "argument never used"
                },
            );
        }
        (assembly, options, parts)
    }
    /// The name for the linker that a `global_asm!` gives to the fn that stands for it, if it does.
    fn global_name(&self) -> Option<String> {
        let g = self.g;
        let crate::door::BodyRow::Fn(f) = crate::door::body_row(self.whose.body) else {
            return None;
        };
        let is_exported = g.exports.lock().unwrap().iter().any(|export| export.0.as_fn() == Some(f));
        is_exported.then(|| g.export_name(f).to_string())
    }
    /// The first of the fns that stand for the same `global_asm!` as this one.
    fn first_of_global(&self) -> Option<FnId> {
        let fns = &self.g.fns;
        let crate::door::BodyRow::Fn(f) = crate::door::body_row(self.whose.body) else {
            return None;
        };
        self.g.own_fns().find(|other| fns[*other].body() == fns[f].body())
    }
    /// The texts, one below the other, and where what is behind them begins.
    fn assembly_text(&mut self, of: Range<u32>) -> (String, u32) {
        let g = self.g;
        if of.is_empty() {
            fail(of.start - 2, "requires at least a template string argument");
        }
        let is_text = |mut q: u32| {
            while g.tok(q).kind() == k::NTO {
                q += 1;
            }
            matches!(g.tok(q).kind(), k::STR | k::MACID)
        };
        let (mut q, mut text, mut is_first) = (of.start, vec![], true);
        while q < of.end && (is_first || is_text(g.behind_attributes(q))) {
            if let Some(behind) = itemattrs::cut_out(g, q, of.end).filter(|_| g.tok(q) == k::HASH) {
                q = behind;
                continue;
            }
            if !is_first {
                text.push(b'\n');
            }
            is_first = false;
            q = self.x.piece(g.behind_attributes(q), false, &mut text);
            if q < of.end {
                if g.tok(q) != k::COMMA {
                    fail(q, "expected `,`");
                }
                q += 1;
            }
        }
        (String::from_utf8_lossy(&text).into_owned(), q)
    }
    /// An argument behind its attributes, unless a `cfg` among them takes it away.
    fn without_attributes(&self, arg: Range<u32>) -> Option<Range<u32>> {
        let g = self.g;
        if g.tok(arg.start) != k::HASH {
            return Some(arg);
        }
        let is_cut = itemattrs::cut_from(g, arg.start).is_some();
        (!is_cut).then(|| g.behind_attributes(arg.start)..arg.end)
    }
    /// Those in the brackets at `of`, beside those that are `known` already.
    fn assembly_options(&self, of: Range<u32>, known: u32, is_naked: bool) -> u32 {
        let g = self.g;
        let mut options = 0;
        for one in arguments(g, of.start + 1, of.end - 1) {
            let q = one.start;
            let name = match g.tok(q).kind() {
                k::IDENT | k::KW => g.name(g.tok(q).payload()),
                _ => "",
            };
            let Some(bit) = OPTIONS.iter().position(|option| *option == name) else {
                fail(
                    q,
                    "expected one of `att_syntax`, `may_unwind`, `nomem`, `noreturn`, `nostack`, `preserves_flags`, \
                    `pure`, `raw`, or `readonly`",
                )
            };
            if (known | options) >> bit & 1 != 0 {
                fail(q, format!("the `{name}` option was already provided"));
            }
            options |= 1 << bit;
            if is_naked && options & !(ATT | RAW) != 0 {
                fail(q, format!("the `{name}` option cannot be used with `naked_asm!`"));
            }
        }
        options
    }
    fn check_abi(&mut self, of: Range<u32>) {
        let g = self.g;
        let all = arguments(g, of.start + 1, of.end - 1);
        if all.is_empty() {
            fail(of.start, "at least one abi must be provided as an argument to `clobber_abi`");
        }
        for one in all {
            let mut abi = vec![];
            self.x.piece(one.start, false, &mut abi);
            let is_known = matches!(&abi[..], b"C" | b"system" | b"efiapi")
                || matches!(&abi[..], b"win64" | b"sysv64") && g.target.arch == Arch::X64;
            if !is_known {
                fail(one.start, "invalid ABI for `clobber_abi`");
            }
        }
    }
    /// The register or class in brackets at the beginning of `of`; returns what is behind it.
    fn assembly_register(&mut self, of: Range<u32>, operand: &mut Operand) -> Range<u32> {
        let g = self.g;
        if g.tok(of.start).kind() != k::LP {
            fail(of.start, "expected `(`");
        }
        let q = of.start + 1;
        if matches!(g.tok(q).kind(), k::IDENT) {
            let name = g.name(g.tok(q).payload());
            let unknown = || fail(q, format!("invalid register class `{name}`: unknown register class"));
            operand.class = crate::asm::class(g.target, name).unwrap_or_else(unknown);
        } else {
            if operand.name.is_some() {
                fail(operand.at, "explicit register arguments cannot have names");
            }
            let mut name = vec![];
            self.x.piece(q, false, &mut name);
            let register = crate::asm::register(g.target, &String::from_utf8_lossy(&name));
            let (class, register) = register.unwrap_or_else(|message| fail(q, message));
            (operand.class, operand.register, operand.is_named) = (class, Some(register), true);
        }
        g.behind_tree(of.start)..of.end
    }
    fn check_options(&self, at: u32, options: u32, operands: &[Operand], has_abi: bool) {
        let has = |some: u32| options & some != 0;
        let has_outputs = operands.iter().any(|operand| operand.output.is_some());
        let has_labels = operands.iter().any(|operand| matches!(operand.kind, Kind::Label(_)));
        let wrong = [
            (has(NOMEM) && has(READONLY), "the `nomem` and `readonly` options are mutually exclusive"),
            (has(PURE) && has(NORETURN), "the `pure` and `noreturn` options are mutually exclusive"),
            (
                has(PURE) && !has(NOMEM | READONLY),
                "the `pure` option must be combined with either `nomem` or `readonly`",
            ),
            (has(PURE) && !has_outputs, "asm with the `pure` option must have at least one output"),
            (has(NORETURN) && has_outputs && !has_labels, "asm outputs are not allowed with the `noreturn` option"),
            (has(UNWIND) && has_labels, "asm labels are not allowed with the `may_unwind` option"),
            (
                has_outputs && has_labels && !self.g.feature("asm_goto_with_outputs"),
                "using both label and output operands for inline assembly is unstable",
            ),
            (has(UNWIND) && !self.g.feature("asm_unwind"), "the `may_unwind` option is unstable"),
            (has(UNWIND), "unsupported: `may_unwind` in `asm!`"),
            (
                has_abi && operands.iter().any(|operand| operand.is_out && operand.register.is_none()),
                "asm with `clobber_abi` must specify explicit registers for outputs",
            ),
        ];
        if let Some((_, message)) = wrong.iter().find(|(is_wrong, _)| *is_wrong) {
            fail(at, *message);
        }
    }

    /// `ends`: it never does, and only by its labels.
    fn write_assembly(
        &mut self,
        at: u32,
        number: usize,
        whose: Whose,
        (never_ends, only_by_labels): (bool, bool),
        parts: Parts,
    ) -> Result<(), NotTaken> {
        let g = self.g;
        let has_labels = !parts.labels.is_empty();
        let has_outputs = !parts.outputs.is_empty() || has_labels;
        cut(g, at, if whose == Whose::Body { "{" } else { "unsafe {" }, &mut self.text.toks);
        for (n, place) in parts.lent.into_iter().enumerate() {
            cut(g, at, &format!("let io{n} = &raw mut ("), &mut self.text.toks);
            self.tokens(place, Around::Other)?;
            cut(g, at, ");", &mut self.text.toks);
        }
        if has_labels {
            cut(g, at, "let way: u64;", &mut self.text.toks);
        }
        if has_outputs {
            cut(g, at, "(", &mut self.text.toks);
            for output in parts.outputs {
                self.write_part(at, output)?;
            }
            cut(g, at, if has_labels { "way,) =" } else { ") =" }, &mut self.text.toks);
        }
        let gives = match (never_ends, has_outputs) {
            (true, _) => "!",
            (false, true) => "_",
            (false, false) => "()",
        };
        cut(g, at, &format!("{CORE}::intrinsics_::assembly::<{number}, _, {gives}>(("), &mut self.text.toks);
        for input in parts.inputs {
            self.write_part(at, input)?;
        }
        // Without a `;` behind it, what never ends is of type `!`.
        cut(g, at, if never_ends { "))" } else { "));" }, &mut self.text.toks);
        for (n, block) in parts.labels.into_iter().enumerate() {
            cut(g, at, &format!("if way == {} ", n + 1), &mut self.text.toks);
            self.tokens(block, Around::Other)?;
            cut(g, at, "else", &mut self.text.toks);
        }
        if has_labels {
            let rest = format!("{{ {CORE}::hint::unreachable_unchecked() }}");
            cut(g, at, if only_by_labels { &rest } else { "{ }" }, &mut self.text.toks);
        }
        cut(g, at, "}", &mut self.text.toks);
        Ok(())
    }
    /// With a comma behind it.
    fn write_part(&mut self, at: u32, part: Part) -> Result<(), NotTaken> {
        let g = self.g;
        match part {
            Part::Text(of) => self.tokens(of, Around::Other)?,
            Part::Constant(of) => {
                cut(g, at, "const {", &mut self.text.toks);
                self.tokens(of, Around::Other)?;
                cut(g, at, "}", &mut self.text.toks)
            }
            Part::Symbol(of) => {
                cut(g, at, "&raw const", &mut self.text.toks);
                self.tokens(of, Around::Other)?
            }
            Part::Lent(n) => cut(g, at, &format!("*io{n}"), &mut self.text.toks),
            Part::First => cut(g, at, "&raw const global_asm_", &mut self.text.toks),
        }
        cut(g, at, ",", &mut self.text.toks);
        Ok(())
    }
}
impl Parts {
    /// The value or place of an operand in a register, and for `inout` with two of them both.
    fn take(&mut self, g: &G, value: Range<u32>, goes_in: bool, operand: &mut Operand) {
        if value.is_empty() {
            fail(value.start, "expected expression, found end of macro arguments");
        }
        let is_nothing = |of: &Range<u32>| of.len() == 1 && g.tok(of.start) == kw(s::UNDERSCORE);
        let mut arrow = value.start;
        while arrow < value.end && g.tok(arrow) != k::FATARROW {
            arrow = g.behind_tree(arrow);
        }
        let (input, output) = match (goes_in, operand.is_out) {
            (true, true) if arrow < value.end => (Some(value.start..arrow), Some(arrow + 1..value.end)),
            (true, true) => {
                // It is written twice, unless that would do something twice.
                let does_something = value
                    .clone()
                    .any(|q| matches!(g.tok(q).kind(), k::LP | k::LB | k::LC | k::MACID));
                let part = |lent: &[Range<u32>]| match does_something {
                    true => Part::Lent(lent.len() - 1),
                    false => Part::Text(value.clone()),
                };
                if does_something {
                    self.lent.push(value.clone());
                }
                (operand.input, operand.output) = (Some(self.inputs.len()), Some(self.outputs.len()));
                self.inputs.push(part(&self.lent));
                self.outputs.push(part(&self.lent));
                return;
            }
            (true, false) => (Some(value), None),
            (false, _) => (None, Some(value)),
        };
        if let Some(input) = input {
            if is_nothing(&input) {
                fail(input.start, "_ cannot be used for input operands");
            }
            operand.input = Some(self.inputs.len());
            self.inputs.push(Part::Text(input));
        }
        if let Some(output) = output.filter(|output| !is_nothing(output)) {
            operand.output = Some(self.outputs.len());
            self.outputs.push(Part::Text(output));
        }
    }
}

impl Assembly {
    /// Those with a name come first, then the others get what is left.
    fn choose_registers(&mut self, g: &G) {
        let (t, operands) = (g.target, &mut self.operands);
        for (n, one) in operands.iter().enumerate() {
            for other in &operands[..n] {
                let clobbers = one.class == Class::Clobber || other.class == Class::Clobber;
                let is_same = one.register.is_some() && one.register == other.register;
                if clobbers || !is_same || !one.class.shares(other.class) {
                    continue;
                }
                // One that goes in and one that comes out late may share it.
                if one.only_goes_in() && other.only_comes_late() || other.only_goes_in() && one.only_comes_late() {
                    continue;
                }
                let name = crate::asm::regname(t, other.class, other.register.expect("seen"), None);
                let name = name.unwrap_or_else(|message| fail(one.at, message));
                fail(one.at, format!("register `{name}` conflicts with register `{name}`"));
            }
        }
        for n in 0..operands.len() {
            let one = &operands[n];
            if one.register.is_some() || one.kind != Kind::Register {
                continue;
            }
            let is_free = |register: u32, may_share: bool| {
                !operands.iter().any(|other| {
                    let shares =
                        other.only_goes_in() && one.only_comes_late() || one.only_goes_in() && other.only_comes_late();
                    other.register == Some(register)
                        && other.class != Class::Clobber
                        && other.class.shares(one.class)
                        && !(may_share && shares)
                })
            };
            let pool = crate::asm::pool(t, one.class);
            let found = [false, true]
                .iter()
                .find_map(|may_share| pool.iter().find(|r| is_free(**r, *may_share)));
            let Some(register) = found.copied() else {
                fail(one.at, "inline assembly requires more registers than available")
            };
            operands[n].register = Some(register);
        }
    }
    /// Puts the operands into the text, and the ways to `labels` blocks behind it.
    fn write_text(&mut self, g: &G) {
        let Assembly { options, labels, .. } = *self;
        let is_att = options & ATT != 0 && g.target.arch == Arch::X64;
        if options & RAW == 0 {
            self.text = self.with_operands(g, is_att);
        }
        let wrong = |message| fail(self.at, in_assembly(message));
        if is_att {
            self.text = crate::asm::from_att(g.target, &self.text).unwrap_or_else(wrong);
        }
        if self.text.contains(".pushsection") {
            self.text = self.without_sections(g);
        }
        if labels != 0 {
            let next = self
                .operands
                .last()
                .and_then(|operand| operand.register)
                .expect("it was given one");
            self.add_ways(g, next, labels);
        }
    }
    fn with_operands(&mut self, g: &G, is_att: bool) -> String {
        let at = self.at;
        let bad = |message: &str| -> ! { fail(at, format!("invalid asm template string: {message}")) };
        let (mut out, mut next, mut late) = (String::new(), 0, 0);
        // Those with a register of their own do not count.
        let free: Vec<usize> = (0..self.operands.len()).filter(|n| !self.operands[*n].is_named).collect();
        let mut chars = self.text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '}' if chars.next() == Some('}') => {
                    out.push('}');
                    continue;
                }
                '}' => bad("unmatched `}` found"),
                '{' if chars.next_if_eq(&'{').is_some() => {
                    out.push('{');
                    continue;
                }
                '{' => {}
                _ => {
                    out.push(c);
                    continue;
                }
            }
            let mut inner = String::new();
            loop {
                match chars.next() {
                    Some('}') => break,
                    Some(c) => inner.push(c),
                    None => bad("expected `}` but string was terminated"),
                }
            }
            let (name, modifier) = inner.split_once(':').unwrap_or((&inner, ""));
            let (name, modifier) = (name.trim(), modifier.trim());
            let n = if name.is_empty() {
                next += 1;
                let found = free.get(next - 1).copied();
                found.unwrap_or_else(|| bad(&format!("invalid reference to argument at index {}", next - 1)))
            } else if let Ok(n) = name.parse::<usize>() {
                if n >= self.operands.len() {
                    bad(&format!("invalid reference to argument at index {n}"));
                }
                if !free.contains(&n) {
                    bad("explicit register arguments cannot be used in the asm template");
                }
                n
            } else {
                let is_it = |operand: &Operand| operand.name.is_some_and(|sym| g.name(sym) == name);
                let found = self.operands.iter().position(is_it);
                found.unwrap_or_else(|| bad(&format!("there is no argument named `{name}`")))
            };
            let operand = &mut self.operands[n];
            operand.is_used = true;
            match &mut operand.kind {
                Kind::Late(_) if !modifier.is_empty() => {
                    bad("asm template modifiers are not allowed for `const` and `sym` arguments")
                }
                Kind::Label(_) if !modifier.is_empty() => {
                    bad("asm template modifiers are not allowed for `label` arguments")
                }
                Kind::Late(place) => {
                    let n = *place.get_or_insert_with(|| {
                        late += 1;
                        late - 1
                    });
                    out += &crate::asm::mark(n);
                }
                Kind::Label(n) => out += &way(*n),
                Kind::Register => {
                    let mut letters = modifier.chars();
                    let letter = letters.next();
                    if letters.next().is_some() {
                        bad("asm template modifier must be a single character");
                    }
                    let register = operand.register.expect("it was given one");
                    let name = crate::asm::regname(g.target, operand.class, register, letter);
                    if is_att {
                        out.push('%');
                    }
                    out += &name.unwrap_or_else(|message| bad(&message));
                }
            }
        }
        out
    }
    /// Makes objects of the sections in the text that are loaded, and returns the rest.
    fn without_sections(&self, g: &G) -> String {
        let wrong = |message| fail(self.at, in_assembly(message));
        let (rest, loaded) = crate::asm::sections(&self.text).unwrap_or_else(wrong);
        for section in loaded {
            let wrong = |message| fail(self.at, in_assembly(message));
            let (name, bytes, align) = crate::asm::data(g.target, &section).unwrap_or_else(wrong);
            g.objs.has_room();
            let mut statics = g.asm_statics.lock().unwrap();
            let made = || g.new_obj(Obj { cst: false, var: true, ..Obj::constant(bytes, align.max(g.pw)) });
            statics.entry(name).or_insert_with(made);
        }
        rest
    }
    /// What the text jumps to for its blocks: there `register` gets the number of the block, from 1 on, or 0 if the
    /// text got to its end.
    fn add_ways(&mut self, g: &G, register: u32, labels: usize) {
        let is_x86 = g.target.arch == Arch::X64;
        let name = crate::asm::regname(g.target, Class::Reg, register, Some(if is_x86 { 'e' } else { 'w' }));
        let name = name.unwrap_or_else(|message| fail(self.at, message));
        let (jump, sign) = if is_x86 { ("jmp", "") } else { ("b", "#") };
        for n in 0..=labels {
            if n != 0 {
                self.text += &format!("\n{}:", way(n - 1));
            }
            self.text += &format!("\nmov {name}, {sign}{n}\n{jump} {}", way(labels));
        }
        self.text += &format!("\n{}:\nnop\n", way(labels));
    }

    /// The text of a `global_asm!`: `{0}:` where `.globl {0}` is and `sym` names a declaration becomes a label with
    /// that name. The code begins with what this fn stands for.
    fn as_global(&self, g: &G, inputs: &[Ty]) -> Assembly {
        let mut made = self.clone();
        let mark = mark_of_names(g);
        for label in crate::asm::globals(&self.text) {
            let Some(name) = label.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) else {
                continue;
            };
            let is_it = |operand: &Operand| operand.name.is_some_and(|sym| g.name(sym) == name);
            let found = match name.parse::<usize>() {
                Ok(n) => Some(n),
                Err(_) if name.is_empty() => Some(0),
                Err(_) => self.operands.iter().position(is_it),
            };
            let Some(operand) = found.and_then(|n| made.operands.get_mut(n)) else {
                continue;
            };
            let Some(ty) = operand.input.and_then(|n| inputs.get(n)) else {
                continue;
            };
            let Some(Tk::FnDef(f, _)) = g.itself(g.deref(*ty).1) else {
                continue;
            };
            let name = format!("{mark}{}", g.link_name(&g.fns[f]));
            operand.is_used = true;
            let renamed = |line: &str| {
                if line.trim_start().starts_with(".glob") {
                    line.replace(&label, &name)
                } else {
                    line.replace(&format!("{label}:"), &format!("{name}:"))
                }
            };
            made.text = made.text.lines().map(renamed).collect::<Vec<_>>().join("\n");
        }
        let first = self.first.map(|first| g.export_name(first).to_string());
        if let Some(name) = first.as_ref().or(self.stands_for.as_ref()) {
            made.text = crate::asm::entered(g.target, &made.text, &format!("{mark}{name}"));
        }
        made.write_text(g);
        made
    }

    /// For `core/lower`, once the types of its values are known. `is_symbol`: which inputs are addresses of fns and
    /// statics.
    pub(super) fn lowered(&self, g: &G, inputs: &[Ty], is_symbol: &[bool], outputs: &[Ty]) -> derust_lower::Assembly {
        if let Some(jump) = self.jump(g) {
            return jump;
        }
        if self.is_global {
            let made = Assembly { is_global: false, ..self.as_global(g, inputs) };
            return made.lowered(g, inputs, is_symbol, outputs);
        }
        let place = |n: usize| n as u32 * self.slot;
        let in_register = || {
            let all = self.operands.iter().enumerate();
            all.filter_map(|(n, operand)| Some((n, operand, operand.register?)))
        };
        for (_, operand, _) in in_register() {
            for (of, types, goes_in) in [(operand.input, inputs, true), (operand.output, outputs, false)] {
                if let Some(ty) = of.and_then(|n| types.get(n)) {
                    check_type(g, *ty, operand, goes_in);
                }
            }
        }
        // Register, class and place of those to load, to store and to keep.
        let mut lists: [Vec<u32>; 3] = Default::default();
        for (n, operand, register) in in_register().filter(|of| of.1.class != Class::Clobber) {
            let word = register | bank(operand.class) << 8 | place(n) << 16;
            if let Some(input) = operand.input {
                lists[0].push(word | narrow(g, inputs[input]) << 12);
            }
            if let Some(output) = operand.output {
                // Which instruction moves a mask depends on its size.
                let is_mask = operand.class == Class::Mask;
                lists[1].push(word | if is_mask { narrow(g, outputs[output]) << 12 } else { 0 });
            }
            if operand.is_out && crate::asm::kept(g.target, operand.class, register) && !self.never_ends {
                lists[2].push(register | bank(operand.class) << 8 | place(self.operands.len() + n) << 16);
            }
        }
        let mut late: Vec<(usize, usize)> = vec![];
        for operand in &self.operands {
            if let (Kind::Late(Some(n)), Some(input)) = (operand.kind, operand.input) {
                late.push((n, input));
            }
        }
        late.sort_unstable();
        // With those that come later the text is kept, but what else is wrong in it is said now.
        let made = if late.is_empty() {
            crate::asm::assemble(g.target, &self.text)
        } else {
            let known = |n: usize| (!is_symbol[late[n].1]).then_some(1);
            let made = crate::asm::late(g.target, &self.text, &known);
            made.map(|made| Assembled { code: self.text.clone().into_bytes(), ..made })
        };
        let made = made.unwrap_or_else(|message| fail(self.at, in_assembly(message)));
        if self.first.is_some() {
            g.assembled.lock().unwrap().insert(self.at, made.entries.into());
        }
        let head = [if late.is_empty() { 0 } else { self.at }, made.align];
        let counts = lists.iter().map(|list| list.len() as u32);
        let words = counts.chain(head).chain(lists.iter().flatten().copied());
        let mut bytes: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
        bytes.extend(made.code);
        let mut places = vec![derust_lower::Input::Unused; inputs.len()];
        for (n, operand, _) in in_register() {
            if let Some(input) = operand.input {
                places[input] = derust_lower::Input::At(place(n));
            }
        }
        for (n, input) in late {
            places[input] = derust_lower::Input::Late(n);
        }
        let mut results = vec![0; outputs.len()];
        for (n, operand, _) in in_register() {
            if let Some(output) = operand.output {
                results[output] = place(n);
            }
        }
        derust_lower::Assembly {
            block: g.array_of(t::U128, Len::of(place(2 * self.operands.len()).div_ceil(16).max(1))),
            inputs: places,
            outputs: results,
            code: g.obj(Obj { cst: false, ..Obj::constant(bytes, 4) }),
            jumps_to: None,
        }
    }
    /// Where another fn has the code of the text: a jump to the label in there that this one stands for.
    fn jump(&self, g: &G) -> Option<derust_lower::Assembly> {
        let (first, name) = (self.first.filter(|_| self.is_global)?, self.stands_for.as_ref()?);
        if g.export_name(first) == name {
            return None;
        }
        let known = g.assembled.lock().unwrap().get(&self.at).cloned();
        let entries = known.unwrap_or_else(|| {
            let made = crate::asm::assemble(g.target, &self.as_global(g, &[]).text);
            let made = made.unwrap_or_else(|message| fail(self.at, in_assembly(message)));
            let entries: Arc<HashMap<String, u32>> = made.entries.into();
            g.assembled.lock().unwrap().insert(self.at, entries.clone());
            entries
        });
        let mark = if g.target.os == "macos" { "_" } else { "" };
        let at = entries.get(&format!("{mark}{name}"))?;
        // No registers, and an operand that comes later.
        let mut bytes: Vec<u8> = [0, 0, 0, self.at, 1].into_iter().flat_map(u32::to_le_bytes).collect();
        bytes.extend(format!("jmp {}+{at}", crate::asm::mark(0)).into_bytes());
        Some(derust_lower::Assembly {
            block: g.array_of(t::U128, Len::of(1)),
            inputs: vec![],
            outputs: vec![],
            code: g.obj(Obj { cst: false, ..Obj::constant(bytes, 4) }),
            jumps_to: Some(g.fn_ty(first, &[])),
        })
    }
    pub(super) fn is_naked(&self) -> bool {
        self.is_naked
    }
}
/// What stands between the commas from `q` to `end`; behind the last one there may be nothing.
fn arguments(g: &G, mut q: u32, end: u32) -> Vec<Range<u32>> {
    let (mut all, mut start) = (vec![], q);
    while q < end {
        if g.tok(q) == k::COMMA {
            all.push(start..q);
            q += 1;
            start = q;
        } else if g.tok(q) == k::LT && g.tok(q - 1) == k::PATH {
            // Commas between type arguments don't count.
            q = g.skip_angles(q);
        } else {
            q = g.behind_tree(q);
        }
    }
    if start < end {
        all.push(start..end);
    }
    if let Some(empty) = all.iter().find(|one| one.is_empty()) {
        fail(empty.start, "expected expression, found `,`");
    }
    all
}
/// Which part of the place of an operand of type `ty` is loaded into its register: 0 all of it, else 1 plus the
/// logarithm of its size. A processor that loads more than was just stored waits until the store has been done, which
/// for an `asm!` of two instructions in a loop took most of the time. All of it too if the type is not known yet.
fn narrow(g: &G, ty: Ty) -> u32 {
    if g.hasp(ty) {
        return 0;
    }
    match g.layout(ty).size {
        size @ (1 | 2 | 4 | 8) => size.trailing_zeros() + 1,
        _ => 0,
    }
}
fn check_type(g: &G, ty: Ty, operand: &Operand, goes_in: bool) {
    if ty == t::NEVER || g.hasp(ty) {
        return;
    }
    let mut inner = ty;
    if let (0, Tk::App(a, args)) = (mods(ty), g.kind(ty)) {
        if g.is_lang(a, La::MAYBE_UNINIT) {
            inner = g.list(args)[0];
        }
    }
    let is_vector = mods(inner) == 0 && g.vector(inner).is_some();
    let is_good = if mods(inner) != 0 {
        !g.is_fat(inner) && (goes_in || g.deref(inner).0 > MUTREF)
    } else {
        is_int(inner)
            || matches!(inner, t::F32 | t::F64)
            || is_vector
            || matches!(g.itself(inner), Some(Tk::FnPtr(..)))
            || goes_in && matches!(g.itself(inner), Some(Tk::FnDef(..)))
    };
    if !is_good {
        fail(operand.at, format!("cannot use value of type `{}` for inline assembly", g.tyname(ty)));
    }
    let is_fn = mods(inner) == 0 && matches!(g.itself(inner), Some(Tk::FnDef(..)));
    let size = if is_fn { g.pw } else { g.layout(inner).size };
    let is_x86 = g.target.arch == Arch::X64;
    let fits = match operand.class {
        Class::Reg | Class::Abcd => !is_vector && size <= g.pw && !(is_x86 && size == 1),
        Class::Byte => !is_vector && size == 1,
        Class::Mask => is_int(inner) && size <= 8,
        Class::Vreg | Class::Low | Class::Ymm | Class::Zmm => {
            let most = match operand.class {
                Class::Zmm => 64,
                Class::Ymm => 32,
                _ => 16,
            };
            let least = match (is_vector, is_x86) {
                (true, true) => 16,
                (true, false) => 8,
                (false, true) => 4,
                (false, false) => 1,
            };
            size <= most && size >= least && (is_vector || size < 16)
        }
        Class::Const | Class::Label => false,
        Class::Clobber => fail(operand.at, "this register can only be used as a clobber"),
    };
    if !fits {
        fail(operand.at, format!("type `{}` cannot be used with this register class", g.tyname(ty)));
    }
}
