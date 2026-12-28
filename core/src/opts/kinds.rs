//! What a crate is called, and what is made of it: a program, a library, or macros.
use super::head::{Head, Told};
use super::messages::{bad, error, tell};
use super::words::{Name, Words};
use crate::target::{self, Target};

/// Something in the file itself is wrong.
fn wrong_at(message: &str, file: &str, told: &Told) -> ! {
    error(message, &format!("\n --> {file}:{}:{}", told.line, told.column));
    std::process::exit(1)
}

/// The types that the command line asks for, or else the file itself.
pub(super) fn types<'a>(words: &'a Words, head: &'a Head, file: &str, target: &Target) -> Vec<&'a str> {
    let mut types: Vec<&str> = words.all(Name::CrateType).flat_map(|t| t.split(',')).collect();
    let mixed = if types.is_empty() {
        head.mixed
    } else {
        types.contains(&"proc-macro") && types.iter().any(|t| *t != "proc-macro")
    };
    // cargo asks with `--print` about all types at once.
    if mixed && !words.has(Name::Print) {
        bad("cannot mix `proc-macro` crate type with others".into());
    }
    if let (true, Some(told)) = (types.is_empty(), &head.crate_type) {
        let known = match told.value.as_str() {
            "bin" | "lib" | "rlib" => true,
            "proc-macro" => !words.alone(),
            "cdylib" => target.arch == target::Arch::Wasm32,
            _ => false,
        };
        if !known {
            wrong_at(&not_known(&told.value), file, told);
        }
        types.push(&told.value);
    }
    types
}
fn not_known(kind: &str) -> String {
    match kind {
        "sdylib" => "`sdylib` crate type is unstable".into(),
        "dylib" | "staticlib" | "cdylib" | "proc-macro" | "executable" => format!("unsupported: crate type `{kind}`"),
        _ => format!("invalid `crate_type` value `{kind}`"),
    }
}

/// The name that the command line gives to the crate, or else the file itself.
pub(super) fn given_name<'a>(words: &'a Words, head: &'a Head, file: &str) -> Option<&'a str> {
    let (asked, own) = (words.last(Name::CrateName), head.name.as_ref());
    if let (Some(asked), Some(own)) = (asked, own) {
        if asked != own.value {
            let message =
                format!("`--crate-name` and `#[crate_name]` are required to match, but `{asked}` != `{}`", own.value);
            wrong_at(&message, file, own);
        }
    }
    asked.or(own.map(|own| own.value.as_str()))
}
/// The name of a crate that nobody has named.
pub(super) fn name_after(file: &str) -> String {
    if file == "-" {
        return "rust_out".into();
    }
    std::path::Path::new(file)
        .file_stem()
        .map_or(String::new(), |s| s.to_string_lossy().replace('-', "_"))
}
pub(super) fn check_name(name: &str) {
    if name.is_empty() {
        bad("crate name must not be empty".into());
    }
    if let Some(c) = name.chars().find(|c| !c.is_alphanumeric() && *c != '_') {
        bad(format!("invalid character '{c}' in crate name: `{name}`"));
    }
}

/// What is made of a crate.
pub(super) struct Kinds {
    pub test: bool,
    pub lib: bool,
    pub cdylib: bool,
    pub procmac: bool,
    /// See `Opts::absent`.
    pub absent: Vec<&'static str>,
}
impl Kinds {
    pub fn new(words: &Words, mut types: Vec<&str>, target: &Target) -> Kinds {
        let (test, wasm) = (words.has(Name::Test), target.arch == target::Arch::Wasm32);
        let mut kinds = Kinds {
            test,
            lib: false,
            // On wasm, that is a program without `main`.
            cdylib: !test && wasm && types.contains(&"cdylib"),
            procmac: types.contains(&"proc-macro") && !words.alone(),
            absent: vec![],
        };
        // cargo asks for all at once: what depends on such a crate only needs the library.
        if types.iter().any(|t| matches!(*t, "lib" | "rlib")) {
            let others: &[&str] = if wasm { &["staticlib"] } else { &["cdylib", "staticlib"] };
            kinds.absent = others.iter().copied().filter(|kind| types.contains(kind)).collect();
            types.retain(|t| !kinds.absent.contains(t));
        }
        for kind in kinds.absent.iter().filter(|_| words.last(Name::CapLints) != Some("allow")) {
            tell("warning", &format!("crate type `{kind}` is not supported: only the library for Rust is made"), "");
        }
        let mut lib = None;
        for t in types {
            let is_lib = kinds.is_lib(t);
            if lib.is_some_and(|x| x != is_lib) {
                bad("several crate types are not supported".into());
            }
            lib = Some(is_lib);
        }
        kinds.lib = !test && lib.unwrap_or(false);
        kinds
    }
    fn is_lib(&self, kind: &str) -> bool {
        match kind {
            "bin" => false,
            "cdylib" if self.cdylib => false,
            "cdylib" | "dylib" | "staticlib" | "proc-macro" if self.test => false,
            "proc-macro" if self.procmac => false,
            "lib" | "rlib" => true,
            "sdylib" => bad("`sdylib` crate type is unstable".into()),
            _ => bad(format!("crate type `{kind}` is not supported")),
        }
    }
    /// The type of what is linked, if it is no library.
    pub fn program(&self) -> &'static str {
        if self.cdylib {
            "cdylib"
        } else if self.procmac && !self.test {
            "proc-macro"
        } else {
            "bin"
        }
    }
}
