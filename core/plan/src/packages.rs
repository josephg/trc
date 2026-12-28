//! All packages that may be needed, and which one each dependency means: by the lock file, as cargo has chosen.
use crate::error::{fail, Error, Result, Wanted};
use crate::lock::{Locked, Named};
use crate::manifest::{Dependency, Package, Reader, Source, Wants};
use crate::workspace::{counts, Resolver, Workspace};
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackageId(u32);

/// A package as the lock file has it. Its manifest is read when somebody asks: most packages of a lock file are for
/// other platforms or for features that nobody wants.
struct Entry {
    locked: Locked,
    package: OnceCell<Rc<Package>>,
    edges: OnceCell<Rc<[Edge]>>,
    is_member: bool,
}
/// Dependencies of one package that mean the same package.
pub struct Edge {
    pub to: PackageId,
    /// Their places in `Package::dependencies`.
    pub dependencies: Vec<usize>,
}
pub struct Packages {
    entries: Vec<Entry>,
    names: HashMap<String, Vec<PackageId>>,
    /// The packages from folders, by the folder.
    folders: HashMap<PathBuf, PackageId>,
    registry: Vec<PathBuf>,
    checkouts: PathBuf,
    /// What is where in a repository that cargo has checked out.
    inside: RefCell<HashMap<PathBuf, HashMap<String, Vec<PathBuf>>>>,
    reader: RefCell<Reader>,
    pub members: Vec<PackageId>,
    /// Are those needed too that only other platforms use?
    all_platforms: bool,
}
const ONLY: &str = "registry+https://github.com/rust-lang/crates.io-index";
const SPARSE: &str = "sparse+https://index.crates.io/";

fn old_lock<T>(why: String) -> Result<T> {
    Err(Error::AskCargo(Wanted { why, all_platforms: false }))
}

impl Packages {
    pub fn new(mut reader: Reader, workspace: &mut Workspace, locked: Vec<Locked>, home: &Path) -> Result<Packages> {
        let mut names: HashMap<String, Vec<PackageId>> = HashMap::new();
        for (i, l) in locked.iter().enumerate() {
            names.entry(l.name.clone()).or_default().push(PackageId(i as u32));
        }
        let mut entries: Vec<Entry> = locked
            .into_iter()
            .map(|locked| Entry { locked, package: Default::default(), edges: Default::default(), is_member: false })
            .collect();
        // The packages of folders: the lock file only says that they are of no registry.
        let place = |entries: &[Entry], p: &Package| {
            let l = names.get(&p.name)?;
            let fits = |l: &Locked| l.source.is_none() && l.version == p.version;
            l.iter().copied().find(|id| fits(&entries[id.0 as usize].locked))
        };
        let (mut folders, mut members) = (HashMap::new(), vec![]);
        let mut todo: VecDeque<(Rc<Package>, bool)> = std::mem::take(&mut workspace.members)
            .into_iter()
            .map(|p| (Rc::new(p), true))
            .collect();
        let mut seen: HashSet<PathBuf> = todo.iter().map(|t| t.0.root.clone()).collect();
        for folder in &workspace.patches {
            // A patch that nobody uses is not in the lock file.
            let Some(package) = reader.package(&folder.join("Cargo.toml"), None)? else {
                continue;
            };
            if place(&entries, &package).is_some() && seen.insert(folder.clone()) {
                todo.push_back((Rc::new(package), false));
            }
        }
        while let Some((package, is_member)) = todo.pop_front() {
            let Some(id) = place(&entries, &package) else {
                return old_lock(format!("the lock file does not have {}", package.title()));
            };
            folders.insert(package.root.clone(), id);
            if is_member {
                members.push(id);
            }
            for d in package.dependencies.iter().filter(|d| counts(d.kind, is_member)) {
                let Wants::Path(folder) = &d.wants else { continue };
                if !seen.insert(folder.clone()) {
                    continue;
                }
                let path = folder.join("Cargo.toml");
                match reader.package(&path, None)? {
                    Some(p) => todo.push_back((Rc::new(p), false)),
                    None => fail!("`{}` has no package", path.display()),
                }
            }
            let entry = &mut entries[id.0 as usize];
            entry.is_member = is_member;
            if entry.package.set(package.clone()).is_err() {
                fail!("there are two packages {} in folders", package.title());
            }
        }
        let sources = home.join("registry/src");
        let mut registry: Vec<PathBuf> = std::fs::read_dir(sources)
            .map(|l| l.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        registry.retain(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("index.crates.io-") || name.starts_with("github.com-")
        });
        // That of today's cargo before the older one.
        registry.sort_by_key(|p| !p.file_name().unwrap_or_default().to_string_lossy().starts_with("index"));
        Ok(Packages {
            entries,
            names,
            folders,
            registry,
            checkouts: home.join("git/checkouts"),
            inside: Default::default(),
            reader: reader.into(),
            members,
            all_platforms: workspace.resolver == Resolver::Joined,
        })
    }
    pub fn is_member(&self, id: PackageId) -> bool {
        self.entries[id.0 as usize].is_member
    }
    /// The manifests of all packages that may be edited, as far as they were needed.
    pub fn files(&self) -> Vec<PathBuf> {
        self.reader.borrow().files().map(Path::to_path_buf).collect()
    }
    pub fn get(&self, id: PackageId) -> Result<Rc<Package>> {
        let entry = &self.entries[id.0 as usize];
        if let Some(p) = entry.package.get() {
            return Ok(p.clone());
        }
        let l = &entry.locked;
        let (path, source) = match l.source.as_deref() {
            Some(ONLY | SPARSE) => (self.in_registry(l)?, Source::CratesIo),
            Some(s) if s.starts_with("git+") => (self.in_repository(l, s)?, Source::Git(s.into())),
            Some(s) => fail!("{} comes from `{s}`, and only crates.io and git are supported", l.name),
            None => return old_lock(format!("the lock file has {} v{}, which is in no folder", l.name, l.version)),
        };
        let read = self.reader.borrow_mut().package(&path, Some(source))?;
        let Some(package) = read else {
            fail!("`{}` has no package", path.display())
        };
        Ok(entry.package.get_or_init(|| Rc::new(package)).clone())
    }
    fn missing<T>(&self, l: &Locked) -> Result<T> {
        let why = format!("{} v{} is not downloaded", l.name, l.version);
        Err(Error::AskCargo(Wanted { why, all_platforms: self.all_platforms }))
    }
    fn in_registry(&self, l: &Locked) -> Result<PathBuf> {
        let name = format!("{}-{}", l.name, l.version);
        // The mark says that it was unpacked to its end.
        match self
            .registry
            .iter()
            .map(|r| r.join(&name))
            .find(|p| p.join(".cargo-ok").exists())
        {
            Some(p) => Ok(p.join("Cargo.toml")),
            None => self.missing(l),
        }
    }
    /// Cargo checks each commit out in a folder with the first letters of its name.
    fn in_repository(&self, l: &Locked, source: &str) -> Result<PathBuf> {
        let (url, commit) = source.split_once('#').unwrap_or((source, ""));
        let url = url.split('?').next().unwrap_or(url).trim_end_matches('/');
        let name = url.trim_end_matches(".git").rsplit('/').next().unwrap_or("").to_lowercase();
        let folders = |p: &Path| -> Vec<PathBuf> {
            std::fs::read_dir(p)
                .map(|l| l.flatten().map(|e| e.path()).collect())
                .unwrap_or_default()
        };
        let called = |p: &Path| p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
        let own = |p: &PathBuf| called(p).rsplit_once('-').is_some_and(|x| x.0.to_lowercase() == name);
        let checkout = folders(&self.checkouts)
            .into_iter()
            .filter(own)
            .flat_map(|p| folders(&p))
            .find(|p| {
                let short = called(p);
                short.len() >= 7 && commit.starts_with(&short) && p.join(".cargo-ok").exists()
            });
        let Some(checkout) = checkout else {
            return self.missing(l);
        };
        let mut inside = self.inside.borrow_mut();
        let there = inside.entry(checkout.clone()).or_insert_with(|| {
            let mut found = HashMap::new();
            manifests_in(&checkout, &mut found);
            found
        });
        match there.get(&l.name).map_or(&[][..], |l| l) {
            [one] => Ok(one.clone()),
            [] => fail!("`{}` has no package {}", checkout.display(), l.name),
            several => {
                // Those of tests and examples may have the name as well: the version decides.
                let mut reader = self.reader.borrow_mut();
                for path in several {
                    let package = reader.package(path, Some(Source::Git(source.into())));
                    if package.is_ok_and(|p| p.is_some_and(|p| p.version == l.version)) {
                        return Ok(path.clone());
                    }
                }
                fail!("`{}` has no {} v{}", checkout.display(), l.name, l.version)
            }
        }
    }
    /// The packages that `id` depends on, for whatever platform and feature. What the lock file does not have, nobody
    /// can turn on: an optional dependency of a package that no feature here asks for.
    pub fn edges(&self, id: PackageId) -> Result<Rc<[Edge]>> {
        let entry = &self.entries[id.0 as usize];
        if let Some(l) = entry.edges.get() {
            return Ok(l.clone());
        }
        let package = self.get(id)?;
        let mut near = vec![];
        for named in &entry.locked.dependencies {
            match self.meant(named) {
                Some(to) => near.push(to),
                None => {
                    return old_lock(format!(
                        "the lock file does not have {}, which {} needs",
                        named.name, package.name
                    ))
                }
            }
        }
        let mut l: Vec<Edge> = vec![];
        for (i, d) in package
            .dependencies
            .iter()
            .enumerate()
            .filter(|x| counts(x.1.kind, entry.is_member))
        {
            let Some(to) = self.chosen(d, &near) else {
                // For members everything is locked, also what is not turned on.
                if entry.is_member || !d.is_optional && package.is_local() {
                    return old_lock(format!(
                        "the lock file does not have what {} wants of {}",
                        package.name, d.package
                    ));
                }
                continue;
            };
            match l.iter_mut().find(|e| e.to == to) {
                Some(e) => e.dependencies.push(i),
                None => l.push(Edge { to, dependencies: vec![i] }),
            }
        }
        l.sort_by_key(|e| e.to);
        Ok(entry.edges.get_or_init(|| l.into()).clone())
    }
    fn meant(&self, named: &Named) -> Option<PackageId> {
        let locked = |id: &PackageId| &self.entries[id.0 as usize].locked;
        let mut found = self.names.get(&named.name)?.iter().filter(|id| named.is(locked(id)));
        let first = found.next()?;
        // Without a source that of a folder is meant.
        let of_folder = std::iter::once(first).chain(found).find(|id| locked(id).source.is_none());
        Some(*of_folder.filter(|_| named.source.is_none()).unwrap_or(first))
    }
    /// Which of the packages `near` a dependency means. The newest, if there are several that would do.
    fn chosen(&self, d: &Dependency, near: &[PackageId]) -> Option<PackageId> {
        if let Wants::Path(p) = &d.wants {
            if let Some(id) = self.folders.get(p) {
                return Some(*id);
            }
        }
        let locked = |id: &PackageId| &self.entries[id.0 as usize].locked;
        let fits = |id: &&PackageId| {
            let l = locked(id);
            l.name == d.package && d.version.as_ref().is_none_or(|v| v.matches(&l.version))
        };
        // What `[patch]` puts in its place has another source.
        let is_plain = |id: &PackageId| match (&d.wants, locked(id).source.as_deref()) {
            (Wants::CratesIo, Some(ONLY | SPARSE)) => true,
            (Wants::Git, Some(s)) => s.starts_with("git+"),
            _ => false,
        };
        near.iter()
            .filter(fits)
            .max_by_key(|id| (is_plain(id), &locked(id).version))
            .copied()
    }
}

/// The manifests in a repository, by the names of their packages.
fn manifests_in(folder: &Path, found: &mut HashMap<String, Vec<PathBuf>>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for e in entries.flatten() {
        let name = e.file_name();
        if name == "Cargo.toml" {
            let name = std::fs::read_to_string(e.path()).ok().and_then(|t| name_in(&t));
            if let Some(n) = name {
                found.entry(n).or_default().push(e.path());
            }
        } else if e.file_type().is_ok_and(|t| t.is_dir())
            && name != "target"
            && !name.to_string_lossy().starts_with('.')
        {
            manifests_in(&e.path(), found);
        }
    }
}
/// `name` of `[package]`, without reading all of the text: a repository can have thousands of manifests.
fn name_in(text: &str) -> Option<String> {
    let mut lines = text.lines().map(str::trim);
    lines.find(|l| l.split('#').next().is_some_and(|l| l.trim() == "[package]"))?;
    lines
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| l.strip_prefix("name")?.trim_start().strip_prefix('='))
        .map(|v| {
            v.trim()
                .trim_start_matches(['"', '\''])
                .split(['"', '\''])
                .next()
                .unwrap_or("")
                .to_string()
        })
}
