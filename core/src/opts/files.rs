//! Which files are written, and how they are called.
use super::kinds::Kinds;
use super::messages::{bad, error, tell};
use super::words::{Name, Words};
use super::Opts;
use crate::target::{self, Target};
use std::path::{Path, PathBuf};

/// Where files go that have no name of their own: the directory, the name of the crate for metadata, and what others
/// are named after.
pub(super) struct Files {
    dir: PathBuf,
    krate: String,
    stem: String,
    extra: String,
}
impl Files {
    /// `from`: the source, or what `-o` says; after that name goes metadata too if the crate has none.
    pub fn new(dir: &Path, named: Option<&str>, from: &str, extra: &str, output: bool) -> Files {
        let own = if from == "-" {
            "rust_out".into()
        } else {
            Path::new(from).file_stem().unwrap_or_default().to_string_lossy()
        };
        let stem = named.filter(|_| !output).unwrap_or(&own);
        Files {
            dir: dir.into(),
            krate: named.map_or_else(|| own.replace('-', "_"), |n| n.into()),
            stem: format!("{stem}{extra}"),
            extra: extra.into(),
        }
    }
    fn path(&self, file: &str) -> String {
        self.dir.join(file).to_string_lossy().into_owned()
    }
    /// As in rustc: of a name with a dot in it the last part goes.
    fn with(&self, extension: &str) -> String {
        self.dir
            .join(&self.stem)
            .with_extension(extension)
            .to_string_lossy()
            .into_owned()
    }
    /// `name`: that of the crate, which is not that of the file if that has a `-` in it.
    pub fn of(&self, kind: &str, target: &Target, name: &str) -> String {
        let (name, wasm) = (format!("{name}{}", self.extra), target.arch == target::Arch::Wasm32);
        match kind {
            "bin" if wasm => Path::new(&self.with("")).with_extension("wasm").to_string_lossy().into_owned(),
            "bin" => self.with(""),
            "lib" | "rlib" => self.path(&format!("lib{name}.rlib")),
            "staticlib" => self.path(&format!("lib{name}.a")),
            _ if wasm => self.path(&format!("{name}.wasm")),
            _ => self.path(&format!("lib{name}.{}", if target.name.contains("apple") { "dylib" } else { "so" })),
        }
    }
}
/// What is in a file for a crate type that is not supported. If there were none, cargo would make the crate again each
/// time, and a linker that gets it says that it is no library.
pub const NOT_MADE: &str = "derust makes only the library for Rust of this crate.\n";
/// The source is not written over, and a directory is not in the way.
fn harmless(o: &Opts) {
    use std::os::unix::fs::MetadataExt;
    for f in [&o.bin, &o.rlib, &o.rmeta, &o.dep, &o.ll] {
        let Ok(m) = std::fs::metadata(f) else { continue };
        let same = || {
            std::fs::metadata(&o.input).is_ok_and(|i| (i.dev(), i.ino()) == (m.dev(), m.ino()))
                && std::fs::canonicalize(f).ok() == std::fs::canonicalize(&o.input).ok()
        };
        let what = if m.is_dir() {
            format!(
                "the generated executable for the input file \"{}\" conflicts with the existing directory \"{f}\"",
                o.input
            )
        } else if same() {
            format!("the input file \"{}\" would be overwritten by the generated executable", o.input)
        } else {
            continue;
        };
        error(&what, "");
        std::process::exit(1);
    }
}

/// Finds out which files are to be written, as `--emit`, `-o` and `--out-dir` say, and what they are called: as in
/// rustc's `build_output_filenames`, after the crate if its name is given, else after the source or what `-o` says,
/// which counts as it is only for a single kind of output. `usual`: the names without `-o`; `named`: the name that is
/// given.
pub(super) fn choose(words: &Words, o: &mut Opts, kinds: &Kinds, usual: Files, named: Option<&str>) {
    let out = words.last(Name::Output);
    let mut emit: Vec<(&str, Option<&str>)> = words
        .all(Name::Emit)
        .flat_map(|e| e.split(','))
        .map(|e| e.split_once('=').map_or((e, None), |(e, f)| (e, Some(f))))
        .collect();
    if emit.is_empty() {
        emit.push(("link", None));
    }
    let mut unnamed: Vec<_> = emit.iter().filter(|e| e.1.is_none()).map(|e| e.0).collect();
    unnamed.sort();
    unnamed.dedup();
    let several = unnamed.len() > 1;
    if out.is_some() {
        ignored(words, several, &usual.extra);
    }
    let files = match out {
        Some(f) => Files::new(Path::new(f).parent().unwrap_or(Path::new("")), named, f, &usual.extra, true),
        None => usual,
    };
    for (kind, file) in emit {
        let given = file.or(out.filter(|_| !several)).map(|f| f.to_string());
        match kind {
            "link" if kinds.lib => {
                o.rlib = given.unwrap_or_else(|| files.of("rlib", o.target, &o.name));
                o.absent = kinds.absent.iter().map(|kind| files.of(kind, o.target, &o.name)).collect();
            }
            "link" => o.bin = given.unwrap_or_else(|| files.of(kinds.program(), o.target, &o.name)),
            "metadata" => {
                o.rmeta = given.unwrap_or_else(|| files.path(&format!("lib{}{}.rmeta", files.krate, files.extra)))
            }
            "dep-info" => o.dep = given.unwrap_or_else(|| files.with("d")),
            "llvm-ir" => o.ll = given.unwrap_or_else(|| files.with("ll")),
            _ => bad(format!("`--emit {kind}` is not supported")),
        }
    }
    if !(o.bin.is_empty() && o.rlib.is_empty() && o.rmeta.is_empty()) {
        o.dir = words.last(Name::OutDir).unwrap_or("").into();
    }
    harmless(o);
}
/// What does not count beside `-o`.
fn ignored(words: &Words, several: bool, extra: &str) {
    if several {
        tell(
            "warning",
            "due to multiple output types requested, the explicitly specified output file name will be adapted for \
            each output type",
            "",
        );
    } else if !extra.is_empty() {
        tell("warning", "ignoring -C extra-filename flag due to -o flag", "");
    }
    if words.has(Name::OutDir) {
        tell("warning", "ignoring --out-dir flag due to -o flag", "");
    }
}
