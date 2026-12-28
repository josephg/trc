//! Options that only ask for something: the compiler answers and ends.
use super::files::Files;
use super::messages::{bad, error};
use super::words::{Name, Words, USAGE};
use crate::target::{self, Target};
use std::path::Path;
use std::process::exit;

/// `--help`, `--version`, `--licenses`.
pub(super) fn about_compiler(words: &Words) {
    let host = target::host().name;
    if words.has(Name::Help) {
        println!(
            "{USAGE}\n-g, -C debuginfo=1|2 or -C strip=none: names of fns for backtraces and debuggers. Without \
            them there are none, unlike with rustc.\ntargets: {}; without --target: {host}",
            known_targets()
        );
        exit(0);
    }
    if words.has(Name::Version) {
        let version = crate::realstd::head().0;
        println!("rustc {version} (derust)");
        if words.has(Name::Verbose) {
            println!(
                "binary: rustc\ncommit-hash: {:016x}\ncommit-date: unknown\nhost: {host}\nrelease: {version}",
                crate::image::ID
            );
        }
        exit(0);
    }
    if words.has(Name::Licenses) {
        use std::io::Write;
        let _ = std::io::stdout().write_all(&crate::realstd::licenses());
        exit(0);
    }
}
pub(super) fn known_targets() -> String {
    target::TARGETS.map(|t| t.name).join(", ")
}
/// Of processors for which we make no code, too: the build script of `cpufeatures` always asks about Linux.
pub(super) fn target_features(words: &Words) {
    if words.last(Name::Print) != Some("target-features") {
        return;
    }
    if let Some(l) = crate::features::listed(words.last(Name::Target).unwrap_or(target::host().name)) {
        print!("{l}");
        exit(0);
    }
}
/// `--make-std`, for the targets that are named, or else for `usual`.
pub(super) fn make_library(words: &Words, usual: &'static Target) -> ! {
    let named = |t: &&str| target::find(t).unwrap_or_else(|| bad(format!("unknown target `{t}`")));
    let targets: Vec<_> = if words.free.is_empty() {
        vec![usual]
    } else {
        words.free.iter().map(named).collect()
    };
    if let Err(e) = crate::realstd::make_all(&targets, words.last(Name::RustSrc)) {
        error(&e, "");
        exit(1)
    }
    exit(0)
}

/// What `--print` can tell of the crate and the options.
pub(super) struct Asked<'a> {
    pub target: &'static Target,
    pub asserts: bool,
    pub unwind: bool,
    pub types: &'a [&'a str],
    pub name: &'a str,
    pub files: &'a Files,
    pub features: &'a [String],
}
impl Asked<'_> {
    /// Answers each `--print`.
    pub fn answer(&self, words: &Words) -> ! {
        // For tools/realstd.sh.
        if words.last(Name::Print) == Some("std-sum") {
            let source = Path::new(words.last(Name::RustSrc).unwrap_or(""));
            println!("{:016x}", crate::realstd::sum(source).unwrap_or(0));
            exit(0);
        }
        for what in words.all(Name::Print) {
            self.print(what, words.last(Name::Output));
        }
        exit(0)
    }
    fn print(&self, what: &str, out: Option<&str>) {
        let target = self.target;
        match what {
            "cfg" => {
                for c in target.cfgs(self.asserts, false, false, self.unwind, self.features) {
                    println!("{c}");
                }
            }
            "crate-name" => println!("{}", self.name),
            // cargo wants a line for each.
            "file-names" => {
                for kind in if self.types.is_empty() { &["bin"] } else { self.types } {
                    println!("{}", self.file_name(kind, out));
                }
            }
            "sysroot" => println!(
                "{}",
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|p| p.to_string_lossy().into_owned()))
                    .unwrap_or_default()
            ),
            "target-cpus" => print!("{}", crate::features::processors(target.arch)),
            "target-list" => {
                for t in target::TARGETS {
                    println!("{}", t.name);
                }
            }
            "host-tuple" => println!("{}", target::host().name),
            "deployment-target" if target.os == "macos" => println!("MACOSX_DEPLOYMENT_TARGET=11.0"),
            "deployment-target" => bad("only Apple targets currently support deployment version info".into()),
            "split-debuginfo" => println!("off"),
            "target-libdir" | "native-static-libs" => {}
            _ => bad(format!("`--print {what}` is not supported")),
        }
    }
    fn file_name(&self, kind: &str, out: Option<&str>) -> String {
        let file = match out {
            Some(o) if kind == "bin" && self.target.arch == target::Arch::Wasm32 => Path::new(o).with_extension("wasm"),
            Some(o) if kind == "bin" => o.into(),
            _ => self.files.of(kind, self.target, self.name).into(),
        };
        file.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
}
