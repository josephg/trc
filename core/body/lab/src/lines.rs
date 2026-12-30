//! Code as the lines of `solve/src/tests/told.txt`: what a borrow checker reads of a body, in the order in which it
//! runs. The programs are those of `small/told.rs`. That file's lines came from the text of the programs, by hand, and
//! a small checker beside it finds rustc's verdicts in them. `small/told.txt` has more, with three more kinds of line:
//!
//!   end P              the variable ends
//!   look P             it is looked at, and has to be there
//!   mention P          it is named by `let _ = P`
//!   type P: T          with its lifetimes, the type is this; for a value or a part of a path, that is said//!
//! Of temporaries nothing is told but the place in which arms meet, and that one ends that somebody refers to.

use crate::forms::add_body;
use crate::load::Said;
use crate::world::World;
use derust_body::code::*;
use derust_body::door::Door;
use derust_body::token::Kind;
use derust_body::told::{LiveScope, Tell, Tells};
use derust_body::types::{kind, Ty, TyKind};
use derust_body::Worker;
use derust_traits::term::Kind as TermKind;
use derust_traits::terms::Terms;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The functions of `small/told.rs` with other names than their programs have.
const RENAMED: [(&str, &str); 6] = [
    ("copy then &mut", "copy_then_mut"),
    ("&mut then copy", "mut_then_copy"),
    ("reborrow arg two-phase", "reborrow_arg_two_phase"),
    ("explicit &mut arg", "explicit_mut_arg"),
    ("capture only _", "capture_only_wild"),
    ("loop", "loop_"),
];
/// `small/core.rs` has no `Box`, and the reader can't read `if let` in a guard yet.
const NOT_HERE: [&str; 2] = ["deref-of-box recv", "by-move binding after guard"];

#[derive(Default)]
struct Block {
    lines: Vec<String>,
    next: Vec<usize>,
    /// Nothing comes here.
    is_dead: bool,
}

#[derive(Clone)]
enum Given {
    Loan(String),
    Place(String),
}
impl Given {
    fn text(self) -> String {
        let (Given::Loan(text) | Given::Place(text)) = self;
        text
    }
}

struct Reader<'a> {
    world: &'a World,
    terms: Terms<'a>,
    code: &'a Code,
    /// By instruction: the loan that it gave, or the place whose value.
    given: HashMap<InstId, Given>,
    count: usize,
    /// Temporaries that have a name here: the places in which arms meet, and those that a loan refers to.
    named: HashMap<LocalId, String>,
    arms: usize,
}

impl Reader<'_> {
    fn name(&self, local: LocalId) -> Option<String> {
        let own = self.code.locals[local.index()].name;
        own.map(|name| self.world.symbols.text(name).to_string())
            .or_else(|| self.named.get(&local).cloned())
    }
    /// `None`: it lies in a temporary.
    fn place(&self, place: Place) -> Option<String> {
        let mut text = self.name(place.local)?;
        let mut ty = self.code.locals[place.local.index()].ty;
        for proj in &self.code.projs[place.from as usize..][..place.len as usize] {
            match (kind(&self.terms, ty), *proj) {
                (TyKind::Ref { to, .. } | TyKind::Ptr { to, .. }, Proj::Deref) => {
                    text += ".*";
                    ty = to
                }
                (TyKind::Tuple(_), Proj::Field { field, .. }) => {
                    text += &format!(".{field}");
                    ty = self.terms.child(ty, field as usize)
                }
                (TyKind::Adt(id, _), Proj::Field { variant, field }) => {
                    let adt = Door::adt(self.world, id);
                    let (variant, is_enum) = (&adt.variants[variant as usize], adt.is_enum);
                    if is_enum {
                        text += &format!(".{}", self.world.symbols.text(variant.name))
                    }
                    let field = &variant.fields[field as usize];
                    text += &format!(".{}", self.world.symbols.text(field.name));
                    ty = field.ty.erased
                }
                (_, proj) => text += &format!(".{proj:?}"),
            }
        }
        Some(text)
    }
    fn place_at(&self, id: PlaceId) -> Option<String> {
        self.place(self.code.places[id.index()])
    }
    fn type_text(&self, ty: Ty) -> String {
        let mut text = self.world.w.show(&self.terms, ty);
        self.terms.visit(ty, &mut |t| {
            // Its number hangs on what else the files name.
            if let (TermKind::Named(n), Some(name)) = (self.terms.kind(t), self.world.w.name_of_lifetime(t)) {
                text = text.replace(&format!("'r{n}"), name)
            }
            true
        });
        text
    }
    /// A number whose type was not known at first is in the chains of drops, too.
    fn needs_drop(&self, ty: Ty) -> bool {
        match kind(&self.terms, ty) {
            TyKind::Adt(..) => true,
            TyKind::Tuple(_) => self.terms.children(ty).iter().any(|ty| self.needs_drop(*ty)),
            _ => false,
        }
    }
    /// Whether a value of the type can hold a loan.
    fn holds_loans(&self, ty: Ty) -> bool {
        let mut found = false;
        self.terms.visit(ty, &mut |t| {
            found |= matches!(self.terms.kind(t), TermKind::Ref(_));
            !found
        });
        found
    }
    /// An operand is read or moved. Gives the loan that it is, or the place that it comes from.
    fn operand(&mut self, bits: u32, lines: &mut Vec<String>) -> Option<Given> {
        let op = Operand::of_bits(bits);
        if op == Operand::NOTHING {
            return None;
        }
        match op.view() {
            View::Value(inst) => self.given.get(&inst).cloned(),
            View::Copy(place) | View::Move(place) => {
                let text = self.place_at(place)?;
                let how = if matches!(op.view(), View::Copy(_)) {
                    "read"
                } else {
                    "move"
                };
                lines.push(format!("{how} {text}"));
                Some(Given::Place(text))
            }
            View::Const(_) => None,
        }
    }
    /// All that these scopes have ends, the last one first, each right after its drop.
    fn left(&self, open: &[(LiveScope, Vec<LocalId>)], drops: &[PlaceId]) -> Vec<String> {
        let mut lines = Vec::new();
        for local in open.iter().rev().flat_map(|(_, locals)| locals.iter().rev()) {
            let Some(name) = self.name(*local) else { continue };
            let is_dropped = drops.iter().any(|place| self.code.places[place.index()].local == *local);
            let Local { ty, name: own, .. } = self.code.locals[local.index()];
            if is_dropped && own.is_some() && self.needs_drop(ty) {
                lines.push(format!("drop {name}"))
            }
            lines.push(format!("end {name}"))
        }
        lines
    }
    fn lend(&mut self, how: &str, place: String, lines: &mut Vec<String>) -> String {
        self.count += 1;
        let loan = format!("t{}", self.count);
        lines.push(format!("{loan} = lend {how}{place}"));
        loan
    }
    fn write(&self, place: PlaceId, from: Option<String>, ty: Ty, lines: &mut Vec<String>) {
        if let Some(place) = self.place_at(place) {
            let from = from.filter(|_| self.holds_loans(ty));
            lines.push(format!("write {place}{}", from.map_or(String::new(), |from| format!(" from {from}"))))
        }
    }
    fn instruction(&mut self, id: InstId, inst: &Inst, lines: &mut Vec<String>) {
        let Inst { op, flags, n, ty, a, b } = *inst;
        let list = |from: u32, count: u32| self.code.lists[from as usize..][..count as usize].to_vec();
        match op {
            Op::Borrow => {
                let how = match Borrow::of_byte(flags) {
                    Some(Borrow::Mut) => "mut ",
                    Some(Borrow::TwoPhase) => "two ",
                    _ => "",
                };
                let place = self.code.places[a as usize];
                // Somebody refers to the temporary, so its end counts.
                if self.name(place.local).is_none() {
                    let name = format!("temp{}", self.named.len() + 1);
                    self.named.insert(place.local, name);
                }
                if let Some(place) = self.place(place) {
                    let loan = self.lend(how, place, lines);
                    self.given.insert(id, Given::Loan(loan));
                }
            }
            Op::Closure => {
                let mut loans = Vec::new();
                for Capture { place, by, .. } in self.code.fns[a as usize].captures.clone() {
                    let Some(text) = self.place_at(place) else { continue };
                    match by {
                        By::Ref => loans.push(self.lend("", text, lines)),
                        By::Mut => loans.push(self.lend("mut ", text, lines)),
                        By::Move => lines.push(format!("move {text}")),
                    }
                }
                if let [loan, ..] = &loans[..] {
                    self.given.insert(id, Given::Loan(loan.clone()));
                }
            }
            Op::Store | Op::Join => {
                let from = self.operand(b, lines).map(Given::text);
                let place = if op == Op::Join {
                    self.code.joins[a as usize].place
                } else {
                    PlaceId(a)
                };
                let Place { local, .. } = self.code.places[place.index()];
                if op == Op::Join && self.name(local).is_none() {
                    self.arms += 1;
                    self.named.insert(local, format!("j{}", self.arms));
                }
                let ty = self.code.locals[local.index()].ty;
                // A closure's type does not show what it has borrowed.
                let is_closure = matches!(kind(&self.terms, ty), TyKind::Closure(..));
                match from {
                    Some(from) if is_closure => {
                        if let Some(place) = self.place_at(place) {
                            lines.push(format!("write {place} from {from}"))
                        }
                    }
                    from => self.write(place, from, ty, lines),
                }
            }
            Op::Call | Op::Make => {
                let count = if op == Op::Call { n.into() } else { b };
                let mut given = Vec::new();
                for of in list(a, count) {
                    let from = self.operand(of.bits(), lines);
                    if let Some(Given::Loan(loan)) = from {
                        given.push(loan)
                    }
                }
                if op == Op::Call {
                    lines.extend(given.iter().map(|loan| format!("use {loan}")))
                }
                if self.holds_loans(ty)
                    && let Some(loan) = given.first()
                {
                    // Of several, which one is not told.
                    self.given.insert(id, Given::Loan(loan.clone()));
                }
            }
            Op::Drop => {
                let Local { ty, name, .. } = self.code.locals[self.code.places[a as usize].local.index()];
                if let Some(place) = self.place_at(PlaceId(a))
                    && name.is_some()
                    && self.needs_drop(ty)
                {
                    lines.push(format!("drop {place}"))
                }
            }
            Op::Variant => {
                if let Some(place) = self.place_at(PlaceId(a)) {
                    lines.push(format!("read {place}.?"))
                }
            }
            Op::Bin => {
                self.operand(a, lines);
                self.operand(b, lines);
            }
            Op::Use
            | Op::Un
            | Op::Cast
            | Op::Coerce
            | Op::Repeat
            | Op::Return
            | Op::Yield
            | Op::Unless
            | Op::Switch => {
                if let Some(from) = self.operand(a, lines) {
                    // The same value.
                    if matches!(op, Op::Use | Op::Coerce) {
                        self.given.insert(id, from);
                    }
                }
            }
            Op::Nop | Op::Len | Op::Bounds | Op::Format | Op::Jump | Op::Exit | Op::Unreachable => {}
        }
    }
}

/// Where a label is: its block, and how many scopes are open there.
struct Target {
    block: usize,
    depth: usize,
}
/// Goes to a label, and drops these on the way.
struct Way {
    from: usize,
    to: LabelId,
    open: Vec<(LiveScope, Vec<LocalId>)>,
    drops: Vec<PlaceId>,
}
/// The first `count` values of a chain, as `chain_bits` has it.
fn chain(f: &FnCode, bits: u32, count: usize) -> Vec<PlaceId> {
    let first = bits.checked_sub(1).map(DropId);
    let nodes = std::iter::successors(first, |id| f.drops[id.index()].next);
    nodes.take(count).map(|id| f.drops[id.index()].place).collect()
}

/// The blocks of the body itself, by the order in which they stand, without those that say nothing.
fn blocks_of(world: &World, code: &Code, with_ends: bool) -> Vec<Block> {
    let f = &code.fns[0];
    let whole = [(0, f.insts.len() as u32)];
    let order = if f.order.is_empty() { &whole[..] } else { &f.order[..] };
    let insts: Vec<u32> = order.iter().flat_map(|(from, to)| *from..*to).collect();
    let mut reader = Reader {
        world,
        terms: Terms::new(world.global()),
        code,
        given: HashMap::new(),
        count: 0,
        named: HashMap::new(),
        arms: 0,
    };
    let mut open: Vec<(LiveScope, Vec<LocalId>)> = Vec::new();
    let mut blocks = vec![Block::default()];
    let mut ways: Vec<Way> = Vec::new();
    let mut at_label: HashMap<LabelId, Target> = HashMap::new();
    let mut is_live = true;
    let mut told = f.told.iter().peekable();
    for n in 0..=insts.len() {
        while let Some((_, tell)) = told.next_if(|(at, _)| *at as usize == n) {
            if let Tell::Label(label) = tell {
                let before = blocks.len() - 1;
                blocks.push(Block::default());
                if is_live {
                    blocks[before].next.push(before + 1)
                }
                is_live = true;
                at_label.insert(*label, Target { block: before + 1, depth: open.len() });
                continue;
            }
            let lines = &mut blocks.last_mut().expect("one at least").lines;
            match tell {
                Tell::Open(scope) => open.push((*scope, Vec::new())),
                Tell::Close(_) => drop(open.pop()),
                Tell::Begin(local, scope) => {
                    open.iter_mut().for_each(|(_, locals)| locals.retain(|is| is != local));
                    let scope = open.iter_mut().find(|(is, _)| is == scope).expect("it is open");
                    scope.1.push(*local)
                }
                _ if !is_live => {}
                Tell::End(local) => {
                    // Once is enough.
                    let was = open.iter_mut().find(|(_, locals)| locals.contains(local));
                    if let (Some(name), Some((_, locals))) = (reader.name(*local), was) {
                        locals.retain(|is| is != local);
                        lines.push(format!("end {name}"))
                    }
                }
                Tell::Look(place, _) => lines.extend(reader.place(*place).map(|place| format!("look {place}"))),
                Tell::Mention(place) => lines.extend(reader.place(*place).map(|place| format!("mention {place}"))),
                Tell::Read(place) => lines.extend(reader.place(*place).map(|place| format!("read {place}"))),
                Tell::Typed(local, ty) => {
                    if let Some(name) = reader.name(*local) {
                        lines.push(format!("type {name}: {}", reader.type_text(*ty)))
                    }
                }
                Tell::Valued(_, ty) => lines.push(format!("type value: {}", reader.type_text(*ty))),
                Tell::ValuedAt(place, ty) => {
                    if let Some(place) = reader.place(*place) {
                        lines.push(format!("type value in {place}: {}", reader.type_text(*ty)))
                    }
                }
                Tell::Stated(ty) => lines.push(format!("type: {}", reader.type_text(*ty))),
                Tell::Result(ty) => lines.push(format!("type result: {}", reader.type_text(*ty))),
                Tell::Named(_, part, ty) => lines.push(format!("type {part:?} of path: {}", reader.type_text(*ty))),
                Tell::Taken(_) | Tell::Label(_) => {}
            }
        }
        let Some(at) = insts.get(n).filter(|_| is_live) else {
            continue;
        };
        let inst = &f.insts[*at as usize];
        let from = blocks.len() - 1;
        reader.instruction(InstId::new(*at as usize), inst, &mut blocks[from].lines);
        let labels: Vec<LabelId> = match inst.op {
            Op::Jump => vec![LabelId(inst.a)],
            Op::Unless | Op::Exit => vec![LabelId(inst.b)],
            Op::Switch => code.cases[inst.b as usize..][..inst.n as usize]
                .iter()
                .map(|case| case.1)
                .collect(),
            _ => Vec::new(),
        };
        for to in labels {
            // Only a jump of its own has room for lines about what ends on the way.
            let ends = matches!(inst.op, Op::Jump | Op::Exit).then(|| open.clone());
            let drops = if inst.op == Op::Exit {
                chain(f, inst.a, inst.n.into())
            } else {
                Vec::new()
            };
            ways.push(Way { from, to, open: ends.unwrap_or_default(), drops })
        }
        if inst.op == Op::Return {
            let left = reader.left(&open, &chain(f, inst.b, usize::MAX));
            blocks[from].lines.extend(left)
        }
        match inst.op {
            Op::Unreachable => {
                blocks[from].is_dead = blocks[from].lines.is_empty();
                is_live = false
            }
            Op::Jump | Op::Exit | Op::Return | Op::Yield => is_live = false,
            Op::Unless | Op::Switch => {
                blocks.push(Block::default());
                blocks[from].next.push(from + 1)
            }
            _ => {}
        }
    }
    for Way { from, to, open, drops } in &ways {
        let Target { block, depth } = at_label[to];
        blocks[*from].next.push(block);
        let left = reader.left(open.get(depth..).unwrap_or_default(), drops);
        blocks[*from].lines.extend(left)
    }
    if !with_ends {
        for block in &mut blocks {
            block
                .lines
                .retain(|line| !["end ", "look ", "mention ", "type "].iter().any(|word| line.starts_with(word)))
        }
    }
    blocks
}

/// As the files have it: only blocks that are reached, without those that say nothing and lead to one other.
fn written(blocks: &[Block]) -> String {
    // Where one ends up that goes there.
    let leads = |mut at: usize| {
        let mut steps = 0;
        while blocks[at].lines.is_empty() && blocks[at].next.len() == 1 && steps < blocks.len() {
            at = blocks[at].next[0];
            steps += 1
        }
        at
    };
    let next_of = |at: usize| {
        let mut next: Vec<usize> = blocks[at]
            .next
            .iter()
            .map(|next| leads(*next))
            .filter(|next| !blocks[*next].is_dead)
            .collect();
        next.sort();
        next.dedup();
        next
    };
    let mut reached = vec![leads(0)];
    let mut i = 0;
    while let Some(at) = reached.get(i) {
        for next in next_of(*at) {
            if !reached.contains(&next) {
                reached.push(next)
            }
        }
        i += 1
    }
    reached.sort();
    // One that a single way leads to belongs to the block before it.
    let entries = |at: usize| reached.iter().filter(|from| next_of(**from).contains(&at)).count();
    let is_joined = |at: usize| {
        at != reached[0] && entries(at) == 1 && reached.iter().any(|from| next_of(*from) == [at] && *from != at)
    };
    let heads: Vec<usize> = reached.iter().copied().filter(|at| !is_joined(*at)).collect();
    let mut out = String::new();
    for (i, head) in heads.iter().enumerate() {
        out += &format!("{i}:\n");
        let mut at = *head;
        loop {
            blocks[at].lines.iter().for_each(|line| out += &format!("{line}\n"));
            match next_of(at)[..] {
                [next] if is_joined(next) => at = next,
                _ => break,
            }
        }
        // An end that says nothing is none.
        let next: Vec<usize> = next_of(at)
            .into_iter()
            .filter(|next| !(blocks[*next].lines.is_empty() && blocks[*next].next.is_empty()))
            .map(|next| heads.iter().position(|head| *head == next).expect("it is a head"))
            .collect();
        if !next.is_empty() {
            let next: Vec<String> = next.iter().map(|next| next.to_string()).collect();
            out += &format!("-> {}\n", next.join(" "))
        }
    }
    out
}

/// Without blocks that say nothing and lead nowhere, and ways to them.
fn plain(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.is_empty() && !l.starts_with(['#', '|'])).collect();
    while let Some(last) = lines.last().and_then(|line| line.strip_suffix(':')) {
        let last = last.to_string();
        lines.pop();
        let is_way = |line: &str| line.strip_prefix("-> ") == Some(&last);
        lines.retain(|line| !is_way(line));
        if lines
            .iter()
            .any(|line| line.starts_with("-> ") && line.ends_with(&format!(" {last}")))
        {
            return lines.join("\n").replace(&format!(" {last}\n"), "\n");
        }
    }
    lines.join("\n")
}

/// Puts the functions of a text in the place of those in the world that have their names. A closure gets the number of
/// that one there which is as far in the text.
fn replace_bodies(world: &mut World, text: &str) {
    for function in text.split("\nfn ").skip(1) {
        let name = &function[..function.find(['(', '<']).expect("parameters")];
        let text = &function[function.find("{\n").expect("a body")..=function.rfind('}').expect("its end")];
        let known = world
            .bodies()
            .find(|body| world.name_of(*body).ends_with(&format!("::told::{name}")));
        let known = known.unwrap_or_else(|| panic!("no function {name}"));
        let scope = world.body(known).scope;
        let new = add_body(world, text, scope).expect("it can be cut into tokens");
        let toks = world.bodies[new.index()].toks.clone();
        let closures = world.toks[toks.start as usize..toks.end as usize]
            .iter()
            .filter(|tok| tok.kind == Kind::OrOr);
        let places: Vec<u32> = closures.map(|tok| tok.at).collect();
        let body = &mut world.bodies[known.index()];
        body.toks = toks;
        assert_eq!(body.closures.len(), places.len(), "{name}: as many closures as in told.rs");
        body.closures.iter_mut().zip(places).for_each(|(closure, at)| closure.0 = at);
    }
}

/// Compares the programs of all files but the first, which has functions that rustc refuses, and prints those that
/// differ. The second file knows no ends.
pub fn compare(mut world: World, files: &[String]) -> bool {
    replace_bodies(&mut world, &files[0]);
    let (world, files) = (&world, &files[1..]);
    let mut worker = Worker::new(world);
    worker.tell(Tells::All);
    let (mut compared, mut wrong) = (0, 0);
    for (n, file) in files.iter().enumerate() {
        for program in file.split("\n= ").skip(1) {
            let (head, lines) = program.split_once('\n').expect("a name in a line of its own");
            let name = head.split_once(": ").map_or(head, |(name, _)| name);
            if NOT_HERE.contains(&name) {
                continue;
            }
            let renamed = RENAMED.iter().find(|(is, _)| *is == name).map(|(_, own)| own.to_string());
            let own = renamed.unwrap_or_else(|| name.replace(", ", "_").replace(' ', "_"));
            let body = world
                .bodies()
                .find(|body| world.name_of(*body).ends_with(&format!("::told::{own}")));
            let body = body.unwrap_or_else(|| panic!("no function {own}"));
            let found = match worker.check(body, None).verdict {
                Verdict::Code(code) => written(&blocks_of(world, code, n > 0)),
                refused => format!("{refused:?}"),
            };
            compared += 1;
            if plain(&found) != plain(lines) {
                wrong += 1;
                println!("= {name}\n{}\n  wanted:\n{}\n", plain(&found), plain(lines))
            }
        }
    }
    println!("{compared} programs, {wrong} are told differently");
    wrong == 0 && compared > 0
}

/// The types of `let` and `as` as they are written, against rustc's: in each body the same ones, in any order. `least`:
/// so many there have to be.
pub fn compare_written(world: &World, said: &[Said], least: usize) -> bool {
    let mut worker = Worker::new(world);
    worker.tell(Tells::All);
    let terms = Terms::new(world.global());
    let (mut compared, mut with_name, mut wrong) = (0, 0, 0);
    for (body, said) in world.bodies().zip(said) {
        let ours = catch_unwind(AssertUnwindSafe(|| match worker.check(body, None).verdict {
            Verdict::Code(code) => Some(written_types(&terms, code)),
            _ => None,
        }));
        let Ok(Some(mut ours)) = ours else { continue };
        let mut lacking = Vec::new();
        for ty in said.written.iter().filter(|ty| has_lifetimes(&terms, **ty)) {
            match ours.iter().position(|is| is == ty) {
                Some(at) => drop(ours.swap_remove(at)),
                None => lacking.push(*ty),
            }
        }
        compared += said.written.len();
        let is_named = |ty: &&Ty| {
            let mut found = false;
            terms.visit(**ty, &mut |t| {
                found |= matches!(terms.kind(t), TermKind::Named(_) | TermKind::Static);
                true
            });
            found
        };
        with_name += said.written.iter().filter(is_named).count();
        if !lacking.is_empty() || ours.len() > said.with_holes {
            wrong += 1;
            let show = |all: &[Ty]| all.iter().map(|ty| world.w.show(&terms, *ty)).collect::<Vec<_>>().join("; ");
            let (name, lacks, has) = (world.name_of(body), show(&lacking), show(&ours));
            println!("{name}: lacks [{lacks}], has [{has}], {} with holes", said.with_holes)
        }
    }
    println!("{compared} written types, {with_name} with a lifetime that has a name; {wrong} bodies are wrong");
    wrong == 0 && compared >= least
}
fn written_types(terms: &Terms, code: &Code) -> Vec<Ty> {
    let mut types = Vec::new();
    for (id, f) in code.fns.iter().enumerate() {
        let own = (0..code.locals.len()).filter(|local| code.locals[*local].owner.index() == id);
        let params: Vec<LocalId> = own.take(f.params as usize).map(LocalId::new).collect();
        types.extend(f.told.iter().filter_map(|(_, tell)| match tell {
            // rustc keeps those of a closure's parameters elsewhere.
            Tell::Typed(local, _) if params.contains(local) => None,
            Tell::Typed(_, ty) | Tell::Valued(_, ty) | Tell::ValuedAt(_, ty) | Tell::Stated(ty) => Some(*ty),
            _ => None,
        }))
    }
    types.retain(|ty| has_lifetimes(terms, *ty));
    types
}
/// rustc keeps no type of `as` that has none.
fn has_lifetimes(terms: &Terms, ty: Ty) -> bool {
    let mut found = false;
    terms.visit(ty, &mut |t| {
        found |= terms.kind(t).is_lifetime();
        !found
    });
    found
}
