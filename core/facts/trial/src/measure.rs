//! What it costs, and whether there gets more and more of anything. Times are for looking at; only `long` can fail.
use crate::{
    language::front::{Disk, NameWay},
    print,
    project::{Options, Project, Report, Sizes},
    random::Rng,
    steps::{self, Change, Stop},
    typed::{edit, sources, KINDS},
};
use std::{path::Path, sync::Arc, time::Instant};

type Measured = Result<String, String>;

fn options(threads: usize) -> Options {
    let facts = derust_facts::Options { threads, ..Default::default() };
    Options { facts, names: NameWay::Patch, begins_early: false, slip: None }
}
fn start_of(folder: &Path) -> Result<Disk, String> {
    let disk = steps::read_folder(&folder.join("start"));
    if disk.files.is_empty() {
        return Err(format!("nothing is in {}/start", folder.display()));
    }
    Ok(disk)
}
fn all_files(disk: &Disk) -> Vec<Arc<str>> {
    disk.files.keys().cloned().collect()
}
/// The one that so much of the list is below.
fn at_share(list: &mut [u32], share: f64) -> u32 {
    list.sort_unstable();
    let at = (list.len().saturating_sub(1)) as f64 * share;
    list.get(at.round() as usize).copied().unwrap_or(0)
}

pub fn clean(folder: &Path, rounds: usize, threads: usize) -> Measured {
    let disk = start_of(folder)?;
    let files = all_files(&disk);
    let (mut times, mut first_edits) = (vec![], vec![]);
    let mut made = 0;
    for round in 0..=rounds {
        let start = Instant::now();
        let mut project = Project::new(options(threads));
        made = project.update(&disk, &files, None).facts.made;
        let clean = start.elapsed().as_micros() as u32;
        let first_edit = project.update(&disk, &[], None).times.first_edit;
        // The first one warms up.
        if round > 0 {
            times.push(clean);
            first_edits.push(first_edit);
        }
    }
    let ms = |list: &mut [u32], share| at_share(list, share) as f64 / 1000.;
    Ok(format!(
        "clean {} {threads} threads: {:.1} ms ({:.1} to {:.1}), {made} facts; the first edit {:.1} ms more",
        folder.display(),
        ms(&mut times, 0.5),
        ms(&mut times, 0.),
        ms(&mut times, 1.),
        ms(&mut first_edits, 0.5),
    ))
}

/// Each kind of edit at some places, there and back.
pub fn edits(folder: &Path, places: usize, threads: usize) -> Measured {
    let mut disk = start_of(folder)?;
    let files = sources(&disk);
    let mut project = Project::new(options(threads));
    project.update(&disk, &all_files(&disk), None);
    project.update(&disk, &[], None);
    let mut count = 0;
    println!("{:<38} {:>7} {:>7} {:>7} us | {:>6} {:>6} made", "", "median", "90 %", "most", "median", "most");
    for (kind, what) in KINDS.iter().enumerate() {
        let mut chance = Rng(kind as u64 * 7717 + 99);
        let mut reports: Vec<Report> = vec![];
        for place in 0..places {
            let Some(Change::File(file, Some(new))) = edit(&disk, &files, kind, place, &mut chance) else {
                continue;
            };
            let old = disk.files[&file].clone();
            for text in [new, old] {
                disk.files.insert(file.clone(), text);
                reports.push(project.update(&disk, std::slice::from_ref(&file), None));
            }
        }
        count += reports.len();
        let mut times: Vec<u32> = reports.iter().map(|r| r.times.total()).collect();
        let mut made: Vec<u32> = reports.iter().map(|r| r.facts.made as u32).collect();
        println!(
            "{what:<38} {:>7} {:>7} {:>7}    | {:>6} {:>6}",
            at_share(&mut times, 0.5),
            at_share(&mut times, 0.9),
            at_share(&mut times, 1.),
            at_share(&mut made, 0.5),
            at_share(&mut made, 1.),
        );
    }
    Ok(format!("{count} edits in {} on {threads} threads", folder.display()))
}

/// In MB, as the system sees it. `None` where it does not say.
fn memory() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find_map(|line| line.strip_prefix("VmRSS:"))?;
    Some(line.trim().split(' ').next()?.parse::<f64>().ok()? / 1024.)
}
/// How much more memory may be in use at the end than after the first tenth of the edits. The allocator keeps some, and
/// the list of later readers grows to a quarter of the first one before all is sorted anew.
const MOST_GROWTH: f64 = 1.25;

/// Edits that go there and back, up to three open at a time, some with brackets that do not match and a quarter
/// cancelled. When all are taken back there has to be as much of everything as at the start, and the same answer.
pub fn long(folder: &Path, count: usize, threads: usize) -> Measured {
    let mut disk = start_of(folder)?;
    let files = sources(&disk);
    let mut project = Project::new(options(threads));
    project.update(&disk, &all_files(&disk), None);
    project.update(&disk, &[], None);
    let (sizes, right) = (project.sizes(), print::answer(&project));
    let mut typist = Typist { chance: Rng(4711), files, open: vec![] };
    let (mut cancelled, mut broken) = (0, 0);
    let mut early = None;
    println!("at the start: {sizes:?}");
    for number in 0..count {
        let Some(file) = typist.types(&mut disk, number, number + 4 > count) else {
            continue;
        };
        let stop = (typist.chance.n(4) == 0).then(|| {
            let after = typist.chance.n(20);
            if after % 4 == 0 {
                Stop::Panic(after)
            } else {
                Stop::Cancel(after)
            }
        });
        let report = project.update(&disk, &[file], stop);
        if !project.broken().is_empty() {
            broken += 1;
        } else if !report.facts.is_complete {
            cancelled += 1;
        }
        if number == count / 10 {
            early = memory();
        }
        if (number + 1) % (count / 5).max(1) == 0 {
            println!("after {}: {:?}, {:.1} MB", number + 1, project.sizes(), memory().unwrap_or(0.));
        }
    }
    while let Some((file, text)) = typist.open.pop() {
        disk.files.insert(file.clone(), text);
        project.update(&disk, &[file], None);
    }
    project.update(&disk, &[], None);
    // Before the checks, which take much for themselves.
    let end = memory();
    project.check();
    compare_ends(sizes, project.sizes())?;
    if print::answer(&project) != right {
        return Err("the answer is not that of the start".into());
    }
    let growth = early.zip(end).map(|(early, end)| end / early);
    if growth.is_some_and(|growth| growth > MOST_GROWTH) {
        return Err(format!("memory grows: {early:?} MB after a tenth of the edits, {end:?} at the end"));
    }
    let growth =
        growth.map_or("not measured here".into(), |g| format!("{:+.1} % since a tenth of them", (g - 1.) * 100.));
    Ok(format!(
        "{count} edits in a row on {threads} threads, {cancelled} cancelled, {broken} with bad brackets: all is as \
            before; memory {growth}"
    ))
}
fn compare_ends(start: Sizes, end: Sizes) -> Result<(), String> {
    if start == end {
        return Ok(());
    }
    Err(format!("{start:?} at the start, {end:?} at the end"))
}
/// Somebody who edits, and takes back what he did.
struct Typist {
    chance: Rng,
    files: Vec<Arc<str>>,
    /// Edited files, with the texts from before.
    open: Vec<(Arc<str>, Arc<str>)>,
}
impl Typist {
    /// Changes a file. Which one, or `None` if there was nothing to do.
    fn types(&mut self, disk: &mut Disk, number: usize, only_back: bool) -> Option<Arc<str>> {
        let new = if self.open.len() == 3 || only_back {
            None
        } else {
            self.new_text(disk, number)
        };
        let (file, text) = match new.filter(|(file, _)| self.open.iter().all(|open| open.0 != *file)) {
            Some((file, text)) => {
                self.open.push((file.clone(), disk.files[&file].clone()));
                (file, text)
            }
            None if self.open.is_empty() => return None,
            None => self.open.remove(0),
        };
        disk.files.insert(file.clone(), text);
        Some(file)
    }
    fn new_text(&mut self, disk: &Disk, number: usize) -> Option<(Arc<str>, Arc<str>)> {
        let kind = self.chance.n(KINDS.len() + 1);
        if kind == KINDS.len() {
            let file = self.files[self.chance.n(self.files.len())].clone();
            let text = format!("{}\n{{ (", disk.files[&file]);
            return Some((file, text.into()));
        }
        match edit(disk, &self.files, kind, number, &mut self.chance) {
            Some(Change::File(file, Some(text))) => Some((file, text)),
            _ => None,
        }
    }
}
