//! What the compiler says of a target, and conditions such as `cfg(all(unix, not(target_os = "macos")))` on it.
use crate::error::{fail, Error, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A `cfg` that is set: `unix`, or `target_os="linux"`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cfg {
    pub name: String,
    pub value: Option<String>,
}
impl Cfg {
    fn parse(line: &str) -> Cfg {
        match line.split_once('=') {
            None => Cfg { name: line.trim().into(), value: None },
            Some((n, v)) => Cfg { name: n.trim().into(), value: Some(v.trim().trim_matches('"').into()) },
        }
    }
}

/// A target as the compiler knows it, with the flags that the user has given for it.
#[derive(Clone, Debug)]
pub struct Target {
    pub triple: String,
    pub cfg: Vec<Cfg>,
    /// Where the libraries for it are that come with the compiler.
    pub libraries: PathBuf,
    /// The values of `-C split-debuginfo` that it can have.
    pub splits: Vec<String>,
    pub flags: Vec<String>,
    pub linker: Option<String>,
    pub runner: Option<Vec<String>>,
}
/// What `rustc -vV` says.
#[derive(Clone, Debug)]
pub struct Compiler {
    pub path: PathBuf,
    /// All of it: another compiler makes other files.
    pub says: String,
    pub host: String,
    pub version: semver::Version,
}
fn asked(command: &mut Command) -> Result<String> {
    let out = match command.output() {
        Ok(out) => out,
        Err(e) => fail!("cannot run `{}`: {e}", command.get_program().to_string_lossy()),
    };
    if !out.status.success() {
        fail!("`{}` failed: {}", command.get_program().to_string_lossy(), String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
impl Compiler {
    pub fn ask(path: &Path) -> Result<Compiler> {
        let says = asked(Command::new(path).arg("-vV"))?;
        let line = |start: &str| says.lines().find_map(|l| l.strip_prefix(start)).map(str::to_string);
        let (Some(host), Some(release)) = (line("host: "), line("release: ")) else {
            fail!("`{} -vV` does not say what cargo needs to know", path.display())
        };
        let version = release
            .parse()
            .map_err(|e| Error::Said(format!("the compiler has version `{release}`: {e}")))?;
        Ok(Compiler { path: path.into(), says, host, version })
    }
    /// What `triple` is with these flags. `None`: the host.
    pub fn target(&self, triple: Option<&str>, flags: Vec<String>) -> Result<Target> {
        let mut command = Command::new(&self.path);
        // The name of the crate parts what the last two print.
        command
            .args(["-", "--crate-name", "___", "--print=sysroot", "--print=split-debuginfo", "--print=crate-name"])
            .arg("--print=cfg")
            .args(&flags);
        command.stdin(std::process::Stdio::null());
        if let Some(t) = triple {
            command.args(["--target", t]);
        }
        let text = asked(&mut command)?;
        let mut lines = text.lines();
        let root = PathBuf::from(lines.next().unwrap_or(""));
        let splits = lines.by_ref().take_while(|l| *l != "___").map(str::to_string).collect();
        let cfg = lines.map(Cfg::parse).filter(|c| c.name != "proc_macro").collect();
        let triple = triple.unwrap_or(&self.host);
        let libraries = root.join("lib/rustlib").join(triple).join("lib");
        Ok(Target { triple: triple.into(), cfg, libraries, splits, flags, linker: None, runner: None })
    }
}

/// When a dependency or a part of the configuration counts.
#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    Triple(String),
    Cfg(Expression),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Expression {
    Is(Cfg),
    True,
    False,
    Not(Box<Expression>),
    All(Vec<Expression>),
    Any(Vec<Expression>),
}
impl Condition {
    pub fn parse(text: &str) -> Result<Condition> {
        let Some(inner) = text.strip_prefix("cfg(").and_then(|t| t.strip_suffix(')')) else {
            return Ok(Condition::Triple(text.into()));
        };
        let mut words = Words { rest: inner, all: text };
        let e = words.expression()?;
        match words.next()? {
            None => Ok(Condition::Cfg(e)),
            Some(_) => words.wrong(),
        }
    }
    pub fn holds(&self, target: &Target) -> bool {
        match self {
            Condition::Triple(t) => *t == target.triple,
            Condition::Cfg(_) => self.holds_by(&target.cfg),
        }
    }
    /// The same for a target of which only the `cfg`s are known. A name never holds.
    pub fn holds_by(&self, cfg: &[Cfg]) -> bool {
        matches!(self, Condition::Cfg(e) if e.holds(cfg))
    }
}
impl Expression {
    fn holds(&self, cfg: &[Cfg]) -> bool {
        match self {
            Expression::Is(c) => cfg.contains(c),
            Expression::True => true,
            Expression::False => false,
            Expression::Not(e) => !e.holds(cfg),
            Expression::All(l) => l.iter().all(|e| e.holds(cfg)),
            Expression::Any(l) => l.iter().any(|e| e.holds(cfg)),
        }
    }
}
#[derive(PartialEq, Debug)]
enum Word<'a> {
    Name(&'a str),
    Text(&'a str),
    Sign(char),
}
struct Words<'a> {
    rest: &'a str,
    all: &'a str,
}
impl<'a> Words<'a> {
    fn wrong<T>(&self) -> Result<T> {
        fail!("cannot read the condition `{}`", self.all)
    }
    fn next(&mut self) -> Result<Option<Word<'a>>> {
        let s = self.rest.trim_start();
        let Some(c) = s.chars().next() else { return Ok(None) };
        let (word, n) = match c {
            '(' | ')' | ',' | '=' => (Word::Sign(c), 1),
            '"' => match s[1..].find('"') {
                Some(n) => (Word::Text(&s[1..n + 1]), n + 2),
                None => return self.wrong(),
            },
            _ => {
                // A raw name, `r#true`, is just that name.
                let start = if s.starts_with("r#") { 2 } else { 0 };
                let is_name = |c: char| c == '_' || c.is_alphanumeric();
                let n = s[start..].find(|c| !is_name(c)).map_or(s.len(), |n| n + start);
                if n == start {
                    return self.wrong();
                }
                (Word::Name(&s[..n]), n)
            }
        };
        self.rest = &s[n..];
        Ok(Some(word))
    }
    fn is_next(&mut self, sign: char) -> Result<bool> {
        let before = self.rest;
        let found = self.next()? == Some(Word::Sign(sign));
        if !found {
            self.rest = before;
        }
        Ok(found)
    }
    fn list(&mut self) -> Result<Vec<Expression>> {
        let mut l = vec![];
        while !self.is_next(')')? {
            l.push(self.expression()?);
            if !self.is_next(',')? {
                return if self.is_next(')')? { Ok(l) } else { self.wrong() };
            }
        }
        Ok(l)
    }
    fn expression(&mut self) -> Result<Expression> {
        let Some(Word::Name(name)) = self.next()? else {
            return self.wrong();
        };
        if ["all", "any", "not"].contains(&name) && self.is_next('(')? {
            let mut l = self.list()?;
            return match name {
                "all" => Ok(Expression::All(l)),
                "any" => Ok(Expression::Any(l)),
                _ if l.len() == 1 => Ok(Expression::Not(Box::new(l.remove(0)))),
                _ => self.wrong(),
            };
        }
        let value = if self.is_next('=')? {
            match self.next()? {
                Some(Word::Text(v)) => Some(v.to_string()),
                _ => return self.wrong(),
            }
        } else {
            None
        };
        Ok(match (name, &value) {
            ("true", None) => Expression::True,
            ("false", None) => Expression::False,
            _ => Expression::Is(Cfg { name: name.strip_prefix("r#").unwrap_or(name).into(), value }),
        })
    }
}
