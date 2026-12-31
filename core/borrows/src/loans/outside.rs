//! What must hold between lifetimes that come from outside: it has to be known. rustc: `check_universal_regions`, and
//! `report_region_error` for the words.
use super::regions::{Outside, Region, Regions, Why};
use super::{Need, Seen, Shared};
use crate::steps::Spot;
use crate::{Found, What};
use derust_body::code::{Code, LocalId, Place};
use derust_body::door::Door;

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
    let mut told = seen.known.clone();
    for (from, is) in &outside {
        if *is == Outside::Static {
            continue;
        }
        let reached = Regions::<W>::reached(&next_of, *from);
        for (shorter, what) in outside.iter().filter(|(region, _)| reached.contains(region)) {
            if is_known(&seen.known, *from, *shorter) {
                continue;
            }
            // Of one that each call of a closure chooses, one that it is known to outlive answers for it, as `'a` for
            // `'x` in `|v: &'a A<'x>|`. rustc: `non_local_lower_bound`.
            let is_chosen = matches!(is, Outside::Any | Outside::Bound);
            let is_shorter = |(of, is): &&(Region, Outside)| {
                matches!(is, Outside::Around | Outside::Named(_)) && is_known(&seen.known, *from, *of)
            };
            let longer = match outside.iter().find(is_shorter).filter(|_| f > 0 && is_chosen) {
                Some((of, _)) => Some(*of),
                None => (f > 0 && !is_chosen).then_some(*from),
            };
            if let Some(longer) = longer {
                // One that each call chooses has no name out there. In its place stands one that is known to be longer,
                // as `'e` in `for<'s> Fn(&'s Scope<'s, 'e>)`, or else `'static`. rustc: `non_local_upper_bound`.
                let is_any = matches!(what, Outside::Any | Outside::Bound);
                let is_longer = |(of, is): &&(Region, Outside)| {
                    matches!(is, Outside::Around | Outside::Named(_)) && is_known(&seen.known, *of, *shorter)
                };
                let shorter = match outside.iter().find(is_longer).filter(|_| is_any) {
                    Some((longer, _)) => *longer,
                    None if is_any => Region(0),
                    None => *shorter,
                };
                // Of many that are all alike only a chain is told.
                if is_known(&told, longer, shorter) {
                    continue;
                }
                told.push((longer, shorter));
                let (Some(longer), Some(term)) = (r.term_of(longer), r.term_of(shorter)) else {
                    continue;
                };
                let (why, spot) = blame(r, seen, *from, shorter, is_any);
                needs.push(Need { longer, shorter: term, why, spot: spot.found(code) });
                continue;
            }
            let (why, spot) = blame(r, seen, *from, *shorter, false);
            // TODO what is known of lifetimes where a constant stands is not told.
            if !seen.is_fn {
                continue;
            }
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
            let lives = |longer: &Region, all: &[Region]| {
                let mut longer: Vec<Region> = std::iter::once(*longer)
                    .chain(Regions::<W>::reached(&next_of, *longer))
                    .collect();
                longer.retain(|region| outside.iter().any(|(of, _)| of == region));
                all.iter()
                    .all(|to| longer.iter().any(|longer| is_known(&seen.known, *longer, *to)))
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

/// Why the first has to live as long as the second, and where the text says so.
fn blame<W: Door>(r: &Regions<W>, seen: &Seen, from: Region, to: Region, is_any: bool) -> (Why, Spot) {
    let is_it = |region: Region| {
        region == to
            || is_any
                && r.outside
                    .iter()
                    .any(|(of, is)| *of == region && matches!(is, Outside::Any | Outside::Bound))
    };
    let path = r.path(from, is_it);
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

/// Whether the first is known to live as long as the second.
fn is_known(known: &[(Region, Region)], longer: Region, shorter: Region) -> bool {
    let mut reached = vec![longer];
    let mut next = 0;
    while let Some(at) = reached.get(next).copied() {
        next += 1;
        // Whatever lives for ever lives as long as anything.
        if at == shorter || at == Region(0) {
            return true;
        }
        for (_, to) in known.iter().filter(|(from, _)| *from == at) {
            if !reached.contains(to) {
                reached.push(*to)
            }
        }
    }
    false
}
