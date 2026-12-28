//! The input that labs of other designs can share: a folder `start` and a file `steps`, one step a line:
//! `write PATH FILE` (its new text is in FILE), `remove PATH`, `env NAME VALUE`, `unset NAME`,
//! `cancel K` (the next build stops after K units), `build LABEL`. `lab.plan` in `start` says which crates there are.
use crate::language::front::Disk;
use std::{collections::BTreeMap, fs, path::Path, sync::Arc};

#[derive(Clone, Debug)]
pub enum Change {
    File(Arc<str>, Option<Arc<str>>),
    Env(String, Option<String>),
}
/// How a build ends too early, after so many facts.
#[derive(Clone, Copy, Debug)]
pub enum Stop {
    Cancel(usize),
    /// The making of one panics.
    Panic(usize),
}
#[derive(Clone, Debug, Default)]
pub struct Step {
    pub label: String,
    pub changes: Vec<Change>,
    pub stop: Option<Stop>,
}
#[derive(Clone, Default)]
pub struct Input {
    pub start: Disk,
    pub steps: Vec<Step>,
}

pub fn apply(d: &mut Disk, s: &Step) -> Vec<Arc<str>> {
    s.changes
        .iter()
        .map(|c| match c {
            Change::File(p, Some(t)) => {
                d.files.insert(p.clone(), t.clone());
                p.clone()
            }
            Change::File(p, None) => {
                d.files.remove(p);
                p.clone()
            }
            Change::Env(n, Some(v)) => {
                d.env.insert(n.clone(), v.clone());
                format!("env:{n}").into()
            }
            Change::Env(n, None) => {
                d.env.remove(n);
                format!("env:{n}").into()
            }
        })
        .collect()
}
fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<Arc<str>, Arc<str>>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(root, &p, out)
        } else if let Ok(t) = fs::read(&p) {
            out.insert(p.strip_prefix(root).unwrap().to_string_lossy().into(), String::from_utf8_lossy(&t).into());
        }
    }
}
pub fn read_folder(dir: &Path) -> Disk {
    let mut d = Disk::default();
    walk(dir, dir, &mut d.files);
    d
}
pub fn read(dir: &Path) -> Input {
    let start = read_folder(&dir.join("start"));
    let mut blobs: BTreeMap<String, Arc<str>> = BTreeMap::new();
    let mut steps = vec![];
    let mut s = Step::default();
    for l in fs::read_to_string(dir.join("steps")).unwrap_or_default().lines() {
        let (w, r) = l.split_once(' ').unwrap_or((l, ""));
        let (a, b) = r.split_once(' ').unwrap_or((r, ""));
        match w {
            "write" => {
                let t = blobs
                    .entry(b.into())
                    .or_insert_with(|| String::from_utf8_lossy(&fs::read(dir.join(b)).unwrap()).into())
                    .clone();
                s.changes.push(Change::File(a.into(), Some(t)))
            }
            "remove" => s.changes.push(Change::File(a.into(), None)),
            "env" => s.changes.push(Change::Env(a.into(), Some(b.into()))),
            "unset" => s.changes.push(Change::Env(a.into(), None)),
            "cancel" => s.stop = a.parse().ok().map(Stop::Cancel),
            "build" => {
                s.label = r.into();
                steps.push(std::mem::take(&mut s))
            }
            _ => {}
        }
    }
    Input { start, steps }
}
/// Hand-written cases: `# name`, `@write PATH` and the text below it, `@remove PATH`, `@env N V`, `@unset N`,
/// `@cancel K`, `@build`, `@undo` (everything as it was one build before, and build). `@expect TEXT`: a line that
/// contains it is in the answer, `@absent TEXT`: none does.
pub struct Case {
    pub name: String,
    pub input: Input,
    pub expect: Vec<Vec<(bool, String)>>,
}
pub fn cases(text: &str) -> Vec<Case> {
    let mut out: Vec<Case> = vec![];
    let (mut disk, mut before, mut s, mut file): (Disk, Disk, Step, Option<(String, String)>) = Default::default();
    for l in text.lines().chain(["@end"]) {
        if (l.starts_with('@') || l.starts_with("# "))
            && let Some((p, t)) = file.take()
        {
            s.changes.push(Change::File(p.into(), Some(t.into())))
        }
        if let Some(n) = l.strip_prefix("# ") {
            out.push(Case { name: n.into(), input: Input::default(), expect: vec![] });
            (disk, before, s) = Default::default();
            s.changes
                .push(Change::File(crate::language::plan::PLAN.into(), Some("crate main src/lib.rs\n".into())));
            continue;
        }
        let Some(c) = out.last_mut() else { continue };
        let Some(d) = l.strip_prefix('@') else {
            if let Some(f) = &mut file {
                f.1.push_str(l);
                f.1.push('\n')
            }
            continue;
        };
        let (w, r) = d.split_once(' ').unwrap_or((d, ""));
        let (a, b) = r.split_once(' ').unwrap_or((r, ""));
        match w {
            "write" => file = Some((r.into(), String::new())),
            "remove" => s.changes.push(Change::File(r.into(), None)),
            "env" => s.changes.push(Change::Env(a.into(), Some(b.into()))),
            "unset" => s.changes.push(Change::Env(a.into(), None)),
            "cancel" => s.stop = a.parse().ok().map(Stop::Cancel),
            "build" => {
                before = disk.clone();
                apply(&mut disk, &s);
                s.label = c.name.clone();
                c.input.steps.push(std::mem::take(&mut s));
                c.expect.push(vec![])
            }
            "undo" => {
                let mut u = Step { label: format!("{} undone", c.name), ..Step::default() };
                for k in disk.files.keys().chain(before.files.keys()) {
                    if disk.files.get(k) != before.files.get(k) {
                        u.changes.push(Change::File(k.clone(), before.files.get(k).cloned()))
                    }
                }
                for k in disk.env.keys().chain(before.env.keys()) {
                    if disk.env.get(k) != before.env.get(k) {
                        u.changes.push(Change::Env(k.clone(), before.env.get(k).cloned()))
                    }
                }
                std::mem::swap(&mut disk, &mut before);
                c.input.steps.push(u);
                c.expect.push(vec![]);
            }
            "expect" | "absent" => c.expect.last_mut().unwrap().push((w == "expect", r.into())),
            _ => {}
        }
    }
    out
}
