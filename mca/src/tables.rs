//! Reads the models in data/, which tools/tables.py makes of LLVM's (see NOTICE).

use crate::model::{
    Advance, Choice, Class, ClassId, Condition, Costs, File, FileClass, Fix, IdiomKind, IdiomRule, Latency, Model,
    Need, RegisterKind, Resource, ResourceId, Units, WriteKind,
};
use crate::registers::Reg;
use crate::sim::resources::masks;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::rc::Rc;

struct Source {
    name: &'static str,
    text: &'static str,
}

macro_rules! sources {
    ($($name:literal)*) => { [$(Source { name: $name, text: include_str!(concat!("../data/", $name, ".txt")) }),*] };
}

static SOURCES: [Source; 7] = sources!["haswell" "skylake" "icelake-client" "alderlake" "znver2" "znver3" "znver4"];

/// The model of LLVM for the processor. None: there is none.
pub fn llvm_model(name: &str) -> Option<Model> {
    let source = SOURCES.iter().find(|x| x.name == name)?;
    let mut model = Model {
        name: name.to_string(),
        dispatch: 0,
        reorder_buffer: 0,
        retire: None,
        loads: None,
        stores: None,
        resources: vec![],
        register_files: vec![],
        classes: HashMap::new(),
        idioms: HashMap::new(),
        named: HashMap::new(),
        fixes: HashMap::new(),
        masks: OnceCell::new(),
    };
    for line in source.text.lines().filter(|x| !x.starts_with('#')) {
        read_line(&mut model, line).unwrap_or_else(|| panic!("data/{name}.txt: {line}"));
    }
    Some(model)
}

/// `-` for nothing.
fn optional(text: &str) -> Option<Option<u32>> {
    if text == "-" {
        Some(None)
    } else {
        text.parse().ok().map(Some)
    }
}

fn listed(text: &str) -> impl Iterator<Item = &str> {
    text.split(',').filter(|x| *x != "-")
}

fn numbers<T: std::str::FromStr>(text: &str) -> Option<Vec<T>> {
    listed(text).map(|x| x.parse().ok()).collect()
}

fn kind(text: &str) -> Option<Option<WriteKind>> {
    if text == "-" {
        Some(None)
    } else {
        text.parse().ok().map(|x| Some(WriteKind(x)))
    }
}

fn read_line(model: &mut Model, line: &str) -> Option<()> {
    let fields: Vec<&str> = line.split(' ').collect();
    match fields[..] {
        ["cpu", dispatch, reorder, retire, loads, stores] => {
            model.dispatch = dispatch.parse().ok()?;
            model.reorder_buffer = reorder.parse().ok()?;
            model.retire = optional(retire)?;
            model.loads = optional(loads)?;
            model.stores = optional(stores)?;
        }
        ["resource", name, units, buffer, parent, members] => {
            let parent = if parent == "-" {
                None
            } else {
                Some(ResourceId(parent.parse().ok()?))
            };
            let members = numbers(members)?.into_iter().map(ResourceId).collect();
            let (units, buffer) = (units.parse().ok()?, optional(buffer)?);
            model
                .resources
                .push(Resource { name: name.to_string(), units, parent, buffer, members });
        }
        ["file", size, moves, only_zeros, ref classes @ ..] => {
            let classes = classes.iter().map(|x| {
                let [name, cost, moves] = x.split(':').collect::<Vec<_>>()[..].try_into().ok()?;
                let kind = RegisterKind::from_llvm(name)?;
                Some(FileClass { kind, cost: cost.parse().ok()?, can_eliminate_moves: moves == "1" })
            });
            model.register_files.push(File {
                size: size.parse().ok()?,
                moves_per_cycle: optional(moves)?,
                only_zeros_moved: only_zeros == "1",
                classes: classes.collect::<Option<_>>()?,
            });
        }
        ["costs", classes, uops, group, needs, latencies, advances] => {
            let needs = listed(needs).map(|x| {
                let (resource, cycles) = x.split_once('*')?;
                Some(Need { resource: ResourceId(resource.parse().ok()?), cycles: cycles.parse().ok()? })
            });
            let latencies = listed(latencies).map(|x| {
                let (cycles, of) = x.split_once('@')?;
                Some(Latency { cycles: cycles.parse().ok()?, kind: kind(of)? })
            });
            let advances = listed(advances).map(|x| {
                let [operand, of, cycles] = x.split(':').collect::<Vec<_>>()[..].try_into().ok()?;
                Some(Advance { operand: operand.parse().ok()?, kind: kind(of)?, cycles: cycles.parse().ok()? })
            });
            let costs = Rc::new(Costs {
                uops: uops.parse().ok()?,
                begins_group: group.contains('b'),
                ends_group: group.contains('e'),
                needs: needs.collect::<Option<_>>()?,
                latencies: latencies.collect::<Option<_>>()?,
                advances: Rc::new(advances.collect::<Option<_>>()?),
            });
            for class in numbers(classes)? {
                model.classes.insert(ClassId(class), Class::Plain(costs.clone()));
            }
        }
        ["depends", class, ref choices @ ..] => {
            let choices = choices.iter().map(|x| {
                let (when, class) = x.rsplit_once('?')?;
                Some(Choice { when: condition(when)?, class: ClassId(class.parse().ok()?) })
            });
            model
                .classes
                .insert(ClassId(class.parse().ok()?), Class::Depends(choices.collect::<Option<_>>()?));
        }
        ["named", name, class] => {
            model.named.insert(name.to_string(), ClassId(class.parse().ok()?));
        }
        ["idiom", what, when, operands, ref names @ ..] => {
            let kind = match what {
                "zero" => IdiomKind::Zero,
                "breaking" => IdiomKind::Breaking,
                "move" => IdiomKind::Move,
                _ => return None,
            };
            let rule = IdiomRule { kind, when: condition(when)?, operands: numbers(operands)? };
            for name in names {
                model.idioms.entry(name.to_string()).or_default().push(rule.clone());
            }
        }
        _ => return None,
    }
    Some(())
}

/// Of data/corrections.txt what is for this processor.
pub fn add_fixes(model: &mut Model, name: &str) {
    for line in include_str!("../data/corrections.txt")
        .lines()
        .filter(|x| !x.starts_with('#') && !x.is_empty())
    {
        read_fix(model, name, line).unwrap_or_else(|| panic!("data/corrections.txt: {line}"));
    }
}

/// `znver4,znver5 uops=1 latency=2 units=Zn4FPVShuf01*1 VPSHUFBYrr VPSHUFBYrm`
fn read_fix(model: &mut Model, processor: &str, line: &str) -> Option<()> {
    let (code, _source) = line.split_once(" #")?;
    let mut words = code.split_whitespace();
    if !words.next()?.split(',').any(|x| x == processor) {
        return Some(());
    }
    let mut fix = Fix::default();
    for word in words {
        match word.split_once('=') {
            None => {
                model.fixes.insert(word.to_string(), fix.clone());
            }
            Some(("uops", n)) => fix.uops = Some(n.parse().ok()?),
            Some(("latency", some)) => fix.latencies = numbers(some)?,
            Some(("units", "half")) => fix.units = Some(Units::Half),
            Some(("units", some)) => {
                let mut needs = vec![];
                for unit in listed(some) {
                    let (name, cycles) = unit.split_once('*')?;
                    let id = ResourceId(model.resources.iter().position(|x| x.name == name)?);
                    needs.push(Need { resource: id, cycles: cycles.parse().ok()? });
                }
                fix.units = Some(Units::These(with_schedulers(model, needs)));
            }
            Some(_) => return None,
        }
    }
    Some(())
}

/// The groups that have a scheduler count too, for each unit that is in them.
fn with_schedulers(model: &Model, mut needs: Vec<Need>) -> Vec<Need> {
    for (n, group) in masks(model)
        .iter()
        .enumerate()
        .filter(|x| x.1.is_group() && model.resources[x.0].buffer.is_some())
    {
        let is_in = |x: &&Need| {
            let units = masks(model)[x.resource.0].members();
            !units.is_empty() && group.members() & units == units
        };
        let cycles = needs.iter().filter(is_in).map(|x| x.cycles).sum();
        if cycles > 0 {
            needs.push(Need { resource: ResourceId(n), cycles });
        }
    }
    needs
}

/// `all(same(1,2),not(noreg(3)))`
fn condition(text: &str) -> Option<Condition> {
    let (condition, rest) = condition_at(text)?;
    rest.is_empty().then_some(condition)
}

fn condition_at(text: &str) -> Option<(Condition, &str)> {
    let end = text.find(|x: char| !x.is_ascii_alphabetic()).unwrap_or(text.len());
    let (name, rest) = text.split_at(end);
    if name == "always" {
        return Some((Condition::Always, rest));
    }
    let mut rest = rest.strip_prefix('(')?;
    if matches!(name, "all" | "any" | "not") {
        let mut parts = vec![];
        loop {
            let (part, after) = condition_at(rest)?;
            parts.push(part);
            if let Some(after) = after.strip_prefix(',') {
                rest = after;
                continue;
            }
            let after = after.strip_prefix(')')?;
            let whole = match name {
                "all" => Condition::All(parts),
                "any" => Condition::Any(parts),
                _ => Condition::Not(Box::new(parts.pop()?)),
            };
            return Some((whole, after));
        }
    }
    let (inner, after) = rest.split_once(')')?;
    let (first, second) = inner.split_once(',').unwrap_or((inner, "0"));
    let first = first.parse().ok()?;
    let condition = match name {
        "same" => Condition::Same(first, second.parse().ok()?),
        "is" => Condition::Is(first, second.parse().ok()?),
        "reg" => Condition::IsRegister(first),
        "noreg" => Condition::NoRegister(first),
        "named" => Condition::Named(first, Reg::from_llvm(second)?),
        _ => return None,
    };
    Some((condition, after))
}
