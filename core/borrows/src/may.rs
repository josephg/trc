//! What a step may do at all, whatever ran before it: is a value taken out of what has to stay whole, and is something
//! changed that is not declared `mut` or lies behind a `&`? rustc: `gather_moves`, `is_mutable`.
use crate::steps::{How, Spot, Step};
use crate::{Fixed, Found, Held, What};
use derust_body::code::{Step as WayStep, *};
use derust_body::types::{kind, TyKind};
use derust_traits::term::Global;
use derust_traits::terms::Terms;

/// One function while its steps are judged.
pub struct Judge<'a> {
    pub terms: &'a Global,
    pub code: &'a Code,
    pub f: &'a FnCode,
    pub id: ClosureId,
    /// What patterns were about so far, and where that stands in the text.
    pub looks: Vec<(Place, Spot)>,
}

impl Judge<'_> {
    pub fn step(&mut self, step: Step, at: Spot, faults: &mut Vec<Found>) {
        match step {
            Step::Do { how, place, way } => self.judge(how, place, way, at, faults),
            Step::Look(place, at) => self.looks.push((place, Spot::Text(at))),
            _ => {}
        }
    }
    fn judge(&self, how: How, place: Place, way: Option<PlaceId>, at: Spot, faults: &mut Vec<Found>) {
        let way = match way {
            Some(id) if place.len > 0 && !matches!(how, How::Read | How::Drop) => self.code.way(id),
            _ => &[],
        };
        let what = match how {
            How::Move => self.held(place, way).map(What::MovedOut),
            How::Lend(Borrow::Mut | Borrow::TwoPhase | Borrow::RawMut) => {
                self.fixed(place, way, false).map(What::LentMut)
            }
            // That the variable itself is not `mut` is told in the closure.
            How::Capture(By::Mut) => self.fixed(place, way, true).map(What::LentMut),
            // The first value of a variable needs no `mut`: see `gone`.
            How::Write if place.len > 0 || self.is_captured(place) => self.fixed(place, way, false).map(What::Assigned),
            _ => None,
        };
        if let Some(what) = what {
            let matched = if let What::MovedOut(_) = what {
                self.matched(place)
            } else {
                None
            };
            let (at, by_pattern) = (matched.unwrap_or(at).found(self.code), matched.is_some());
            // rustc tells one error for all that a pattern takes.
            if !faults.iter().any(|known| known.at == at && known.what.code() == what.code()) {
                faults.push(Found { what, place, by_pattern, at, moved: vec![] })
            }
        }
    }
    fn is_captured(&self, place: Place) -> bool {
        self.code.locals[place.local.index()].owner != self.id
    }
    /// Whether a value can't be moved out of the place.
    fn held(&self, place: Place, way: &[WayStep]) -> Option<Held> {
        if self.is_captured(place)
            && let Some(kind) = self.f.kind
            && kind != ClosureKind::FnOnce
        {
            return Some(Held::Captured(kind));
        }
        let projs = &self.code.projs[place.from as usize..][..place.len as usize];
        for (step, proj) in way.iter().zip(projs) {
            let held = match step.from {
                Within::Shared => Held::Shared,
                Within::Unique => Held::Unique,
                Within::Raw { mutable } => Held::Raw { mutable },
                Within::Static { .. } => Held::Static,
                Within::HasDrop => return Some(Held::HasDrop(step.of.term())),
                Within::Slice => return Some(Held::Element(step.of.term())),
                Within::Array if matches!(proj, Proj::Index(_)) => return Some(Held::Element(step.of.term())),
                Within::Array | Within::Plain | Within::Box | Within::Union => continue,
            };
            // Out of an array or slice behind it, that is the reason.
            let terms = Terms::new(self.terms);
            return Some(match kind(&terms, step.of.term()) {
                TyKind::Ref { to, .. } | TyKind::Ptr { to, .. }
                    if matches!(kind(&terms, to), TyKind::Array(..) | TyKind::Slice(_)) =>
                {
                    Held::Element(to)
                }
                _ => held,
            });
        }
        None
    }
    /// Whether the place can't be changed. `ways_only`: that the variable is not `mut` doesn't matter.
    fn fixed(&self, place: Place, way: &[WayStep], ways_only: bool) -> Option<Fixed> {
        let local = &self.code.locals[place.local.index()];
        // What a closure takes by `&mut` can be changed in it. If the way there leads through a `&`, that is told where
        // the closure is made.
        let projs = |place: Place| &self.code.projs[place.from as usize..][..place.len as usize];
        let taken = self.f.captures.iter().map(|capture| self.code.places[capture.place.index()]);
        let taken = taken
            .filter(|taken| taken.local == place.local && projs(place).starts_with(projs(*taken)))
            .map(|taken| taken.len as usize)
            .next()
            .unwrap_or(0);
        // From behind: what a `&mut` or a raw pointer leads to does not ask how that was reached, but for the way
        // there.
        let mut needs_mut = !ways_only;
        let mut is_free = false;
        for (n, step) in way.iter().enumerate().rev() {
            match step.from {
                Within::Shared if n < taken => {
                    needs_mut = false;
                    break;
                }
                Within::Shared => return Some(Fixed::Shared),
                Within::Static { mutable: false } => return Some(Fixed::Static),
                Within::Raw { mutable: false } => return Some(Fixed::RawConst),
                Within::Static { mutable: true } | Within::Raw { mutable: true } => {
                    is_free = true;
                    break;
                }
                Within::Unique => needs_mut = false,
                Within::Plain | Within::HasDrop | Within::Union | Within::Box | Within::Array | Within::Slice => {}
            }
        }
        if is_free {
            return None;
        }
        if needs_mut && !local.mutable && local.name.is_some() {
            return Some(Fixed::NotMut);
        }
        (self.is_captured(place) && self.f.kind == Some(ClosureKind::Fn)).then_some(Fixed::Captured)
    }
    /// Where the value stands that a pattern takes this place out of.
    fn matched(&self, place: Place) -> Option<Spot> {
        let way = |place: Place| &self.code.projs[place.from as usize..][..place.len as usize];
        let is_ours = |look: &&(Place, Spot)| look.0.local == place.local && way(place).starts_with(way(look.0));
        self.looks.iter().rev().find(is_ours).map(|look| look.1)
    }
}
