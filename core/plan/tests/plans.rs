//! Small projects, written to a folder: what the plan has, and what is refused by name. That real projects get the
//! calls that cargo makes is for tools/plans.py.
use derust_plan::script::{heard, Told};
use derust_plan::{plan, Around, Compiler, Error, Kind, Options, Plan};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct Project {
    folder: PathBuf,
    variables: Vec<(&'static str, String)>,
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Project {
    fn new(files: &[(&str, &str)]) -> Project {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("derust-plan-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let folder = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(name);
        let p = Project { folder, variables: vec![] };
        files.iter().for_each(|(name, text)| p.write(name, text));
        p
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    fn plan(&self, words: &str) -> Result<Plan, Error> {
        let words: Vec<String> = words.split(' ').map(str::to_string).collect();
        let mut environment = derust_plan::Environment::from([("HOME".to_string(), self.folder.display().to_string())]);
        environment.extend(self.variables.iter().map(|(n, v)| (n.to_string(), v.clone())));
        let around = Around {
            folder: self.folder.clone(),
            environment,
            compiler: Compiler::ask(Path::new("rustc")).unwrap(),
            cargo: "cargo".into(),
            rustdoc: "rustdoc".into(),
            cores: 2,
            inside: None,
        };
        plan(&Options::parse(&words)?, &around)
    }
    fn error(&self, words: &str) -> String {
        match self.plan(words) {
            Ok(_) => panic!("there is a plan for {words}"),
            Err(e) => e.to_string(),
        }
    }
}
/// The words of the call for a crate, and whether there is only one.
fn words(p: &Plan, name: &str) -> String {
    let l: Vec<_> = p.calls.iter().filter(|c| c.kind != Kind::Run && c.words[1] == name).collect();
    assert_eq!(l.len(), 1, "calls for {name}");
    l[0].words.join(" ")
}
const LOCK: &str = "version = 4\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n";
const A: &str = "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// `a` with more in its manifest, and a program.
fn alone(more: &str) -> Project {
    Project::new(&[("Cargo.toml", &format!("{A}{more}")), ("Cargo.lock", LOCK), ("src/main.rs", "fn main() {}")])
}

#[test]
fn what_is_not_supported_is_named() {
    assert!(alone("[replace]\n").error("build").contains("`[replace]` is not supported"));
    assert!(alone("[dependencies]\nx = { version = \"1\", registry = \"mine\" }\n")
        .error("build")
        .contains("registry `mine`"));
    assert!(alone("[dependencies]\nx = { path = \"x\", artifact = \"bin\" }\n")
        .error("build")
        .contains("`artifact`"));
    assert!(alone("[profile.dev]\ncodegen-backend = \"x\"\n")
        .error("build")
        .contains("`codegen-backend`"));
    assert!(alone("").error("build --timings").contains("`--timings`"));
    let p = alone("");
    p.write(".cargo/config.toml", "[source.crates-io]\nreplace-with = \"x\"\n");
    let e = p.error("build");
    assert!(e.contains("config.toml:1: `source`"), "{e}");
    let mut p = Project::new(&[
        ("Cargo.toml", &format!("cargo-features = [\"x\"]\n{A}")),
        ("Cargo.lock", LOCK),
        ("src/lib.rs", ""),
    ]);
    assert!(p.error("build").contains("nightly"));
    p.variables.push(("CARGO_BUILD_TARGET", "no-such-target".into()));
    p.write("Cargo.toml", A);
    assert!(p.error("build").contains("no-such-target"));
}
#[test]
fn a_mistake_has_a_place() {
    let e = alone("[features]\nx = 1\n").error("build");
    assert!(e.contains("Cargo.toml:6: `features.x` has to be a list of strings"), "{e}");
    let e = alone("[features\n").error("build");
    assert!(e.contains("Cargo.toml:5"), "{e}");
}
#[test]
fn cargo_is_asked_if_the_lock_file_does_not_fit() {
    let asks = |p: &Project| matches!(p.plan("build"), Err(Error::AskCargo(_)));
    assert!(!asks(&alone("")));
    assert!(asks(&alone("[dependencies]\nserde = \"1\"\n")));
    let p = alone("");
    p.write("Cargo.toml", &A.replace("0.1.0", "0.2.0"));
    assert!(asks(&p));
    std::fs::remove_file(p.folder.join("Cargo.lock")).unwrap();
    assert!(asks(&p));
}
#[test]
fn profiles() {
    let more = "[profile.dev]\ndebug = 1\npanic = \"abort\"\n[profile.fast]\ninherits = \"release\"\nlto \
        = \"thin\"\nstrip = true\n";
    let mut p = alone(more);
    let w = words(&p.plan("build").unwrap(), "a");
    assert!(w.contains("-C panic=abort") && w.contains("-C debuginfo=1") && !w.contains("opt-level"), "{w}");
    let fast = p.plan("build --profile fast").unwrap();
    assert!(fast.folder.ends_with("target/fast"));
    let w = words(&fast, "a");
    assert!(w.contains("-C opt-level=3") && w.contains("-C lto=thin") && w.contains("-C strip=symbols"), "{w}");
    // A variable is nearer than the manifest.
    p.variables.push(("CARGO_PROFILE_DEV_OPT_LEVEL", "s".into()));
    assert!(words(&p.plan("build").unwrap(), "a").contains("-C opt-level=s"));
    // Only what the compiler can do for the target.
    p.variables.push(("CARGO_PROFILE_DEV_SPLIT_DEBUGINFO", "no-such-split".into()));
    assert!(!words(&p.plan("build").unwrap(), "a").contains("split-debuginfo"));
    assert!(p.error("build --profile none").contains("`none`"));
}
#[test]
fn flags_of_the_configuration() {
    let mut p = alone("");
    p.write(
        ".cargo/config.toml",
        "[build]\nrustflags = [\"--cfg\", \"b\"]\n[target.'cfg(unix)']\nrustflags = \"--cfg \
        u\"\n[env]\nMINE = \"1\"\nWHERE = { value = \"x\", relative = true }\n",
    );
    let plan = p.plan("build").unwrap();
    let w = words(&plan, "a");
    assert!(w.ends_with("--cfg u"), "{w}");
    let variables = &plan.calls.last().unwrap().variables;
    assert!(variables.contains(&("MINE".into(), "1".into())));
    assert!(variables.contains(&("WHERE".into(), p.folder.join("x").display().to_string())));
    p.variables.push(("RUSTFLAGS", "--cfg r".into()));
    assert!(words(&p.plan("build").unwrap(), "a").ends_with("--cfg r"));
}
#[test]
fn features_for_build_and_program() {
    // The build script wants `x` of `b`, the program does not: apart with resolver 2, joined with 1.
    let files = |resolver: &str| {
        Project::new(&[
            (
                "Cargo.toml",
                &format!(
                    "{A}resolver = \"{resolver}\"\n[dependencies]\nb = {{ path = \"b\" \
                    }}\n[build-dependencies]\nb = {{ path = \"b\", features = [\"x\"] }}\n[workspace]\n"
                ),
            ),
            (
                "Cargo.lock",
                "version = 4\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\ndependencies = \
                [\"b\"]\n[[package]]\nname = \"b\"\nversion = \"0.1.0\"\n",
            ),
            ("src/main.rs", ""),
            ("build.rs", ""),
            ("b/Cargo.toml", "[package]\nname = \"b\"\nversion = \"0.1.0\"\n[features]\nx = []\n"),
            ("b/src/lib.rs", ""),
        ])
    };
    let of_b = |p: Project| {
        let plan = p.plan("build").unwrap();
        let mut l: Vec<bool> = plan
            .calls
            .iter()
            .filter(|c| c.words.get(1).is_some_and(|w| w == "b"))
            .map(|c| c.words.contains(&"feature=\"x\"".to_string()))
            .collect();
        l.sort();
        l.dedup();
        l
    };
    assert_eq!(of_b(files("2")), [false, true]);
    assert_eq!(of_b(files("1")), [true]);
}
#[test]
fn what_scripts_say() {
    let text = "cargo:rustc-link-lib=static=z\ncargo::rustc-link-search=native=/out/lib\ncargo:rustc-link-search=/usr/x\ncargo:rustc-cfg=y=\"1\"\ncargo:include=/i\ncargo::metadata=k=v\nnothing\ncargo:rustc-env=A=b=c\n";
    let told = Told::parse(text, Path::new("/out"), "z").unwrap();
    let hears: Vec<_> = ["own 0 1 lib z", "metadata 0 my-z"]
        .iter()
        .map(|h| derust_plan::script::Hears::parse(h).unwrap())
        .collect();
    let (words, variables) = heard(&hears, |_| &told);
    assert_eq!(words.join(" "), "-L native=/out/lib -L /usr/x -l static=z --cfg y=\"1\"");
    let wanted = [("A", "b=c"), ("DEP_MY_Z_INCLUDE", "/i"), ("DEP_MY_Z_K", "v")];
    assert_eq!(variables, wanted.map(|(n, v)| (n.to_string(), v.to_string())));
    assert!(Told::parse("cargo::unknown=1", Path::new("/out"), "z").is_err());
    assert!(Told::parse("cargo::error=no", Path::new("/out"), "z")
        .unwrap_err()
        .to_string()
        .contains("no"));
}
#[test]
fn what_is_not_turned_on_need_not_be_there() {
    // `gone` is in the lock file, but nowhere on the disk.
    let p = alone(
        "[dependencies]\ngone = { version = \"1\", optional = true \
        }\n[target.'cfg(windows)'.dependencies]\ngone = \"1\"\n",
    );
    let gone = "[[package]]\nname = \"gone\"\nversion = \"1.0.0\"\nsource \
        = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
    p.write("Cargo.lock", &format!("{LOCK}dependencies = [\"gone\"]\n{gone}"));
    assert_eq!(p.plan("build").unwrap().calls.len(), 1);
    assert!(p.error("build --features gone").contains("gone v1.0.0 is not downloaded"));
    // Tests alone are a package too.
    std::fs::remove_file(p.folder.join("src/main.rs")).unwrap();
    assert!(p.error("build").contains("neither"));
    p.write("tests/x.rs", "");
    assert!(p.plan("build").unwrap().calls.is_empty());
}
