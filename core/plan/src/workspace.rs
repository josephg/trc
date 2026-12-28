//! Which packages belong together, by the manifests.
use crate::document::Table;
use crate::error::{fail, Error, Result};
use crate::manifest::{is_excluded, normal, DependencyKind, Edition, Package, Reader, Wants};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// How features are joined.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolver {
    /// All that want a package get the features of all others, whatever for.
    Joined,
    /// Build scripts and macros, other platforms and tests are kept apart from the program.
    Apart,
}
pub struct Workspace {
    /// The manifest that the lock file and the profiles go with.
    pub root: PathBuf,
    /// The manifest that the command is about.
    pub current: PathBuf,
    /// Is that one a workspace without a package?
    pub is_virtual: bool,
    pub members: Vec<Package>,
    /// Their places in `members`.
    pub default_members: Vec<usize>,
    pub resolver: Resolver,
    /// The packages of `[patch]` that are folders.
    pub patches: Vec<PathBuf>,
}
impl Workspace {
    pub fn folder(&self) -> &Path {
        self.root.parent().expect("a manifest is in a folder")
    }
}

/// The nearest `Cargo.toml` at or above `folder`.
pub fn nearest_manifest(folder: &Path) -> Result<PathBuf> {
    match folder.ancestors().map(|f| f.join("Cargo.toml")).find(|p| p.is_file()) {
        Some(p) => Ok(p),
        None => fail!("could not find `Cargo.toml` in `{}` or any parent directory", folder.display()),
    }
}

/// All folders that a pattern in `members` means.
fn expanded(root: &Path, pattern: &str) -> Result<Vec<PathBuf>> {
    let whole = root.join(pattern);
    let found = match glob::glob(&whole.to_string_lossy()) {
        Ok(l) => l.flatten().filter(|p| p.is_dir()).collect::<Vec<_>>(),
        Err(e) => fail!("cannot read the pattern `{pattern}`: {e}"),
    };
    // A name that is not there has to be told, but a pattern may mean nothing.
    Ok(if found.is_empty() && !pattern.contains(['*', '?', '[']) {
        vec![whole]
    } else {
        found
    })
}

pub fn read(reader: &mut Reader, current: PathBuf) -> Result<Workspace> {
    let root = reader.workspace_of(&current)?.unwrap_or_else(|| current.clone());
    let folder = root.parent().expect("a manifest is in a folder").to_path_buf();
    let document = reader.document(&root)?;
    let table = document.root().table("workspace")?;
    if document.root().get("replace").is_some() {
        fail!("{}: `[replace]` is not supported", root.display());
    }
    let mut manifests = vec![];
    let mut defaults = None;
    if let Some(t) = &table {
        for pattern in t.texts("members")?.unwrap_or_default() {
            manifests.extend(expanded(&folder, &pattern)?);
        }
        if let (Some(l), true) = (t.texts("default-members")?, root == current) {
            let l = l.iter().map(|p| expanded(&folder, p)).collect::<Result<Vec<_>>>()?;
            defaults = Some(l.concat());
        }
    }
    let mut todo: VecDeque<(PathBuf, bool)> =
        manifests.into_iter().map(|f| (normal(&f).join("Cargo.toml"), false)).collect();
    todo.push_back((root.clone(), false));
    let (mut seen, mut members) = (HashSet::new(), vec![]);
    while let Some((path, is_dependency)) = todo.pop_front() {
        if seen.contains(&path) {
            continue;
        }
        if let Some(t) = table.as_ref().filter(|_| path != root) {
            if is_excluded(t, &folder, &path)? {
                continue;
            }
            // A folder elsewhere belongs here only if it says so.
            if is_dependency && !path.starts_with(&folder) && reader.workspace_of(&path)?.as_ref() != Some(&root) {
                continue;
            }
        }
        seen.insert(path.clone());
        let Some(package) = reader.package(&path, None)? else {
            continue;
        };
        if table.is_some() {
            for d in &package.dependencies {
                if let Wants::Path(folder) = &d.wants {
                    todo.push_back((folder.join("Cargo.toml"), true));
                }
            }
        }
        members.push(package);
    }
    let place = |path: &Path| members.iter().position(|m| m.manifest == path);
    let is_virtual = place(&current).is_none();
    if is_virtual && root != current {
        fail!(
            "{}: this package believes that it is in the workspace of `{}`, which does not have it as a member",
            current.display(),
            root.display()
        );
    }
    let default_members = match defaults {
        Some(l) => {
            let mut found = vec![];
            for folder in l {
                match place(&normal(&folder).join("Cargo.toml")) {
                    Some(i) => found.push(i),
                    None if is_excluded(table.as_ref().expect("it has defaults"), &folder, &folder)? => {}
                    None => fail!("`{}` is in `default-members`, but no member", folder.display()),
                }
            }
            found
        }
        None if is_virtual => (0..members.len()).collect(),
        None => place(&current).into_iter().collect(),
    };
    let resolver = resolver(&document.root(), table.as_ref(), place(&root).map(|i| members[i].edition))?;
    let patches = patches(&document.root(), &folder)?;
    Ok(Workspace { root, current, is_virtual, members, default_members, resolver, patches })
}

/// `resolver`, or what follows from the edition of the package at the root.
fn resolver(root: &Table, workspace: Option<&Table>, edition: Option<Edition>) -> Result<Resolver> {
    let own = root.table("package")?;
    let said = match (workspace.map(|w| w.text("resolver")).transpose()?.flatten(), own) {
        (Some(s), _) => Some(s),
        (None, Some(p)) => p.text("resolver")?,
        (None, None) => None,
    };
    Ok(match said {
        Some("1") => Resolver::Joined,
        Some("2" | "3") => Resolver::Apart,
        Some(other) => return Err(Error::Said(format!("`resolver = \"{other}\"` is not known"))),
        None if edition.is_some_and(|e| e >= Edition::E2021) => Resolver::Apart,
        None => Resolver::Joined,
    })
}
/// The folders of `[patch]`. What else that says is in the lock file.
fn patches(root: &Table, folder: &Path) -> Result<Vec<PathBuf>> {
    let mut l = vec![];
    let Some(patch) = root.table("patch")? else {
        return Ok(l);
    };
    for (_, table) in patch.each_table()? {
        for name in table.map.keys() {
            if let Some(path) = table.table(name).ok().flatten().map(|t| t.text("path")).transpose()?.flatten() {
                l.push(normal(&folder.join(path)));
            }
        }
    }
    Ok(l)
}

/// Does a member need the dependency for something? Those of tests count only for members.
pub fn counts(kind: DependencyKind, is_member: bool) -> bool {
    kind != DependencyKind::Dev || is_member
}
