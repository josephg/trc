//! Where a variable is surely empty, though a drop with a flag still comes. rustc: `MaybeInitializedPlaces`, which
//! `trace::LivenessContext` asks for each place at which a drop would keep something alive.
use super::conflicts::{Access, Event};
use super::regions::VarId;
use derust_body::code::LocalId;
use rustc_hash::{FxHashMap, FxHashSet};
use solve::log::Log;

/// The variables that are moved as a whole on some way to their drop, with what happens to them in the order of places.
fn moved_and_dropped(events: &[Event]) -> FxHashMap<LocalId, Vec<(u32, bool)>> {
    let of = |access: Access| {
        let those = events
            .iter()
            .filter(move |event| event.access == access && event.place.len == 0);
        those.map(|event| event.place.local).collect::<FxHashSet<_>>()
    };
    let moved = of(Access::Moved);
    let mut found: FxHashMap<LocalId, Vec<(u32, bool)>> = FxHashMap::default();
    if moved.is_empty() {
        return found;
    }
    let dropped = of(Access::Dropped);
    for event in events {
        let local = event.place.local;
        if !moved.contains(&local) || !dropped.contains(&local) {
            continue;
        }
        let has_value = match event.access {
            Access::Assigned => true,
            Access::Moved | Access::Ended if event.place.len == 0 => false,
            _ => continue,
        };
        found.entry(local).or_default().push((event.at.0, has_value))
    }
    found
}

/// The drops of what may be moved keep nothing alive on the ways on which it was. `var`: what stands for the drops of a
/// variable, and whether that has a value from the start.
pub fn cut_ways(events: &[Event], log: &mut Log, var: impl Fn(LocalId) -> Option<(VarId, bool)>) {
    let changes = moved_and_dropped(events);
    if changes.is_empty() {
        return;
    }
    let mut before: Vec<Vec<u32>> = vec![vec![]; log.blocks.len()];
    for block in 0..log.blocks.len() as u32 - 1 {
        for next in log.succ_of(block) {
            before[*next as usize].push(block)
        }
    }
    for (local, changes) in changes {
        let Some((var, is_param)) = var(local) else { continue };
        // By block: whether it has a value where the block ends, if something happens to it there.
        let mut last: FxHashMap<u32, bool> = FxHashMap::default();
        if is_param {
            last.insert(0, true);
        }
        last.extend(changes.iter().map(|(at, has_value)| (log.block_of(*at), *has_value)));
        let mut may_have: FxHashSet<u32> = FxHashSet::default();
        let mut todo: Vec<u32> = last.iter().filter(|(_, has)| **has).map(|(block, _)| *block).collect();
        while let Some(block) = todo.pop() {
            if may_have.insert(block) {
                todo.extend(log.succ_of(block).iter().filter(|next| last.get(next) != Some(&false)))
            }
        }
        // Back from the drops, as far as there may be a value: where there is none any more, nobody needs what it had.
        let drops = events
            .iter()
            .filter(|event| event.access == Access::Dropped && event.place.local == local);
        let mut todo: Vec<u32> = drops.map(|event| log.block_of(event.at.0)).collect();
        let mut seen: FxHashSet<u32> = todo.iter().copied().collect();
        let mut empty: Vec<u32> = vec![];
        while let Some(block) = todo.pop() {
            for &from in &before[block as usize] {
                if !seen.insert(from) {
                    continue;
                }
                if may_have.contains(&from) {
                    todo.push(from)
                } else {
                    empty.push(log.places(from).1)
                }
            }
        }
        empty.sort_unstable();
        log.gone_too(var.0, &empty)
    }
}
