//! What must hold between lifetimes that come from outside: it has to be known. rustc: `check_universal_regions`, and
//! `report_region_error` for the words.
use super::regions::{Outside, Region, Regions, Ways, Why};
use super::{Need, Seen, Shared};
use crate::steps::Spot;
use crate::{Found, What};
use derust_body::code::{Code, LocalId, Place};
use derust_body::door::Door;
use rustc_hash::FxHashMap;

/// `f`: the function by its number.
pub(super) fn check<W: Door>(
    r: &mut Regions<W>,
    seen: &Seen,
    code: &Code,
    f: usize,
    shared: &mut Shared,
    faults: &mut Vec<Found>,
) {
    let outside = r.outside.clone();
    let next_of = r.next();
    let mut needs: Vec<Need> = vec![];
    let mut known = Known::new(&seen.known, next_of.len());
    let mut told = known.clone();
    // The first in the list that is known to live as long as this one, by region.
    let mut longer_than: FxHashMap<Region, Option<Region>> = FxHashMap::default();
    for (from, is) in &outside {
        if *is == Outside::Static {
            continue;
        }
        let mut is_reached = vec![false; next_of.len()];
        for region in Regions::<W>::reached(&next_of, *from) {
            is_reached[region.0 as usize] = true
        }
        let has_name = |is: &Outside| matches!(is, Outside::Around | Outside::Named(_));
        // Of one that each call of a closure chooses.
        let mut shorter_than = None;
        let mut ways = None;
        for (shorter, what) in outside.iter().filter(|(region, _)| is_reached[region.0 as usize]) {
            if known.holds(*from, *shorter) {
                continue;
            }
            // Of one that each call of a closure chooses, one that it is known to outlive answers for it, as `'a` for
            // `'x` in `|v: &'a A<'x>|`. rustc: `non_local_lower_bound`.
            let is_chosen = matches!(is, Outside::Any | Outside::Bound);
            let longer = if f > 0 && is_chosen {
                *shorter_than.get_or_insert_with(|| {
                    let mut all = outside.iter().filter(|(_, is)| has_name(is));
                    all.find(|(of, _)| known.holds(*from, *of)).map(|(of, _)| *of)
                })
            } else {
                (f > 0).then_some(*from)
            };
            if let Some(longer) = longer {
                // One that each call chooses has no name out there. In its place stands one that is known to be longer,
                // as `'e` in `for<'s> Fn(&'s Scope<'s, 'e>)`, or else `'static`. rustc: `non_local_upper_bound`.
                let is_any = matches!(what, Outside::Any | Outside::Bound);
                let shorter = if is_any {
                    let longer = longer_than.entry(*shorter).or_insert_with(|| {
                        let mut all = outside.iter().filter(|(_, is)| has_name(is));
                        all.find(|(of, _)| known.holds(*of, *shorter)).map(|(of, _)| *of)
                    });
                    longer.unwrap_or(Region(0))
                } else {
                    *shorter
                };
                // Of many that are all alike only a chain is told.
                if told.holds(longer, shorter) {
                    continue;
                }
                told.add(longer, shorter);
                let (Some(longer), Some(term)) = (r.term_of(longer), r.term_of(shorter)) else {
                    continue;
                };
                let ways = ways.get_or_insert_with(|| r.ways_from(*from, |_| false));
                let (why, spot) = blame(r, seen, ways, shorter, is_any);
                needs.push(Need { longer, shorter: term, why, spot: spot.found(code) });
                continue;
            }
            // TODO what is known of lifetimes where a constant stands is not told.
            if !seen.is_fn {
                continue;
            }
            let ways = ways.get_or_insert_with(|| r.ways_from(*from, |_| false));
            let (why, spot) = blame(r, seen, ways, *shorter, false);
            let place = Place { local: LocalId::new(0), from: 0, len: 0 };
            let what = what_is_wrong(seen, f, (*from, is), (*shorter, what), why);
            let at = spot.found(code);
            if !faults.iter().any(|fault| fault.at == at && fault.what.code() == what.code()) {
                faults.push(Found { what, place, by_pattern: false, at, moved: vec![] })
            }
            // rustc tells one for each lifetime.
            break;
        }
    }
    // TODO what a closure needs of such a type is not handed on.
    if f == 0 && seen.is_fn {
        for test in r.tests.clone() {
            let mut wanted = Regions::<W>::reached(&next_of, test.shorter);
            wanted.push(test.shorter);
            wanted.retain(|region| outside.iter().any(|(of, _)| of == region));
            // One that was chosen here lives as long as all that it gets into.
            let mut lives = |longer: &Region, all: &[Region]| {
                let mut longer: Vec<Region> = std::iter::once(*longer)
                    .chain(Regions::<W>::reached(&next_of, *longer))
                    .collect();
                longer.retain(|region| outside.iter().any(|(of, _)| of == region));
                all.iter().all(|to| longer.iter().any(|longer| known.holds(*longer, *to)))
            };
            if test.ways.iter().any(|way| lives(way, &wanted)) || test.named.iter().all(|part| lives(part, &wanted)) {
                continue;
            }
            let spot = test.at.map_or(Spot::Token(0), |at| seen.spots[at.0 as usize]).found(code);
            let what = What::TypeTooShort { is_static: wanted.contains(&Region(0)) };
            if !faults.iter().any(|fault| fault.at == spot && fault.what.code() == what.code()) {
                let place = Place { local: LocalId::new(0), from: 0, len: 0 };
                faults.push(Found { what, place, by_pattern: false, at: spot, moved: vec![] })
            }
        }
    }
    shared.needs[f] = needs
}

/// Why that from which the ways go has to live as long as `to`, and where the text says so.
fn blame<W: Door>(r: &Regions<W>, seen: &Seen, ways: &Ways, to: Region, is_any: bool) -> (Why, Spot) {
    let is_it = |region: Region| {
        region == to
            || is_any
                && r.outside
                    .iter()
                    .any(|(of, is)| *of == region && matches!(is, Outside::Any | Outside::Bound))
    };
    let path = r.path_in(ways, is_it);
    path.and_then(|path| seen.blame(&path)).unwrap_or((Why::Other, Spot::Token(0)))
}

fn what_is_wrong(
    seen: &Seen,
    f: usize,
    (from, is): (Region, &Outside),
    (shorter, what): (Region, &Outside),
    why: Why,
) -> What {
    if let Outside::Type(_) = is {
        return What::TypeTooShort { is_static: *what == Outside::Static };
    }
    if *is == Outside::Bound || *what == Outside::Bound {
        return What::NotGeneral;
    }
    let is_nameless = |region: Region, is: &Outside| *is == Outside::Any && !seen.unnamable.contains(&region);
    let is_named = |is: &Outside| matches!(is, Outside::Named(_));
    if f == 0 && (is_nameless(from, is) && is_named(what) || is_named(is) && is_nameless(shorter, what)) {
        return What::Nameless;
    }
    // Chosen by each call.
    let is_late = |is: &Outside| match is {
        Outside::Any => true,
        Outside::Named(n) => seen.late.is_some_and(|late| *n >= late),
        _ => false,
    };
    match why {
        Why::Returned if Some(from) == seen.itself && !is_late(what) => What::LeavesFnMut,
        Why::Called if is_late(is) && !is_late(what) => What::Escapes { closure: f > 0 },
        Why::Assigned if f > 0 && is_late(is) && !is_late(what) => What::Escapes { closure: true },
        _ => What::TooShort,
    }
}

/// Which regions are known to live as long as which others. What is known of one is worked out when somebody asks: a
/// closure may have thousands from outside.
#[derive(Clone)]
struct Known {
    next: Vec<Vec<Region>>,
    /// For each region the set of those that it outlives, a bit for each.
    of: Vec<Option<Box<[u64]>>>,
}
impl Known {
    fn new(pairs: &[(Region, Region)], count: usize) -> Known {
        let mut next = vec![vec![]; count];
        for (longer, shorter) in pairs {
            next[longer.0 as usize].push(*shorter)
        }
        Known { next, of: vec![None; count] }
    }
    fn has(set: &[u64], region: Region) -> bool {
        set[region.0 as usize / 64] >> (region.0 % 64) & 1 != 0
    }
    fn reached(&mut self, from: Region) -> &[u64] {
        let Known { next, of } = self;
        of[from.0 as usize].get_or_insert_with(|| {
            let mut set = vec![0; next.len().div_ceil(64)];
            let mut todo = vec![from];
            while let Some(at) = todo.pop() {
                if !Self::has(&set, at) {
                    set[at.0 as usize / 64] |= 1 << (at.0 % 64);
                    todo.extend(&next[at.0 as usize])
                }
            }
            set.into()
        })
    }
    /// Whatever lives for ever lives as long as anything.
    fn holds(&mut self, longer: Region, shorter: Region) -> bool {
        let set = self.reached(longer);
        Self::has(set, shorter) || Self::has(set, Region(0))
    }
    fn add(&mut self, longer: Region, shorter: Region) {
        self.next[longer.0 as usize].push(shorter);
        let more: Box<[u64]> = self.reached(shorter).into();
        for set in self.of.iter_mut().flatten().filter(|set| Self::has(set, longer)) {
            set.iter_mut().zip(&more).for_each(|(set, more)| *set |= more)
        }
    }
}
