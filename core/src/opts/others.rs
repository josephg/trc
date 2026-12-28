//! The other crates and libraries that a crate is built with.
use super::kinds::Kinds;
use super::messages::{bad, error};
use super::words::{Name, Words};
use super::Opts;
use crate::link::LibKind;
use crate::realstd;

/// What `--extern` says.
#[derive(Default)]
pub(super) struct Externs {
    /// Names, and the files of their images.
    pub found: Vec<(String, String)>,
    pub no_prelude: Vec<String>,
    pub forced: Vec<String>,
    pub silent: Vec<String>,
    /// Those of the library that must be asked for.
    pub of_std: Vec<&'static str>,
}
impl Externs {
    pub fn new(words: &Words) -> Externs {
        let (mut externs, mut in_prelude) = (Externs::default(), vec![]);
        for e in words.all(Name::Extern) {
            // `[priv,noprelude,..:]name[=file]`
            let (name, file) = e.split_once('=').unwrap_or((e, ""));
            let (how, name) = name.rsplit_once(':').unwrap_or(("", name));
            let is = |what: &str| how.split(',').any(|x| x == what);
            if is("nounused") {
                externs.silent.push(name.into());
            }
            if is("force") {
                externs.forced.push(name.into());
            }
            if is("noprelude") {
                externs.no_prelude.push(name.into());
            } else {
                in_prelude.push(name);
            }
            if file.is_empty() && !words.alone() {
                if let Some(of_std) = realstd::NAMED.iter().find(|x| **x == name) {
                    externs.of_std.push(of_std);
                    continue;
                }
            }
            let file = if file.is_empty() {
                searched(words, name)
            } else {
                file.into()
            };
            externs.found.push((name.into(), file));
        }
        // Of a crate that is given twice, once without `noprelude`, the name is known.
        externs.no_prelude.retain(|n| !in_prelude.contains(&n.as_str()));
        externs
    }
}
/// The file of a crate that is only named, in the directories of `-L`.
fn searched(words: &Words, name: &str) -> String {
    dirs(words)
        .map(|d| format!("{d}/lib{name}.rlib"))
        .find(|f| std::path::Path::new(f).exists())
        .unwrap_or_else(|| bad(format!("can't find crate for `{name}`")))
}
/// Those of `-L`, each as `[KIND=]DIR`.
pub(super) fn dirs<'a>(words: &'a Words) -> impl Iterator<Item = &'a str> {
    words.all(Name::Search).map(|d| d.split_once('=').map_or(d, |d| d.1))
}
/// Those of `-l`, each as `[KIND[:MODIFIERS]=]NAME[:RENAME]`.
pub(super) fn native(words: &Words) -> Vec<(String, LibKind)> {
    let lib = |l: &str| {
        let (kind, name) = l.split_once('=').unwrap_or(("dylib", l));
        let kind = LibKind::named(kind.split(':').next().unwrap()).unwrap_or_else(|| {
            bad(format!("unknown library kind `{kind}`, expected one of: static, dylib, framework"))
        });
        if name.is_empty() {
            bad("library name must not be empty".into());
        }
        (name.split_once(':').map_or(name, |x| x.1).to_string(), kind)
    };
    words.all(Name::Lib).map(lib).collect()
}
/// What `-C link-arg` and `-C link-args` say.
pub(super) fn link_args(words: &Words) -> crate::linkargs::Args {
    let given: Vec<(bool, &str)> = words
        .all(Name::Codegen)
        .filter_map(|x| x.split_once('='))
        .filter_map(|(name, value)| match name {
            "link-arg" | "link_arg" => Some((false, value)),
            "link-args" | "link_args" => Some((true, value)),
            _ => None,
        })
        .collect();
    if given.is_empty() {
        return Default::default();
    }
    crate::linkargs::of(&given)
}

/// Puts the crate on the library, or on what `--image` says. `of_std`: see `Externs`.
pub(super) fn stand_on_library(words: &Words, o: &mut Opts, kinds: &Kinds, of_std: Vec<&'static str>) {
    if words.alone() || words.has(Name::Image) {
        // For the loop in `drive`.
        realstd::WANTED.lock().unwrap().extend(of_std);
        return;
    }
    let found = |r: Result<String, String>| {
        r.unwrap_or_else(|e| {
            error(&e, "");
            std::process::exit(1)
        })
    };
    let unchecked = o.opt.has(crate::opt::WRAP) && !o.asserts;
    o.base = Some(found(realstd::image(o.target, words.last(Name::RustSrc), unchecked)));
    // The names by which the crate finds them, and their own.
    let mut more = vec![];
    if kinds.test {
        more.push(("<test>", "derust_tests"));
    } else if kinds.procmac {
        more.push(("<macros>", "derust_macros"));
    }
    more.extend(of_std.into_iter().map(|n| (n, n)));
    for (name, own) in more {
        o.externs.push((name.into(), found(realstd::more(own))));
        if let Some(base) = realstd::base_with(own) {
            o.base = Some(found(base));
        }
    }
}
