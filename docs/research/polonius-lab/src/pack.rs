//! polab pack OUT.pol DIR..: from rustc's facts (-Znll-facts) and its dump of the location-sensitive analysis (-Zdump-mir=polonius) to `Body`.
//! DIR has `facts/NAME/*.facts`, `dump/*.html` and perhaps `errors` (lines "off|next FILE:LINE").
use crate::input::*;
use crate::reference::Points;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

fn rows(dir: &Path, name: &str) -> Vec<Vec<String>> {
    let text = fs::read_to_string(dir.join(format!("{name}.facts"))).unwrap_or_default();
    text.lines().map(|l| l.split('\t').map(|c| c.trim_matches('"').to_string()).collect()).collect()
}

fn digits(s: &str) -> u32 {
    let s = s.trim_start_matches(|c: char| !c.is_ascii_digit());
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    s[..end].parse().unwrap()
}

/// `..bb4[2]..` as (4, 2).
fn place(s: &str) -> (u32, u32) {
    let s = &s[s.find("bb").unwrap() + 2..];
    (digits(s), digits(&s[s.find('[').unwrap()..]))
}

/// A set of points. Large bodies have hundreds of regions alive at tens of thousands of points.
#[derive(Clone, Default, PartialEq)]
struct Bits(Vec<u64>);

impl Bits {
    fn insert(&mut self, p: u32) {
        let word = p as usize / 64;
        if self.0.len() <= word {
            self.0.resize(word + 1, 0);
        }
        self.0[word] |= 1 << (p % 64);
    }
    fn contains(&self, p: u32) -> bool {
        self.0.get(p as usize / 64).is_some_and(|w| w >> (p % 64) & 1 != 0)
    }
    fn len(&self) -> usize {
        self.0.iter().map(|w| w.count_ones() as usize).sum()
    }
}

/// The points that rustc prints as `{bb0[4..=6], bb1[0], '?1}`.
fn ranges(s: &str, base: &[u32], set: &mut Bits) {
    for x in s.split("bb").skip(1) {
        // A named lifetime may have `bb` in it.
        let Some((block, rest)) = x.split_once('[') else { continue };
        let Ok(block) = block.parse::<usize>() else { continue };
        let inside = &rest[..rest.find(']').unwrap()];
        let (lo, hi) = match inside.split_once("..=") {
            Some((l, h)) => (digits(l), digits(h)),
            None => (digits(inside), digits(inside)),
        };
        (lo..=hi).for_each(|i| set.insert(base[block] + i));
    }
}

/// What the dump says.
#[derive(Default)]
struct Dump {
    values: HashMap<u32, Bits>,
    /// Regions whose value has the end of a region that the caller chose.
    outlive_caller: HashSet<u32>,
    live: HashMap<u32, Bits>,
    always: Vec<(u32, u32)>,
    here: Vec<(u32, u32, u32)>, // point, from, to
    traces: Vec<Vec<(u32, u32, bool)>>, // of each loan: region, point, live there
    /// Steps between regions at one point that the walk took; those that are in no list come from type tests, and only Polonius has them (`TEST`).
    steps: HashSet<(u32, u32, u32)>, // point, from, to
    lines: Option<(u32, u32)>,
    /// The block whose code is being read.
    block: u32,
    /// An `async` body. It cannot be moved once it runs, so loans of its variables may live across a `yield`.
    is_async: bool,
    /// Blocks after a `yield`, once for each that leads there.
    resumed: Vec<u32>,
    /// Blocks that end the body: every loan of a local variable has a conflict there.
    exits: Vec<u32>,
}

fn read_dump(path: &Path, base: &[u32]) -> Dump {
    let text = std::io::BufReader::new(fs::File::open(path).unwrap());
    let mut d = Dump::default();
    let at = |s: &str| {
        let (b, i) = place(s);
        base[b as usize] + i
    };
    let mut in_code = false;
    let mut current = 0;
    for line in std::io::BufRead::lines(text) {
        let line = &line.unwrap();
        if line.contains("<pre><code>") {
            in_code = true;
        }
        if line.contains("</code></pre>") {
            in_code = false;
        }
        if in_code {
            let line = line.replace("&#39;", "'").replace("&gt;", ">").replace("&lt;", "<").replace("&amp;", "&");
            read_code(&line, base, &mut d, &at);
        } else if line.starts_with("<div>Trace for loan L") {
            let l = digits(line) as usize;
            d.traces.resize(d.traces.len().max(l + 1), vec![]);
            current = l;
        } else if line.starts_with("/ at <code>") {
            let (p, rest) = line.split_once("</code>: <code>'").unwrap();
            d.traces[current].push((digits(rest), at(p), !rest.contains("not live")));
        }
    }
    d
}

fn read_code(line: &str, base: &[u32], d: &mut Dump, at: &dyn Fn(&str) -> u32) {
    if let Some(rest) = line.strip_prefix("| '?") {
        let region = digits(rest);
        if let Some((from, to)) = rest.split_once(" -> '?") {
            if from.contains(" at bb") && at(from) == at(to) && region != digits(to) {
                d.steps.insert((at(from), region, digits(to)));
            }
        } else if let Some(i) = rest.find(" live at {") {
            ranges(&rest[i..], base, d.live.entry(region).or_default());
        } else if let Some(i) = rest.find(" due to ") {
            let target = digits(&rest[rest.find(": '?").unwrap()..i]);
            if let Some(k) = rest.find(" at Single(bb") {
                d.here.push((at(&rest[k..]), region, target));
            } else if rest.contains(" at All(") {
                d.always.push((region, target));
            } else {
                panic!("{line}");
            }
        } else if rest.contains(" | U") && rest.contains('{') {
            let value = &rest[rest.find('{').unwrap()..];
            ranges(value, base, d.values.entry(region).or_default());
            if value.contains('\'') {
                d.outlive_caller.insert(region);
            }
        }
    } else if !line.starts_with('|') {
        let code = line.trim_start();
        if code.starts_with("bb") && code.ends_with('{') {
            d.block = digits(code);
        } else if line.starts_with("fn ") {
            d.is_async = line.contains("(_1: {async ") || line.contains("(_1: Pin<&mut {async ");
        } else if let (true, Some(i)) = (code.contains(" = yield("), code.find("[resume: bb")) {
            d.resumed.push(digits(&code[i..]));
        } else if ["return;", "resume;", "coroutine_drop;"].iter().any(|x| code.starts_with(x)) {
            d.exits.push(d.block);
        }
        // Lines of the source, from the comments `in scope 0 at t.rs:8:17: 8:18`.
        if let Some(i) = line.find("scope ") {
            let mut parts = line[i..].split(':').skip(1);
            if let Some(Ok(l)) = parts.next().map(|x| x.parse::<u32>()) {
                let (a, b) = d.lines.unwrap_or((l, l));
                d.lines = Some((a.min(l), b.max(l)));
            }
        }
    }
}

struct Raw {
    body: Body,
    lines: Option<(u32, u32)>,
}

#[derive(Default)]
struct Counts {
    bodies: usize,
    no_dump: usize,
    live_checked: usize,
    unlisted: usize,
    never_live: usize,
    live_wrong: usize,
    yields: usize,
}

fn one(facts: &Path, dump: &Path, name: &str, n: &mut Counts) -> Option<Raw> {
    // Points: block by block.
    let mut len: BTreeMap<u32, u32> = BTreeMap::new();
    let mut edges = BTreeSet::new();
    for r in rows(facts, "cfg_edge") {
        let (x, y) = (place(&r[0]), place(&r[1]));
        for (b, i) in [x, y] {
            let l = len.entry(b).or_default();
            *l = (*l).max(i + 1);
        }
        if r[0].starts_with("Mid") && (x.0 != y.0 || y.1 != x.1 + 1) {
            edges.insert((x.0, y.0));
        }
    }
    let count = len.keys().last().map_or(0, |b| b + 1);
    if count == 0 {
        return None;
    }
    let mut base = vec![0];
    for b in 0..count {
        base.push(base[b as usize] + len.get(&b).copied().unwrap_or(1));
    }
    let d = read_dump(dump, &base);
    let listed: HashSet<(u32, u32)> = d.here.iter().map(|x| (x.1, x.2)).chain(d.always.iter().copied()).collect();
    let mut more: Vec<_> = d.steps.iter().filter(|x| !listed.contains(&(x.1, x.2))).copied().collect();
    more.sort();
    n.unlisted += more.len();
    n.bodies += 1;
    let at = |s: &str| {
        let (b, i) = place(s);
        base[b as usize] + i
    };
    let mut body = Body { name: name.to_string(), points: base[count as usize], errors: [2, 2], ..Body::default() };

    // Variables: one for the uses, and one for the drops where they keep fewer regions alive.
    let mut use_regions: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut drop_regions = use_regions.clone();
    for (f, m) in [("use_of_var_derefs_origin", &mut use_regions), ("drop_of_var_derefs_origin", &mut drop_regions)] {
        for r in rows(facts, f) {
            m.entry(digits(&r[0])).or_default().insert(digits(&r[1]));
        }
    }
    // Some regions of an `impl Trait` do not live as long as the variable. The facts list them, the dump knows.
    // A region that is not in the list of those alive somewhere is one of them, if the walk came to it or if it outlives nothing that the
    // caller chose: rustc works out only for these last ones later, when the walk comes by, where they are alive.
    let visited: HashSet<u32> = d.traces.iter().flatten().map(|x| x.0).collect();
    for list in use_regions.values_mut().chain(drop_regions.values_mut()) {
        let old = list.len();
        list.retain(|o| d.live.contains_key(o) || !visited.contains(o) && d.outlive_caller.contains(o));
        n.never_live += old - list.len();
    }
    let mut events: Vec<(u32, u32, u32, u32, u32)> = vec![]; // point, order, kind, a, b
    let mut regions = 0;
    let mut var_ids: BTreeMap<(u32, bool), u32> = BTreeMap::new();
    let mut lists: Vec<Vec<u32>> = vec![];
    let mut var = |v: u32, drop: bool| -> Option<u32> {
        let list = if drop { drop_regions.get(&v)? } else { use_regions.get(&v)? };
        let next = var_ids.len() as u32;
        let id = *var_ids.entry((v, drop)).or_insert(next);
        if id == next {
            lists.push(list.iter().copied().collect());
        }
        Some(id)
    };
    let mut paths = HashMap::new();
    for r in rows(facts, "path_is_var") {
        paths.insert(r[0].clone(), digits(&r[1]));
    }
    for r in rows(facts, "var_used_at") {
        if let Some(v) = var(digits(&r[0]), false) {
            events.push((at(&r[1]), 1, USE, v, 0));
        }
    }
    for r in rows(facts, "var_dropped_at") {
        let (v, p) = (digits(&r[0]), at(&r[1]));
        let Some(list) = drop_regions.get(&v) else { continue };
        // The facts also have drops of variables that were moved away; rustc knows better and so does a compiler.
        let known: Vec<bool> = list.iter().filter_map(|o| d.live.get(o)).map(|s| s.contains(p)).collect();
        if known.is_empty() || known.iter().any(|x| *x) {
            let v = var(v, true).unwrap();
            events.push((p, 1, USE, v, 0));
        }
    }
    for r in rows(facts, "var_defined_at") {
        for drop in [false, true] {
            if let Some(v) = var(digits(&r[0]), drop) {
                events.push((at(&r[1]), 5, DEF, v, 0));
            }
        }
    }
    for r in rows(facts, "path_moved_at_base") {
        if let (Some(v), true) = (paths.get(&r[0]), r[1].starts_with("Mid")) {
            if let Some(v) = var(*v, true) {
                events.push((at(&r[1]), 5, DEF, v, 0));
            }
        }
    }

    let mut same = HashMap::new();
    for r in rows(facts, "loan_issued_at") {
        let (l, o) = (digits(&r[1]), digits(&r[0]));
        body.loans = body.loans.max(l + 1);
        regions = regions.max(o + 1);
        same.insert(l, (o, at(&r[2])));
        events.push((at(&r[2]), 2, LOAN, l, o));
    }
    let mut conflicts: Vec<(u32, u32)> = rows(facts, "loan_invalidated_at").iter().map(|r| (at(&r[0]), digits(&r[1]))).collect();
    n.yields += after_yields(&mut conflicts, &d, &base);
    events.extend(conflicts.iter().map(|c| (c.0, 0, CONFLICT, c.1, 0)));
    for r in rows(facts, "loan_killed_at") {
        events.push((at(&r[1]), 4, KILL, digits(&r[0]), 0));
    }
    events.retain(|e| (e.2 != CONFLICT && e.2 != KILL) || same.contains_key(&e.3));
    for (p, a, b) in &d.here {
        if a != b {
            events.push((*p, 3, REL, *a, *b));
        }
    }
    events.extend(more.iter().map(|(p, a, b)| (*p, 3, TEST, *a, *b)));
    let mut seen = HashSet::new();
    events.retain(|e| seen.insert(*e));
    events.sort_by_key(|e| (e.0, e.1)); // stable: relations stay in rustc's order
    let mut always = BTreeSet::new();
    always.extend(d.always.iter().filter(|x| x.0 != x.1).copied());
    body.always = always.into_iter().collect();

    // Tables.
    body.var_start.push(0);
    for l in &lists {
        body.var_regions.extend(l);
        body.var_start.push(body.var_regions.len() as u32);
    }
    let named = body.always.iter().chain(d.here.iter().chain(&more).map(|x| (x.1, x.2)).collect::<Vec<_>>().iter()).flat_map(|x| [x.0, x.1]).max();
    regions = regions.max(named.map_or(0, |x| x + 1)).max(body.var_regions.iter().max().map_or(0, |x| x + 1));
    let universal: Vec<u32> = rows(facts, "universal_region").iter().map(|r| digits(&r[0])).collect();
    regions = regions.max(universal.iter().max().map_or(0, |x| x + 1));
    body.flags = vec![FORWARD | BACKWARD; regions as usize];
    for (p, _, kind, a, b) in &events {
        body.events.push(Event { point: *p, kind: *kind, a: *a, b: *b });
    }
    let mut first = 0u32;
    for b in 0..count {
        let end = body.events.partition_point(|e| e.point < base[b as usize + 1]) as u32;
        let s = body.succ.len() as u32;
        body.succ.extend(edges.range((b, 0)..(b + 1, 0)).map(|e| e.1));
        body.blocks.push(Block { first: base[b as usize], start: first, end, succ_start: s, succ_end: body.succ.len() as u32 });
        first = end;
    }

    directions(&mut body, &d);
    for o in &universal {
        body.flags[*o as usize] = UNIVERSAL | FORWARD;
    }
    // Others are alive everywhere, though no caller chose them.
    for (o, points) in &d.live {
        if points.len() == body.points as usize && (*o as usize) < body.flags.len() {
            body.flags[*o as usize] |= UNIVERSAL;
        }
    }
    // Where a variable was moved away, a drop further on does not keep it alive; rustc asks at the end of each block.
    let drops: Vec<u32> = var_ids.iter().filter(|x| x.0 .1).map(|x| *x.1).collect();
    end_drops(&mut body, &drops, &d);
    check_live(&body, &d, n);

    // What follows from rustc's sets.
    let graph = Points::new(&body);
    for l in same.keys() {
        let (region, p) = same[l];
        let empty = Bits::default();
        let value = d.values.get(&region).unwrap_or(&empty);
        body.nll.extend(graph.walk(&body, *l, p, &|q| value.contains(q)));
        let live: HashSet<u32> = d.traces.get(*l as usize).map_or(vec![], |t| t.clone()).iter().filter(|x| x.2).map(|x| x.1).collect();
        body.alpha.extend(graph.walk(&body, *l, p, &|q| live.contains(&q)));
    }
    body.nll.sort();
    body.alpha.sort();
    Some(Raw { body: crate::order::reorder(&body), lines: d.lines })
}

/// Which ways a region carries loans in time, from where rustc's walk did not go. Where it cannot be told, it made no difference.
/// The facts have a conflict at each `yield` for each loan of a local variable. rustc itself asks for that only where the coroutine can be moved,
/// which an `async` body cannot. Takes out one for each, so that another conflict at the same place stays.
fn after_yields(conflicts: &mut Vec<(u32, u32)>, d: &Dump, base: &[u32]) -> usize {
    if !d.is_async {
        return 0;
    }
    let old = conflicts.len();
    let ends: HashSet<u32> = d.exits.iter().map(|b| base[*b as usize + 1] - 1).collect();
    let local: HashSet<u32> = conflicts.iter().filter(|c| ends.contains(&c.0)).map(|c| c.1).collect();
    for b in &d.resumed {
        for l in &local {
            if let Some(i) = conflicts.iter().position(|c| *c == (base[*b as usize], *l)) {
                conflicts.swap_remove(i);
            }
        }
    }
    old - conflicts.len()
}

fn directions(body: &mut Body, d: &Dump) {
    let graph = Points::new(body);
    for t in &d.traces {
        let nodes: HashSet<(u32, u32)> = t.iter().map(|x| (x.0, x.1)).collect();
        for (o, p, live) in t {
            for q in &graph.succ[*p as usize] {
                if d.live.get(o).is_some_and(|s| s.contains(*q)) && !nodes.contains(&(*o, *q)) {
                    body.flags[*o as usize] &= !FORWARD;
                }
            }
            for q in &graph.pred[*p as usize] {
                if *live && !nodes.contains(&(*o, *q)) {
                    body.flags[*o as usize] &= !BACKWARD;
                }
            }
        }
    }
}

fn end_drops(b: &mut Body, drops: &[u32], d: &Dump) {
    let live = crate::reference::region_live(b, &Points::new(b));
    let mut more = vec![];
    for x in 0..b.blocks.len() {
        let p = b.points_of(x).end - 1;
        for v in drops {
            let gone = |o: &u32| live[*o as usize][p as usize] && d.live.get(o).is_some_and(|s| !s.contains(p));
            if b.regions_of(*v).iter().any(gone) && !b.events.contains(&Event { point: p, kind: DEF, a: *v, b: 0 }) {
                more.push(Event { point: p, kind: DEF, a: *v, b: 0 });
            }
        }
    }
    b.events.extend(more);
    b.events.sort_by_key(|e| e.point); // stable: they come last at their place
    for x in 0..b.blocks.len() {
        let range = b.points_of(x);
        b.blocks[x].start = b.events.partition_point(|e| e.point < range.start) as u32;
        b.blocks[x].end = b.events.partition_point(|e| e.point < range.end) as u32;
    }
}

/// Is the liveness that follows from our events the one of rustc?
fn check_live(b: &Body, d: &Dump, n: &mut Counts) {
    let live = crate::reference::region_live(b, &Points::new(b));
    let of_var: HashSet<u32> = b.var_regions.iter().copied().collect();
    for (o, points) in &d.live {
        if !of_var.contains(o) || b.flags[*o as usize] & UNIVERSAL != 0 {
            continue;
        }
        n.live_checked += 1;
        let ours = |p: &u32| live[*o as usize][*p as usize];
        if (0..b.points).any(|p| ours(&p) != points.contains(p)) {
            n.live_wrong += 1;
            if std::env::var("SHOW").is_ok() {
                let more: Vec<u32> = (0..b.points).filter(|p| ours(p) && !points.contains(*p)).collect();
                let less: Vec<u32> = (0..b.points).filter(|p| !ours(p) && points.contains(*p)).collect();
                eprintln!("live {} region {o}: we have more {:?} less {:?}", b.name, &more[..more.len().min(8)], &less[..less.len().min(8)]);
            }
        }
    }
}

/// Errors of rustc by the innermost body around their line.
fn errors(dir: &Path, raw: &mut [Raw]) {
    let Ok(text) = fs::read_to_string(dir.join("errors")) else { return };
    raw.iter_mut().for_each(|r| r.body.errors = [0, 0]);
    for line in text.lines() {
        let (mode, line) = line.split_once(' ').unwrap();
        let line: u32 = line.trim().parse().unwrap();
        let around = |r: &&mut Raw| r.lines.is_some_and(|(a, b)| a <= line && line <= b);
        match raw.iter_mut().filter(around).min_by_key(|r| r.lines.map(|(a, b)| b - a)) {
            Some(r) => r.body.errors[(mode == "next") as usize] = 1,
            None => println!("{}: no body has line {line} ({mode})", dir.display()),
        }
    }
}

pub fn main(out: &str, dirs: &[String]) {
    let mut all = vec![];
    let mut n = Counts::default();
    for dir in dirs {
        let dir = Path::new(dir);
        let krate = dir.file_name().unwrap().to_str().unwrap();
        let mut dumps = HashMap::new();
        for e in fs::read_dir(dir.join("dump")).into_iter().flatten() {
            let path = e.unwrap().path();
            let file = path.file_name().unwrap().to_str().unwrap().to_string();
            if let Some(i) = file.find(".-------.polonius") {
                dumps.insert(file[file.find('.').unwrap() + 1..i].to_string(), path.clone());
            }
        }
        let mut names: Vec<_> = fs::read_dir(dir.join("facts")).into_iter().flatten().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        let mut raw = vec![];
        for name in names {
            match dumps.get(&name) {
                Some(dump) => raw.extend(one(&dir.join("facts").join(&name), dump, &format!("{krate}/{name}"), &mut n)),
                None => n.no_dump += 1,
            }
        }
        errors(dir, &mut raw);
        all.extend(raw.into_iter().map(|r| r.body));
    }
    println!("{out}: {} bodies, {} without a dump; liveness of {} regions compared, {} differ; {} relations not listed, {} regions of variables never alive, {} conflicts at yields of async left out", n.bodies, n.no_dump, n.live_checked, n.live_wrong, n.unlisted, n.never_live, n.yields);
    save(out, &all);
}
