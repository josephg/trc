//! `Cargo.lock`: which versions there are, and which of them each package may use.
use crate::document::Document;
use crate::error::{fail, Error, Result};
use semver::Version;
use std::path::Path;

pub struct Locked {
    pub name: String,
    pub version: Version,
    /// None for a package from a folder.
    pub source: Option<String>,
    /// Names, with the version and the source where that is not enough.
    pub dependencies: Vec<Named>,
}
pub struct Named {
    pub name: String,
    pub version: Option<Version>,
    pub source: Option<String>,
}
impl Named {
    fn parse(text: &str) -> Result<Named> {
        let mut words = text.splitn(3, ' ');
        let name = words.next().unwrap_or("").to_string();
        let version = words.next().map(version).transpose()?;
        let source = words.next().map(|s| s.trim_matches(['(', ')']).to_string());
        Ok(Named { name, version, source })
    }
    pub fn is(&self, l: &Locked) -> bool {
        self.name == l.name
            && self.version.as_ref().is_none_or(|v| *v == l.version)
            && (self.source.is_none() || self.source == l.source)
    }
}
fn version(text: &str) -> Result<Version> {
    text.parse()
        .map_err(|e| Error::Said(format!("version `{text}` in Cargo.lock: {e}")))
}

pub fn read(path: &Path) -> Result<Vec<Locked>> {
    let file = Document::read(path)?;
    let root = file.root();
    if let Some(n) = root.number("version")? {
        if n > 4 {
            fail!("{}: version {n} of the lock file is not known", path.display());
        }
    }
    let mut l = vec![];
    for t in root.tables("package")? {
        let (Some(name), Some(v)) = (t.text("name")?, t.text("version")?) else {
            fail!("{}: a package without a name or a version", path.display())
        };
        if t.get("replace").is_some() {
            fail!("{}: `[replace]` is not supported", path.display());
        }
        let dependencies = t.texts("dependencies")?.unwrap_or_default();
        l.push(Locked {
            name: name.into(),
            version: version(v)?,
            source: t.text("source")?.map(str::to_string),
            dependencies: dependencies.iter().map(|d| Named::parse(d)).collect::<Result<_>>()?,
        });
    }
    Ok(l)
}
