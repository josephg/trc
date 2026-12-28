//! Which features each package gets, and which optional dependencies. The rules are those of cargo's
//! `FeatureResolver`, in the same order.
use crate::error::Result;
use crate::manifest::{Dependency, DependencyKind, FeatureValue, Package};
use crate::packages::{PackageId, Packages};
use crate::platform::Target;
use crate::workspace::Resolver;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// For whom a package gets its features: for the program, or for what runs while it is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum For {
    Program,
    Build,
}
/// What the command says about the features of a member.
#[derive(Clone, Debug, Default)]
pub struct Wish {
    pub features: Vec<FeatureValue>,
    pub all: bool,
    pub no_default: bool,
}
type Key = (PackageId, For);
#[derive(Default)]
pub struct Features {
    is_joined: bool,
    features: HashMap<Key, BTreeSet<Rc<str>>>,
    /// The optional dependencies that are turned on.
    dependencies: HashMap<Key, HashSet<Rc<str>>>,
}
impl Features {
    fn key(&self, id: PackageId, whom: For) -> Key {
        (id, if self.is_joined { For::Program } else { whom })
    }
    pub fn of(&self, id: PackageId, whom: For) -> Vec<Rc<str>> {
        self.features.get(&self.key(id, whom)).into_iter().flatten().cloned().collect()
    }
    pub fn has_dependency(&self, id: PackageId, whom: For, name: &str) -> bool {
        self.dependencies.get(&self.key(id, whom)).is_some_and(|l| l.contains(name))
    }
}

struct Solver<'a> {
    packages: &'a Packages,
    host: &'a Target,
    target: &'a Target,
    /// Does something need the dependencies for tests and examples?
    with_dev: bool,
    found: Features,
    done: HashSet<Key>,
    /// `x?/feature`, for when `x` is turned on after all.
    weak: HashMap<(PackageId, For, Rc<str>), BTreeSet<Rc<str>>>,
}
pub fn solve(
    packages: &Packages,
    members: &[(PackageId, Wish)],
    resolver: Resolver,
    (host, target): (&Target, &Target),
    with_dev: bool,
) -> Result<Features> {
    let found = Features { is_joined: resolver == Resolver::Joined, ..Default::default() };
    let mut s = Solver {
        packages,
        host,
        target,
        with_dev,
        found,
        done: Default::default(),
        weak: Default::default(),
    };
    for (id, wish) in members {
        let package = packages.get(*id)?;
        let mut values = wish.features.clone();
        if !wish.no_default && package.features.contains_key("default") {
            values.push(FeatureValue::Feature("default".into()));
        }
        if wish.all {
            values.extend(package.features.keys().map(|k| FeatureValue::Feature(k.clone())));
        }
        // A package with a macro may have programs too.
        if !s.found.is_joined && package.targets.iter().any(|t| t.is_macro) {
            s.package(*id, For::Build, &values)?;
        }
        s.package(*id, For::Program, &values)?;
    }
    Ok(s.found)
}
fn is_macro(p: &Package) -> bool {
    p.library().is_some_and(|l| l.is_macro)
}
impl Solver<'_> {
    fn package(&mut self, id: PackageId, whom: For, values: &[FeatureValue]) -> Result<()> {
        self.found.features.entry(self.found.key(id, whom)).or_default();
        for v in values {
            self.value(id, whom, v)?;
        }
        // What comes later is followed when it comes.
        if !self.done.insert((id, whom)) {
            return Ok(());
        }
        let package = self.packages.get(id)?;
        for (to, i, whom) in self.dependencies(&package, id, whom)? {
            let d = &package.dependencies[i];
            if !d.is_optional {
                let values = self.wanted(to, d)?;
                self.package(to, whom, &values)?;
            }
        }
        Ok(())
    }
    /// What a dependency asks of its package.
    fn wanted(&self, to: PackageId, d: &Dependency) -> Result<Vec<FeatureValue>> {
        let mut l: Vec<_> = d.features.iter().map(|f| FeatureValue::parse(f)).collect();
        if d.default_features && self.packages.get(to)?.features.contains_key("default") {
            l.push(FeatureValue::Feature("default".into()));
        }
        Ok(l)
    }
    fn value(&mut self, id: PackageId, whom: For, v: &FeatureValue) -> Result<()> {
        match v {
            FeatureValue::Feature(f) => self.feature(id, whom, f),
            FeatureValue::Dependency(d) => self.dependency(id, whom, d),
            FeatureValue::Of { dependency, feature, is_weak } => {
                self.of_dependency(id, whom, dependency, feature, *is_weak)
            }
        }
    }
    fn feature(&mut self, id: PackageId, whom: For, name: &Rc<str>) -> Result<()> {
        if !self
            .found
            .features
            .entry(self.found.key(id, whom))
            .or_default()
            .insert(name.clone())
        {
            return Ok(());
        }
        let package = self.packages.get(id)?;
        for v in package.features.get(name).into_iter().flatten() {
            self.value(id, whom, v)?;
        }
        Ok(())
    }
    /// Turns the optional dependency `name` on.
    fn dependency(&mut self, id: PackageId, whom: For, name: &Rc<str>) -> Result<()> {
        self.found
            .dependencies
            .entry(self.found.key(id, whom))
            .or_default()
            .insert(name.clone());
        let waiting = self.weak.remove(&(id, whom, name.clone())).unwrap_or_default();
        let package = self.packages.get(id)?;
        for (to, i, whom) in self.dependencies(&package, id, whom)? {
            let d = &package.dependencies[i];
            if d.name != *name {
                continue;
            }
            for f in &waiting {
                self.value(to, whom, &FeatureValue::parse(f))?;
            }
            let values = self.wanted(to, d)?;
            self.package(to, whom, &values)?;
        }
        Ok(())
    }
    fn of_dependency(
        &mut self,
        id: PackageId,
        whom: For,
        name: &Rc<str>,
        feature: &Rc<str>,
        is_weak: bool,
    ) -> Result<()> {
        let package = self.packages.get(id)?;
        for (to, i, their) in self.dependencies(&package, id, whom)? {
            let d = &package.dependencies[i];
            if d.name != *name {
                continue;
            }
            if d.is_optional {
                if is_weak && !self.found.has_dependency(id, whom, name) {
                    self.weak.entry((id, whom, name.clone())).or_default().insert(feature.clone());
                    continue;
                }
                self.dependency(id, whom, name)?;
                // The feature of the same name, as before there were weak ones.
                if !is_weak && package.features.contains_key(name) {
                    self.feature(id, whom, name)?;
                }
            }
            self.value(to, their, &FeatureValue::parse(feature))?;
        }
        Ok(())
    }
    /// The dependencies that count: to which package, the place in the list, and for whom.
    fn dependencies(&self, package: &Package, id: PackageId, whom: For) -> Result<Vec<(PackageId, usize, For)>> {
        let mut l = vec![];
        for edge in self.packages.edges(id)?.iter() {
            for i in &edge.dependencies {
                let d = &package.dependencies[*i];
                if self.found.is_joined {
                    l.push((edge.to, *i, whom));
                    continue;
                }
                let is_build = d.kind == DependencyKind::Build;
                let runs_on = if is_build || whom == For::Build {
                    self.host
                } else {
                    self.target
                };
                if d.condition.as_ref().is_some_and(|c| !c.holds(runs_on)) {
                    continue;
                }
                if d.kind == DependencyKind::Dev && !self.with_dev {
                    continue;
                }
                let for_build = whom == For::Build || is_build || is_macro(&*self.packages.get(edge.to)?);
                l.push((edge.to, *i, if for_build { For::Build } else { For::Program }));
            }
        }
        Ok(l)
    }
}
