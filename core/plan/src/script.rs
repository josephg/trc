//! What build scripts print, and what that means for the crates of the package and for those above it.
use crate::error::{fail, Result};
use crate::manifest::TargetKind;
use std::path::{Path, PathBuf};

/// The programs that an argument of the linker is for.
#[derive(Clone, Debug, PartialEq)]
enum Linked {
    All,
    Programs,
    Program(String),
    Examples,
}
/// What one run has said.
#[derive(Clone, Debug, Default)]
pub struct Told {
    /// `-L`, and whether it is in the folder that the script may write to: these go first.
    paths: Vec<(bool, String)>,
    /// `-l`
    libraries: Vec<String>,
    link_args: Vec<(Linked, String)>,
    cfgs: Vec<String>,
    check_cfgs: Vec<String>,
    variables: Vec<(String, String)>,
    /// For the scripts of packages that need this one.
    metadata: Vec<(String, String)>,
    pub warnings: Vec<String>,
    /// Files, and variables, that make it run again. If it names none, all files of its package do.
    pub files: Vec<PathBuf>,
    pub asked: Vec<String>,
}
/// Keys that have a meaning also behind one colon; what else is there is metadata.
const KEYS: [&str; 16] = [
    "rustc-flags",
    "rustc-link-lib",
    "rustc-link-search",
    "rustc-link-arg-cdylib",
    "rustc-cdylib-link-arg",
    "rustc-link-arg-bins",
    "rustc-link-arg-bin",
    "rustc-link-arg-tests",
    "rustc-link-arg-benches",
    "rustc-link-arg-examples",
    "rustc-link-arg",
    "rustc-cfg",
    "rustc-check-cfg",
    "rustc-env",
    "warning",
    "rerun-if-changed",
];

impl Told {
    /// `out`: the folder in OUT_DIR. `who`: the package, for errors.
    pub fn parse(printed: &str, out: &Path, who: &str) -> Result<Told> {
        let mut told = Told::default();
        for line in printed.lines().map(str::trim) {
            let (key, value) = if let Some(rest) = line.strip_prefix("cargo::") {
                match rest.split_once('=') {
                    Some((k, v)) => (k, v.trim_end()),
                    None => fail!("build script of {who}: `{line}` has no `=`"),
                }
            } else if let Some(rest) = line.strip_prefix("cargo:") {
                match rest.split_once('=') {
                    Some((k, v)) if KEYS.contains(&k) || k == "rerun-if-env-changed" => (k, v.trim_end()),
                    Some(_) => ("metadata", rest),
                    None => fail!("build script of {who}: `{line}` has no `=`"),
                }
            } else {
                continue;
            };
            told.add(key, value, out, who, line)?;
        }
        Ok(told)
    }
    fn add(&mut self, key: &str, value: &str, out: &Path, who: &str, line: &str) -> Result<()> {
        let pair = || match value.split_once('=') {
            Some((a, b)) => Ok((a.to_string(), b.trim_end().to_string())),
            None => fail!("build script of {who}: `{line}` has no second `=`"),
        };
        match key {
            "rustc-flags" => {
                let mut words = value.split_whitespace();
                while let Some(word) = words.next() {
                    let (flag, rest) = word.split_at(2.min(word.len()));
                    let rest = if rest.is_empty() {
                        words.next().unwrap_or("")
                    } else {
                        rest
                    };
                    match flag {
                        "-l" => self.libraries.push(rest.into()),
                        "-L" => self.path(rest, out),
                        _ => fail!("build script of {who}: only `-l` and `-L` may be in `{line}`"),
                    }
                }
            }
            "rustc-link-lib" => self.libraries.push(value.into()),
            "rustc-link-search" => self.path(value, out),
            "rustc-link-arg" => self.link_args.push((Linked::All, value.into())),
            "rustc-link-arg-bins" => self.link_args.push((Linked::Programs, value.into())),
            "rustc-link-arg-bin" => {
                let (name, arg) = pair()?;
                self.link_args.push((Linked::Program(name), arg));
            }
            "rustc-link-arg-examples" => self.link_args.push((Linked::Examples, value.into())),
            // Nothing of these kinds is made here.
            "rustc-link-arg-tests" | "rustc-link-arg-benches" | "rustc-link-arg-cdylib" | "rustc-cdylib-link-arg" => {}
            "rustc-cfg" => self.cfgs.push(value.into()),
            "rustc-check-cfg" => self.check_cfgs.push(value.into()),
            "rustc-env" => {
                let (name, value) = pair()?;
                if name == "RUSTC_BOOTSTRAP" {
                    fail!("build script of {who}: it may not set RUSTC_BOOTSTRAP");
                }
                self.variables.push((name, value));
            }
            "warning" => self.warnings.push(value.into()),
            "error" => fail!("build script of {who}: {value}"),
            "rerun-if-changed" => self.files.push(value.into()),
            "rerun-if-env-changed" => self.asked.push(value.into()),
            "metadata" => self.metadata.push(pair()?),
            _ => fail!("build script of {who}: `{key}` in `{line}` is not known"),
        }
        Ok(())
    }
    fn path(&mut self, value: &str, out: &Path) {
        let plain = match value.split_once('=') {
            Some(("native" | "crate" | "dependency" | "framework" | "all", path)) => path,
            _ => value,
        };
        self.paths.push((!Path::new(plain).starts_with(out), value.into()));
    }
}

/// What a call takes from the run of a build script, which is only known when that has ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Hears {
    /// All, from the script of its own package. `libraries`: also `-l`.
    Own {
        run: usize,
        libraries: bool,
        kind: TargetKind,
        name: String,
    },
    /// Where libraries are, from the script of a package below.
    Paths { run: usize },
    /// A script: the metadata of a package with this `links`.
    Metadata { run: usize, links: String },
}
impl Hears {
    pub fn run(&self) -> usize {
        match self {
            Hears::Own { run, .. } | Hears::Paths { run } | Hears::Metadata { run, .. } => *run,
        }
    }
    /// The same from another line.
    pub fn with_run(&self, to: usize) -> Hears {
        let mut h = self.clone();
        match &mut h {
            Hears::Own { run, .. } | Hears::Paths { run } | Hears::Metadata { run, .. } => *run = to,
        }
        h
    }
    /// As one word of a plan.
    pub fn text(&self) -> String {
        match self {
            Hears::Own { run, libraries, kind, name } => {
                let kind = match kind {
                    TargetKind::Lib => "lib",
                    TargetKind::Bin => "bin",
                    TargetKind::Example => "example",
                    TargetKind::Script => "script",
                };
                format!("own {run} {} {kind} {name}", *libraries as u8)
            }
            Hears::Paths { run } => format!("paths {run}"),
            Hears::Metadata { run, links } => format!("metadata {run} {links}"),
        }
    }
    pub fn parse(text: &str) -> Option<Hears> {
        let words: Vec<&str> = text.splitn(5, ' ').collect();
        let run = words.get(1)?.parse().ok()?;
        Some(match (words[0], &words[2..]) {
            ("own", [libraries, kind, name]) => Hears::Own {
                run,
                libraries: *libraries == "1",
                kind: match *kind {
                    "lib" => TargetKind::Lib,
                    "bin" => TargetKind::Bin,
                    "example" => TargetKind::Example,
                    _ => TargetKind::Script,
                },
                name: name.to_string(),
            },
            ("paths", []) => Hears::Paths { run },
            ("metadata", [links @ ..]) => Hears::Metadata { run, links: links.join(" ") },
            _ => return None,
        })
    }
}
/// `CARGO_FEATURE_X` and the like.
pub fn variable_name(text: &str) -> String {
    text.to_uppercase().replace('-', "_")
}
/// The arguments and variables that a call gets besides its own.
pub fn heard<'a>(hears: &[Hears], told: impl Fn(usize) -> &'a Told) -> (Vec<String>, Vec<(String, String)>) {
    let (mut words, mut variables): (Vec<String>, Vec<(String, String)>) = (vec![], vec![]);
    let mut add = |flag: &str, value: &str| words.extend([flag.to_string(), value.to_string()]);
    let is_crate = |h: &&Hears| !matches!(h, Hears::Metadata { .. });
    let mut paths: Vec<&(bool, String)> = hears.iter().filter(is_crate).flat_map(|h| &told(h.run()).paths).collect();
    paths.sort_by_key(|p| p.0);
    paths.into_iter().for_each(|p| add("-L", &p.1));
    for h in hears {
        let t = told(h.run());
        match h {
            Hears::Own { libraries, kind, name, .. } => {
                if *libraries {
                    t.libraries.iter().for_each(|l| add("-l", l));
                }
                for (whose, arg) in &t.link_args {
                    let counts = match whose {
                        Linked::All => true,
                        Linked::Programs => *kind == TargetKind::Bin,
                        Linked::Program(n) => *kind == TargetKind::Bin && n == name,
                        Linked::Examples => *kind == TargetKind::Example,
                    };
                    if counts {
                        add("-C", &format!("link-arg={arg}"));
                    }
                }
                t.cfgs.iter().for_each(|c| add("--cfg", c));
                t.check_cfgs.iter().for_each(|c| add("--check-cfg", c));
                variables.extend(t.variables.iter().cloned());
            }
            Hears::Paths { .. } => {}
            Hears::Metadata { links, .. } => {
                let name = |key: &str| format!("DEP_{}_{}", variable_name(links), variable_name(key));
                variables.extend(t.metadata.iter().map(|(k, v)| (name(k), v.clone())));
            }
        }
    }
    (words, variables)
}
