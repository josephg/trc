//! The words of the command, which are those of cargo.
use crate::error::{fail, Result};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Build,
    Check,
    Run,
}
#[derive(Clone, Debug)]
pub struct Options {
    pub command: Command,
    pub manifest: Option<PathBuf>,
    /// None: `dev`, or `release` with `--release`.
    pub profile: String,
    pub target: Option<String>,
    pub target_dir: Option<PathBuf>,
    pub packages: Vec<String>,
    pub excluded: Vec<String>,
    pub whole_workspace: bool,
    /// None: the library and the programs.
    pub only: Option<Only>,
    pub features: Vec<String>,
    pub all_features: bool,
    pub no_default_features: bool,
    pub jobs: Option<usize>,
    /// Cargo may use the network, and change the lock file.
    pub offline: bool,
    pub locked: bool,
    pub quiet: bool,
    pub verbose: bool,
    /// Of `run`: what the program gets.
    pub arguments: Vec<String>,
}
#[derive(Clone, Debug, Default)]
pub struct Only {
    pub library: bool,
    pub programs: Names,
    pub examples: Names,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Names {
    #[default]
    None,
    All,
    These(Vec<String>),
}
impl Names {
    fn add(&mut self, name: String) {
        match self {
            Names::None => *self = Names::These(vec![name]),
            Names::These(l) => l.push(name),
            Names::All => {}
        }
    }
}

impl Options {
    /// `words`: from the command on, `build --release`.
    pub fn parse(words: &[String]) -> Result<Options> {
        let command = match words.first().map(String::as_str) {
            Some("build" | "b") => Command::Build,
            Some("check" | "c") => Command::Check,
            Some("run" | "r") => Command::Run,
            other => fail!("`{}` is no command", other.unwrap_or("")),
        };
        let mut o = Options {
            command,
            manifest: None,
            profile: "dev".into(),
            target: None,
            target_dir: None,
            packages: vec![],
            excluded: vec![],
            whole_workspace: false,
            only: None,
            features: vec![],
            all_features: false,
            no_default_features: false,
            jobs: None,
            offline: false,
            locked: false,
            quiet: false,
            verbose: false,
            arguments: vec![],
        };
        let mut rest = words[1..].iter();
        while let Some(word) = rest.next() {
            if word == "--" {
                o.arguments.extend(rest.cloned());
                break;
            }
            // `--name=value`, `--name value`, `-nvalue` or `-n value`.
            let (name, given) = match word.split_once('=') {
                Some((n, v)) if n.starts_with("--") => (n, Some(v.to_string())),
                _ if word.starts_with('-')
                    && !word.starts_with("--")
                    && word.len() > 2
                    && "pjF".contains(&word[1..2]) =>
                {
                    (&word[..2], Some(word[2..].to_string()))
                }
                _ => (word.as_str(), None),
            };
            let mut value = || match given.clone().or_else(|| rest.next().cloned()) {
                Some(v) => Ok(v),
                None => fail!("`{name}` needs a value"),
            };
            match name {
                "--release" | "-r" => o.profile = "release".into(),
                "--profile" => o.profile = value()?,
                "--manifest-path" => o.manifest = Some(value()?.into()),
                "--target" => o.target = Some(value()?),
                "--target-dir" => o.target_dir = Some(value()?.into()),
                "--package" | "-p" => o.packages.push(value()?),
                "--exclude" => o.excluded.push(value()?),
                "--workspace" | "--all" => o.whole_workspace = true,
                "--lib" => o.only.get_or_insert_default().library = true,
                "--bins" => o.only.get_or_insert_default().programs = Names::All,
                "--bin" => o.only.get_or_insert_default().programs.add(value()?),
                "--examples" => o.only.get_or_insert_default().examples = Names::All,
                "--example" => o.only.get_or_insert_default().examples.add(value()?),
                "--features" | "-F" => {
                    let v = value()?;
                    o.features
                        .extend(v.split([' ', ',']).filter(|w| !w.is_empty()).map(str::to_string));
                }
                "--all-features" => o.all_features = true,
                "--no-default-features" => o.no_default_features = true,
                "--jobs" | "-j" => match value()?.parse() {
                    Ok(n) if n > 0 => o.jobs = Some(n),
                    _ => fail!("`{name}` needs a number"),
                },
                "--offline" => o.offline = true,
                "--locked" => o.locked = true,
                "--frozen" => (o.offline, o.locked) = (true, true),
                "--quiet" | "-q" => o.quiet = true,
                "--verbose" | "-v" => o.verbose = true,
                _ if name.starts_with('-') => fail!("`{name}` is not supported by derust yet"),
                // What is no option is the first word for the program.
                _ if command == Command::Run => {
                    o.arguments.push(word.clone());
                    o.arguments.extend(rest.cloned());
                    break;
                }
                _ => fail!("unexpected argument `{word}`"),
            }
        }
        if o.whole_workspace && command == Command::Run {
            fail!("`run` needs one program, not a workspace");
        }
        if !o.excluded.is_empty() && !o.whole_workspace {
            fail!("`--exclude` goes with `--workspace`");
        }
        Ok(o)
    }
}
