//! Worlds of real crates, as rustc described them, with what rustc asked about them.
use crate::{project::*, template::*};
use derust_traits::{items::Items, known::*};
use derust_traits_world::{asked, asked::From, World};
use rustc_hash::FxHashSet;
use std::{collections::BTreeMap, path::Path, sync::Arc};

/// The world of these crates and all that they use, and the questions about each of its items as a body.
pub fn project(folder: &Path, crates: &[String]) -> (Arc<Template>, Arc<Asked>) {
    let all = all_in(folder);
    let crates = if crates == ["all"] { &all } else { crates };
    let world = match crates {
        // With std alone a fresh start is quick.
        [one] => World::read_one(folder, one),
        _ => World::read_all(folder),
    };
    let mut world = world.expect("the files of the world");
    // By the item in which they are asked, and whether code was made there.
    let mut bodies: BTreeMap<(u32, bool), Vec<Goal>> = BTreeMap::new();
    for name in crates {
        for from in From::ALL {
            if !folder.join(format!("{name}.{}.old", from.suffix())).exists() {
                continue;
            }
            let asked = world.read_asked(folder, name, from).expect("a file of questions");
            for question in &asked.questions {
                let is_code = question.asker == asked::Asker::Code;
                let goals = bodies.entry((question.within.0, is_code)).or_default();
                let mode = if is_code { Mode::Code } else { Mode::Check };
                goals.push(Goal {
                    term: question.goal,
                    open_from: u32::MAX,
                    mode,
                    lifetimes: goals.len() % 4 == 0,
                    is_quick: goals.len() % 4 == 1,
                });
            }
        }
    }
    let bodies = bodies
        .into_iter()
        .map(|((item, is_code), goals)| Body { within: (!is_code).then_some(item), goals })
        .collect();
    let template = Template::new(world);
    // What is behind them comes from facts, though it is always the same.
    let hidden = template.rows.iter().filter_map(|(place, row)| match (place, row) {
        (Place::Opaque(item), Row::Opaque(x)) if item % 2 == 0 => {
            Some(Hidden { opaque: *item, goals: vec![], otherwise: x.hidden?.written })
        }
        _ => None,
    });
    let hidden = hidden.collect();
    (Arc::new(template), Arc::new(Asked { bodies, hidden, pairs: vec![] }))
}

/// All crates of which there are questions.
fn all_in(folder: &Path) -> Vec<String> {
    let files = std::fs::read_dir(folder).expect("the folder with the data");
    let names = files.filter_map(|file| file.ok()?.file_name().into_string().ok());
    let mut all: Vec<String> = names
        .filter_map(|name| name.strip_suffix(".play.old").map(String::from))
        .collect();
    all.sort();
    all
}
/// The rows that the answers are about: an edit of any other would mostly change nothing.
pub fn places_in_use(project: &Project) -> Vec<Place> {
    let lab = &project.world.lab;
    let (template, terms) = (&lab.template, lab.terms());
    let mut items = FxHashSet::default();
    let mut places = FxHashSet::default();
    for known in &lab.tables.known {
        known.each(|_, answer| {
            if let Some(Source::Impl(id)) = answer.found().and_then(|found| found.by) {
                places.insert(Place::Impl(lab.impl_of_template(id)));
            }
            let mut todo = vec![answer.goal];
            while let Some(term) = todo.pop() {
                items.extend(item_of(terms.kind(term)));
                todo.extend(terms.children(term));
            }
        });
    }
    let items: FxHashSet<u32> = items.into_iter().map(|item| lab.items.back(item)).collect();
    let of_items = template.rows.keys().filter(|place| match place {
        Place::Bounds(item) => items.contains(item) || template.rows.contains_key(&Place::Function(*item)),
        place => place
            .item()
            .is_some_and(|item| items.contains(&item) && !template.fixed.contains(&item)),
    });
    places.extend(of_items);
    let mut places: Vec<Place> = places.into_iter().collect();
    places.sort();
    places
}
