//! Loans and lifetimes: is anything done with a place that is still lent, and does everything live as long as it has
//! to? The rules are those of rustc's NLL; `solve` finds the loans that are in the way, and here its log is written.
//!
//! - `regions`: lifetimes as numbers, and types related to each other.
//! - `walk`: goes over the steps of one function and writes down what lives where, what is lent and what is done.
//! - `values`: what an instruction does with the types of its operands.
//! - `drops`: which lifetimes a value still needs when it is dropped.
//! - `moved`: on which ways a variable has nothing to drop any more, though its drop comes.
//! - `formed`: what types say of lifetimes by being there.
//! - `graph`, `scopes`: the way through the function, and what ends on it.
//! - `conflicts`: which loans something is in the way of.
//! - `outside`: what must hold between lifetimes that nobody here has chosen. What a closure needs of those around it
//!   goes to the function that makes the closure.
mod conflicts;
mod drops;
mod formed;
mod graph;
mod moved;
mod outside;
mod regions;
mod scopes;
mod values;
mod walk;

use crate::steps::{Endless, Spot};
use crate::{Found, What};
pub use conflicts::Lent;
use conflicts::{Access, Event, Loan};
use derust_body::code::{ClosureId, Code, LocalId};
use derust_body::door::Door;
use derust_body::items::BodyId;
use derust_traits::known::Mode;
use derust_traits::solve::Asker;
use derust_traits::term::{Kind, Term};
use regions::{Point, Region, Regions, Why};
use rustc_hash::FxHashMap;
use solve::{ends::Ends, log::Log, Solver};

/// What all functions of a body share: the types of its variables and closures with the lifetimes that they have here.
struct Shared {
    /// By local.
    locals: Vec<Term>,
    /// By function: the type of the closure, once somebody asked.
    closures: Vec<Option<Term>>,
    /// By function: the lifetimes that must live as long as others for the closure to be right.
    needs: Vec<Vec<Need>>,
}
/// One lifetime must live as long as another for a closure to be right.
#[derive(Clone, Copy, Debug)]
struct Need {
    longer: Term,
    shorter: Term,
    why: Why,
    /// What in the closure demands it.
    spot: Spot,
}

/// `rules`: `Rules::Nll` is what rustc has today.
pub fn check<W: Door>(door: &W, body: BodyId, code: &Code, endless: Endless, rules: solve::Rules) -> Vec<Found> {
    let mut asker = Asker::new(door, derust_traits::known::Rules::Old, Mode::Check);
    asker.sees = Some(door.sees_from(body));
    asker.keeps_aliases = true;
    let mut regions = Regions::new(door, asker);
    regions.ways = (rules == solve::Rules::Polonius).then(Vec::new);
    let row = door.body(body);
    let said = door.said_of_body(body);
    regions.begin_body(said.and_then(|said| said.env).unwrap_or(row.env), &row.generics.kinds);
    for clause in said.map_or(&[][..], |said| said.clauses) {
        regions.knows(*clause)
    }
    let locals = code.locals.iter().map(|local| regions.renew(local.ty.term())).collect();
    let mut shared = Shared {
        locals,
        closures: vec![None; code.fns.len()],
        needs: vec![vec![]; code.fns.len()],
    };
    let mut solver = Solver::default();
    let mut faults = vec![];
    // Closures stand behind what they are in, and tell it what they need.
    for f in (0..code.fns.len()).rev().filter(|f| code.fns[*f].like.is_none()) {
        regions.begin();
        let walk = walk::Walk::new(door, row, said, code, ClosureId::new(f), &mut regions, &mut shared);
        let seen = walk.go(endless);
        let conflicts = seen.write_conflicts(&code.projs, &mut regions.log);
        debug_assert_eq!(regions.log.broken(), Vec::<&str>::new());
        regions.tell_ways();
        solver.solve(&regions.log, rules);
        seen.judge(&regions, code, &solver.guilty, &conflicts, &mut faults);
        outside::check(&mut regions, &seen, code, f, &mut shared, &mut faults);
    }
    faults
}

/// An event that is in the way of a loan, if that still counts there.
struct Conflict {
    loan: usize,
    event: usize,
}

/// What was seen of one function.
struct Seen {
    loans: Vec<Loan>,
    events: Vec<Event>,
    /// By point.
    spots: Vec<Spot>,
    /// Known from outside: the first lives as long as the second.
    known: Vec<(Region, Region)>,
    /// Those in the type of `self` and in the result: a message does not ask for a name of them.
    unnamable: Vec<Region>,
    /// The first number of the lifetimes that each call chooses, in a fn.
    late: Option<u32>,
    /// The body is that of a fn.
    is_fn: bool,
    /// How long a closure is borrowed for a call.
    itself: Option<Region>,
}

impl Seen {
    /// Gives for each conflict, loan and point, the event. For a loan only those events are looked at that come before
    /// the last use of all that it may have got into, as others can't matter: a body may have thousands of short loans.
    fn write_conflicts(&self, projs: &[derust_body::code::Proj], log: &mut Log) -> Vec<Conflict> {
        if self.loans.is_empty() {
            return vec![];
        }
        let mut of_local: FxHashMap<LocalId, Vec<usize>> = FxHashMap::default();
        for loan in &self.loans {
            log.add_loan(loan.region.0, loan.at.0);
            of_local.entry(loan.place.local).or_default();
        }
        for (e, event) in self.events.iter().enumerate() {
            if let Some(events) = of_local.get_mut(&event.place.local) {
                events.push(e)
            }
        }
        let mut ends = Ends::default();
        ends.begin(log);
        let mut found = vec![];
        for (n, loan) in self.loans.iter().enumerate() {
            let at = loan.at.0;
            let last = ends.of(log, loan.region.0).max(at);
            // What lasts to the end of a loop is still there when that begins again.
            let first = log.loop_around(at, |of| of.1 <= last).map_or(at, |of| of.0);
            let events = &of_local[&loan.place.local];
            let from = events.partition_point(|e| self.events[*e].at.0 < first);
            for e in events[from..].iter().take_while(|e| self.events[**e].at.0 <= last) {
                let event = &self.events[*e];
                if conflicts::is_in_the_way(projs, n, loan, event) {
                    log.conflict(n as u32, event.at.0);
                    found.push(Conflict { loan: n, event: *e })
                }
                if conflicts::ends_loan(projs, loan, event) {
                    log.kill(n as u32, event.at.0)
                }
            }
        }
        found
    }
    fn judge<W: Door>(
        &self,
        regions: &Regions<W>,
        code: &Code,
        guilty: &[(u32, u32)],
        conflicts: &[Conflict],
        faults: &mut Vec<Found>,
    ) {
        let mut told: Vec<usize> = vec![];
        for (loan, point) in guilty.iter().map(|(loan, place)| (*loan as usize, Point(*place))) {
            let events = conflicts
                .iter()
                .filter(|known| known.loan == loan && self.events[known.event].at == point);
            for Conflict { event, .. } in events {
                if told.contains(event) {
                    continue;
                }
                told.push(*event);
                let fault = self.fault(regions, code, &self.loans[loan], &self.events[*event]);
                let is_known = |other: &Found| other.at == fault.at && other.what.code() == fault.what.code();
                if !faults.iter().any(is_known) {
                    faults.push(fault)
                }
            }
        }
    }
    fn fault<W: Door>(&self, regions: &Regions<W>, code: &Code, loan: &Loan, event: &Event) -> Found {
        let access = event.access;
        let found = |what, place, at: Spot| Found {
            what,
            place,
            by_pattern: false,
            at: at.found(code),
            moved: vec![loan.spot.found(code)],
        };
        let by_closure = loan.by_closure;
        match access {
            Access::Copied => found(What::UsedLent, event.place, event.spot),
            Access::LentShared => {
                found(What::LentTwice { now: Lent::Shared, before: loan.how }, event.place, event.spot)
            }
            Access::LentUnique => {
                found(What::LentTwice { now: Lent::Unique, before: loan.how }, event.place, event.spot)
            }
            Access::Reserved | Access::LentMut | Access::Activated => {
                found(What::LentTwice { now: Lent::Mut, before: loan.how }, event.place, event.spot)
            }
            Access::Moved => found(What::MovedLent, event.place, event.spot),
            Access::Assigned | Access::Replaced => found(What::AssignedLent, event.place, event.spot),
            Access::Dropped | Access::Ended => {
                if loan.way.contains(&derust_body::code::Within::HasDrop) {
                    return found(What::ContentLent, loan.place, loan.spot);
                }
                let leaves = self.leaves(regions, loan);
                let is_temporary = code.locals[loan.place.local.index()].name.is_none();
                match leaves {
                    Some((Why::Returned | Why::Called, _)) if by_closure => {
                        found(What::ClosureOutlives, loan.place, loan.spot)
                    }
                    Some((Why::Returned, at)) => found(What::Returned { is_temporary }, loan.place, at),
                    _ if is_temporary => found(What::TemporaryLent, loan.place, loan.spot),
                    _ => found(What::DroppedLent, loan.place, loan.spot),
                }
            }
        }
    }
    /// How the loan gets out of the function, if it does: the last relation that says something, and where it is.
    fn leaves<W: Door>(&self, regions: &Regions<W>, loan: &Loan) -> Option<(Why, Spot)> {
        let from = loan.region;
        let is_outside = |region: Region| regions.lives_everywhere(region);
        let path = regions.path(from, is_outside)?;
        let (why, spot) = self.blame(&path)?;
        // The loan itself is given back.
        let n = regions::blamed(&path)?;
        if n == 0 && matches!(path[0].why, Why::Passed | Why::Returned) {
            return Some((why, loan.spot));
        }
        // A closure does that, not this function.
        Some((if path[n].spot.is_some() { Why::Captured } else { why }, spot))
    }
    /// What a message says of a path: why, and where.
    fn blame(&self, path: &[regions::Edge]) -> Option<(Why, Spot)> {
        let n = regions::blamed(path)?;
        // Where a value is given back, the expression that makes it stands for that.
        let passed = path[n..].iter().skip(1).find(|edge| edge.why != Why::Passed);
        let is_made = matches!(path[n].why, Why::Passed | Why::Moved);
        let is_returned = is_made && passed.is_some_and(|edge| edge.why == Why::Returned);
        let why = if is_returned { Why::Returned } else { path[n].why };
        let spot = path[n].spot.or(path[n].at.map(|at| self.spots[at.0 as usize]))?;
        Some((why, spot))
    }
}

/// The type behind a reference or pointer, or in a `Box`.
fn behind(terms: &derust_traits::terms::Terms, ty: Term) -> Option<Term> {
    match terms.kind(ty) {
        Kind::Ref(_) => Some(terms.child(ty, 1)),
        Kind::Pointer(_) | Kind::Adt(_) => terms.children(ty).first().copied(),
        _ => None,
    }
}
