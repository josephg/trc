//! What is to be done: each crate that is compiled and each build script that runs, with what they need. The rules are
//! those of cargo's `unit_dependencies.rs`, and of `rebuild_unit_graph_shared`.
use crate::error::{fail, Result};
use crate::features::{Features, For};
use crate::manifest::{DependencyKind, Package, Target, TargetKind};
use crate::packages::{PackageId, Packages};
use crate::platform;
use crate::profile::{Lto, Profile, Profiles, Strip};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The machine that compiles, or the one that the program is for. If no target is named they are the same, and only
/// then what is made for one also does for the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Host,
    Target,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mode {
    Build,
    Check,
    /// Runs the build script.
    Run,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnitId(pub usize);
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Unit {
    pub package: PackageId,
    /// Its place in `Package::targets`.
    pub target: usize,
    pub profile: Rc<Profile>,
    pub side: Side,
    pub mode: Mode,
    pub features: Rc<[Rc<str>]>,
}
/// A unit that another one needs.
#[derive(Clone, Debug)]
pub struct Need {
    pub unit: UnitId,
    whom: Whom,
    /// How the crate is called there.
    pub name: String,
    /// Is it needed only for tests and examples?
    is_dev: bool,
}
/// For what a unit is made, which decides its profile and features.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Whom {
    /// Does it run while the project is built?
    for_build: bool,
    features: For,
    /// A build script or a macro must be able to unwind.
    may_abort: bool,
}
#[derive(Default)]
pub struct Graph {
    pub units: Vec<Unit>,
    /// Is the debug information of a unit only what the profile has by itself for all, and nobody asked for it here?
    is_debug_unasked: Vec<bool>,
    pub needs: Vec<Vec<Need>>,
    pub roots: Vec<UnitId>,
}
impl std::ops::Index<UnitId> for Graph {
    type Output = Unit;
    fn index(&self, id: UnitId) -> &Unit {
        &self.units[id.0]
    }
}
impl Graph {
    pub fn needs(&self, id: UnitId) -> &[Need] {
        &self.needs[id.0]
    }
    /// The run of the build script of the package of `id`.
    pub fn script(&self, id: UnitId) -> Option<UnitId> {
        let own = |n: &&Need| self[n.unit].mode == Mode::Run && self[n.unit].package == self[id].package;
        self.needs(id).iter().find(own).map(|n| n.unit)
    }
}

pub struct Maker<'a> {
    pub packages: &'a Packages,
    pub features: &'a Features,
    pub profiles: &'a Profiles,
    pub host: &'a platform::Target,
    pub target: &'a platform::Target,
    /// Has the user named a target?
    pub is_cross: bool,
}
/// While the graph is made.
struct Making<'a> {
    maker: &'a Maker<'a>,
    graph: Graph,
    ids: HashMap<Unit, UnitId>,
    done: HashSet<UnitId>,
}

/// In the order of cargo, which decides the order of arguments.
fn compare(packages: &Packages, a: &Unit, b: &Unit) -> Result<Ordering> {
    let (p, q) = (packages.get(a.package)?, packages.get(b.package)?);
    let of_package = |p: &Package| (p.name.clone(), p.version.clone(), p.source.clone());
    let (t, u) = (&p.targets[a.target], &q.targets[b.target]);
    let rest = |x: &Unit| (x.profile.clone(), x.side, x.mode, x.features.clone());
    Ok(of_package(&p)
        .cmp(&of_package(&q))
        .then_with(|| (t.kind, &t.types, &t.name).cmp(&(u.kind, &u.types, &u.name)))
        .then_with(|| rest(a).cmp(&rest(b))))
}
fn sorted(packages: &Packages, units: &[Unit], l: &mut [Need]) -> Result<()> {
    let mut wrong = None;
    l.sort_by(|a, b| {
        compare(packages, &units[a.unit.0], &units[b.unit.0]).unwrap_or_else(|e| {
            wrong = Some(e);
            Ordering::Equal
        })
    });
    wrong.map_or(Ok(()), Err)
}

impl Maker<'_> {
    /// `roots`: packages and places of targets.
    pub fn graph(&self, roots: &[(PackageId, usize)], mode: Mode) -> Result<Graph> {
        let mut m = Making { maker: self, graph: Graph::default(), ids: HashMap::new(), done: HashSet::new() };
        // All of these before what they need: the first that asks for a unit says whether its debug information was
        // asked for.
        let mut l = vec![];
        for (package, target) in roots {
            let p = self.packages.get(*package)?;
            let t = &p.targets[*target];
            let whom = Whom {
                for_build: false,
                features: if t.is_macro { For::Build } else { For::Program },
                may_abort: !t.is_for_host(),
            };
            let side = if t.is_for_host() { Side::Host } else { Side::Target };
            let id = m.unit(*package, &p, *target, whom, side, mode)?;
            l.push(Need { unit: id, whom, name: String::new(), is_dev: false });
        }
        sorted(self.packages, &m.graph.units, &mut l)?;
        for n in &l {
            // What a macro needs is for the host, although it itself has the profile of the program.
            let is_macro = m.graph[n.unit].side == Side::Host;
            m.follow(n.unit, Whom { for_build: is_macro, ..n.whom })?;
        }
        m.connect_scripts()?;
        for needs in &mut m.graph.needs {
            sorted(self.packages, &m.graph.units, needs)?;
        }
        m.graph.roots = l.into_iter().map(|n| n.unit).collect();
        m.graph.roots.dedup();
        self.shared(m.graph)
    }
    /// Units that turn out the same are made once: those for the host and for the target, if that is the same machine.
    fn shared(&self, old: Graph) -> Result<Graph> {
        let known: HashSet<Unit> = old.units.iter().cloned().collect();
        let mut s = Sharing {
            maker: self,
            old: &old,
            known,
            new: Graph::default(),
            ids: HashMap::new(),
            done: HashMap::new(),
        };
        let roots: Vec<UnitId> = old.roots.iter().map(|r| s.unit(*r, false)).collect();
        s.new.roots = roots;
        s.new.roots.dedup();
        Ok(s.new)
    }
}
struct Sharing<'a> {
    maker: &'a Maker<'a>,
    old: &'a Graph,
    known: HashSet<Unit>,
    new: Graph,
    /// The same unit with other needs is another one.
    ids: HashMap<(Unit, Vec<UnitId>), UnitId>,
    done: HashMap<UnitId, UnitId>,
}
impl Sharing<'_> {
    fn unit(&mut self, id: UnitId, for_build: bool) -> UnitId {
        if let Some(found) = self.done.get(&id) {
            return *found;
        }
        let needs: Vec<Need> = self
            .old
            .needs(id)
            .iter()
            .map(|n| Need { unit: self.unit(n.unit, n.whom.for_build), ..n.clone() })
            .collect();
        let mut unit = self.old[id].clone();
        let mut profile = (*unit.profile).clone();
        if profile.strip == Strip::Default
            && profile.debug.is_empty()
            && needs.iter().all(|n| self.new[n.unit].profile.debug.is_empty())
        {
            // The library that comes with the compiler has debug information, which nobody has asked for.
            profile.strip = Strip::Named("debuginfo".into());
        }
        // What only runs during the build has no debug information, unless the same is made for the program anyway.
        if for_build && !self.maker.is_cross {
            let twin = Unit { side: Side::Target, ..unit.clone() };
            if self.old.is_debug_unasked[id.0] && !self.known.contains(&twin) {
                profile.debug = String::new();
            }
        }
        if !self.maker.is_cross {
            unit.side = Side::Host;
        }
        unit.profile = Rc::new(profile);
        let key = (unit.clone(), needs.iter().map(|n| n.unit).collect());
        let new = *self.ids.entry(key).or_insert_with(|| {
            self.new.units.push(unit);
            self.new.is_debug_unasked.push(false);
            self.new.needs.push(needs);
            UnitId(self.new.units.len() - 1)
        });
        self.done.insert(id, new);
        new
    }
}
impl Making<'_> {
    fn unit(
        &mut self,
        id: PackageId,
        p: &Package,
        target: usize,
        whom: Whom,
        side: Side,
        mode: Mode,
    ) -> Result<UnitId> {
        let m = self.maker;
        let triple = if side == Side::Host {
            &m.host.triple
        } else {
            &m.target.triple
        };
        let (profile, unasked) = m
            .profiles
            .of(p, m.packages.is_member(id), whom.for_build, whom.may_abort, triple)?;
        self.with(id, target, whom, side, mode, (profile, unasked))
    }
    fn with(
        &mut self,
        package: PackageId,
        target: usize,
        whom: Whom,
        side: Side,
        mode: Mode,
        (profile, unasked): (Profile, bool),
    ) -> Result<UnitId> {
        let features = self.maker.features.of(package, whom.features).into();
        let unit = Unit { package, target, profile: Rc::new(profile), side, mode, features };
        if let Some(id) = self.ids.get(&unit) {
            return Ok(*id);
        }
        let id = UnitId(self.graph.units.len());
        self.graph.units.push(unit.clone());
        self.graph.is_debug_unasked.push(unasked);
        self.graph.needs.push(vec![]);
        self.ids.insert(unit, id);
        Ok(id)
    }
    fn follow(&mut self, id: UnitId, whom: Whom) -> Result<()> {
        if !self.done.insert(id) {
            return Ok(());
        }
        let needs = self.needs(id, whom)?;
        self.graph.needs[id.0] = needs.clone();
        needs.into_iter().try_for_each(|n| self.follow(n.unit, n.whom))
    }
    fn needs(&mut self, id: UnitId, whom: Whom) -> Result<Vec<Need>> {
        let unit = self.graph[id].clone();
        let package = self.maker.packages.get(unit.package)?;
        let target = &package.targets[unit.target];
        if unit.mode == Mode::Run {
            let whom = Whom { for_build: true, may_abort: false, ..whom };
            let script = self.unit(unit.package, &package, unit.target, whom, Side::Host, Mode::Build)?;
            return Ok(vec![Need { unit: script, whom, name: target.crate_name(), is_dev: false }]);
        }
        let mut l = vec![];
        for edge in self.maker.packages.edges(unit.package)?.iter() {
            let deps: Vec<_> = edge
                .dependencies
                .iter()
                .map(|i| &package.dependencies[*i])
                .filter(|d| self.counts(&unit, target, whom, d))
                .collect();
            let Some(first) = deps.first() else { continue };
            let theirs = self.maker.packages.get(edge.to)?;
            let Some(i) = theirs.targets.iter().position(|t| t.kind == TargetKind::Lib) else {
                continue;
            };
            let library = &theirs.targets[i];
            let name = |d: &&crate::manifest::Dependency| {
                if d.is_renamed {
                    d.name.replace('-', "_")
                } else {
                    library.crate_name()
                }
            };
            if deps.iter().any(|d| name(d) != name(first)) {
                fail!("{} depends on {} by different names", package.title(), theirs.title());
            }
            let is_dev = deps.iter().all(|d| d.kind == DependencyKind::Dev);
            l.push(self.library(&unit, target, whom, (edge.to, &theirs, i), name(first), is_dev)?);
        }
        if target.kind == TargetKind::Script {
            return Ok(l);
        }
        if let Some(script) = package.targets.iter().position(|t| t.kind == TargetKind::Script) {
            let whom = Whom { for_build: true, may_abort: false, ..whom };
            // How a script was compiled says nothing, but it may ask how the package is.
            let profile = Profile {
                lto: Lto::No,
                codegen_units: None,
                split_debuginfo: None,
                overflow_checks: false,
                rpath: false,
                incremental: false,
                aborts: false,
                strip: Strip::Default,
                ..(*unit.profile).clone()
            };
            let unasked = self.graph.is_debug_unasked[id.0];
            let run = self.with(unit.package, script, whom, unit.side, Mode::Run, (profile, unasked))?;
            l.push(Need { unit: run, whom, name: String::new(), is_dev: false });
        }
        if target.kind != TargetKind::Lib {
            if let Some(i) = package.targets.iter().position(|t| t.is_linkable()) {
                let name = package.targets[i].crate_name();
                l.push(self.library(&unit, target, whom, (unit.package, &package, i), name, false)?);
            }
        }
        Ok(l)
    }
    /// The library `i` of a package, as `unit` needs it.
    fn library(
        &mut self,
        unit: &Unit,
        target: &Target,
        whom: Whom,
        (package, theirs, i): (PackageId, &Package, usize),
        name: String,
        is_dev: bool,
    ) -> Result<Need> {
        let library = &theirs.targets[i];
        let is_for_host = library.is_for_host();
        let of_build = target.kind == TargetKind::Script || library.is_macro;
        let whom = Whom {
            for_build: whom.for_build || is_for_host,
            features: if of_build { For::Build } else { whom.features },
            may_abort: whom.may_abort && !is_for_host,
        };
        let side = if is_for_host { Side::Host } else { unit.side };
        let mode = if unit.mode == Mode::Check && !is_for_host {
            Mode::Check
        } else {
            Mode::Build
        };
        let id = self.unit(package, theirs, i, whom, side, mode)?;
        Ok(Need { unit: id, whom, name, is_dev })
    }
    fn counts(&self, unit: &Unit, target: &Target, whom: Whom, d: &crate::manifest::Dependency) -> bool {
        let runs_on = if unit.side == Side::Host {
            self.maker.host
        } else {
            self.maker.target
        };
        (target.kind == TargetKind::Script) == (d.kind == DependencyKind::Build)
            && (d.kind != DependencyKind::Dev || target.kind == TargetKind::Example)
            && d.condition.as_ref().is_none_or(|c| c.holds(runs_on))
            && (!d.is_optional || self.maker.features.has_dependency(unit.package, whom.features, &d.name))
    }
    /// A build script that asks what the script of a package with `links` has found out runs after that.
    fn connect_scripts(&mut self) -> Result<()> {
        let mut more = vec![];
        for (i, needs) in self.graph.needs.iter().enumerate() {
            let Some(run) = self.graph.script(UnitId(i)) else {
                continue;
            };
            for n in needs
                .iter()
                .filter(|n| !n.is_dev && self.graph[n.unit].package != self.graph.units[i].package)
            {
                let unit = &self.graph[n.unit];
                let package = self.maker.packages.get(unit.package)?;
                if package.links.is_some() && package.targets[unit.target].is_linkable() {
                    more.extend(
                        self.graph
                            .needs(n.unit)
                            .iter()
                            .find(|m| self.graph[m.unit].mode == Mode::Run)
                            .map(|m| (run, m.clone())),
                    );
                }
            }
        }
        for (run, need) in more {
            let l = &mut self.graph.needs[run.0];
            if !l.iter().any(|n| n.unit == need.unit) {
                l.push(need);
            }
        }
        Ok(())
    }
}
