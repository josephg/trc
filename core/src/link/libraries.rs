//! The libraries of a program: what the attributes, the command line and the other crates ask for, and the files of it.
use crate::glob::*;

/// What a library is asked for as. The order and the numbers are those of images.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LibKind {
    Dynamic,
    Framework,
    Static,
    /// A static one, by its file.
    Archive,
    /// A dynamic one, by its file.
    Shared,
}

impl LibKind {
    const ALL: [LibKind; 5] =
        [LibKind::Dynamic, LibKind::Framework, LibKind::Static, LibKind::Archive, LibKind::Shared];

    /// As `#[link(kind = "..")]` and `-l KIND=..` name it.
    pub fn named(name: &str) -> Option<LibKind> {
        match name {
            "dylib" => Some(LibKind::Dynamic),
            "framework" => Some(LibKind::Framework),
            "static" => Some(LibKind::Static),
            _ => None,
        }
    }
    /// For images.
    pub fn number(self) -> u64 {
        self as u64
    }
    pub fn of_number(n: u64) -> Option<LibKind> {
        Self::ALL.get(usize::try_from(n).ok()?).copied()
    }
}

/// What the attributes and the command line of this crate say, in the order of the source, each once.
pub fn own_libs(g: &G) -> Vec<(String, LibKind)> {
    let mut from_attributes = g.libs.lock().unwrap().clone();
    from_attributes.sort();
    let mut libs = g.crates.last().unwrap().libs.clone();
    for (_, name, kind) in from_attributes {
        if !libs.contains(&(name.clone(), kind)) {
            libs.push((name, kind));
        }
    }
    libs
}

/// The libraries of the program, without those of C, which are there anyway.
#[derive(Default)]
pub struct Native {
    /// The names by which the loader finds the dynamic ones.
    pub dynamic: Vec<String>,
    /// The files of these, as far as they are files here.
    pub files: Vec<String>,
    /// The files of the static ones.
    pub archives: Vec<String>,
    /// The first one that is nowhere. Who only asks what there is need not mind: if nobody names its crate, nobody
    /// needs it.
    missing: Option<CompileError>,
}

/// Where the system has its libraries, if it is one like that of the target, and there they are files.
pub fn system_dirs(g: &G) -> &'static [&'static str] {
    if g.target.name != crate::target::host().name {
        return &[];
    }
    match g.target.os {
        "linux" => &[
            "/lib/x86_64-linux-gnu",
            "/usr/lib/x86_64-linux-gnu",
            "/lib64",
            "/usr/lib64",
            "/lib",
            "/usr/lib",
            "/usr/local/lib",
        ],
        "freebsd" => &["/lib", "/usr/lib", "/usr/local/lib"],
        _ => &[],
    }
}

/// `soname`: what a file says that its name is, or `None` if it is no library.
pub fn native_libs(g: &G, soname: &dyn Fn(&[u8]) -> Option<String>) -> Native {
    let mut native = native_libs_here(g, soname);
    match native.missing.take() {
        Some(e) => e.raise(),
        None => native,
    }
}

/// Does the program take in static libraries? One that is not there is told when the program is put together.
pub fn has_static_libs(g: &G) -> bool {
    !native_libs_here(g, &|_| Some(String::new())).archives.is_empty()
}

fn native_libs_here(g: &G, soname: &dyn Fn(&[u8]) -> Option<String>) -> Native {
    // Those of the crates that depend on others come first, as a linker wants them.
    let mut wanted: Vec<(String, LibKind)> = vec![];
    let of_others = g.crates.iter().rev().skip(1).flat_map(|c| c.libs.iter().cloned());
    for x in of_others.chain(own_libs(g)) {
        if !wanted.contains(&x) {
            wanted.push(x);
        }
    }
    let (mut dynamic, mut files, mut archives) = (vec![], vec![], vec![]);
    if wanted.is_empty() {
        return Native::default();
    }
    let mut missing: Option<CompileError> = None;
    let mut lacks = |why: Why, text: String| {
        missing.get_or_insert_with(|| CompileError::new(0, text).because(why));
    };

    let mac = g.target.os == "macos";
    let dirs = crate::image::DIRS.lock().unwrap().clone();
    let system_dirs = system_dirs(g);
    let in_dirs = |file: &str| {
        dirs.iter()
            .map(|d| &d[..])
            .chain(system_dirs.iter().copied())
            .map(|d| format!("{d}/{file}"))
            .find(|p| std::path::Path::new(p).is_file())
    };
    let find = |file: &str| in_dirs(file).or_else(|| if system_dirs.is_empty() { None } else { of_gcc(file) });

    for (name, kind) in wanted {
        if matches!(kind, LibKind::Archive | LibKind::Shared) && !std::path::Path::new(&name).is_file() {
            lacks(Why::OfLinker, format!("cannot find the library `{name}`"));
            continue;
        }
        if kind == LibKind::Archive {
            archives.push(name);
            continue;
        }
        if g.target.os == "freebsd" && kind == LibKind::Dynamic {
            if let Some(x) = crate::elf::BSD.iter().find(|x| x.0 == name) {
                dynamic.push(x.1.into());
                continue;
            }
        }
        if kind != LibKind::Framework && matches!(&name[..], "c" | "m" | "pthread" | "dl" | "rt" | "util" | "System") {
            continue;
        }
        // What gets a panic up the stack. For linkers there is only a script somewhere, the loader knows it by this
        // name.
        if !mac && kind == LibKind::Dynamic && name == "gcc_s" {
            dynamic.push("libgcc_s.so.1".into());
            continue;
        }
        if kind == LibKind::Framework && !mac {
            fail(0, "link kind `framework` is only supported on Apple targets");
        }

        let file = if kind == LibKind::Framework {
            format!("{name}.framework/{name}")
        } else if kind == LibKind::Shared {
            name.clone()
        } else if mac {
            format!("lib{name}.dylib")
        } else {
            format!("lib{name}.so")
        };
        let archive = || find(&format!("lib{name}.a"));
        if kind == LibKind::Static {
            match archive() {
                Some(file) => archives.push(file),
                None => lacks(Why::Ordinary, no_static(&name)),
            }
            continue;
        }
        // As a linker, takes a static one if there is no other.
        let path = if kind == LibKind::Shared {
            Some(name.clone())
        } else {
            find(&file)
        };
        if path.is_none() {
            if let Some(p) = archive() {
                archives.push(p);
                continue;
            }
        }

        files.extend(path.clone());
        let its_name = match path {
            Some(p) => std::fs::read(&p)
                .ok()
                .and_then(|f| soname(&f))
                .unwrap_or_else(|| crate::fail::unsupported(0, format!("unsupported: `{p}` is no library for this target"))),
            None if !mac => {
                lacks(Why::OfLinker, format!("cannot find the library `{name}`: `{file}` is not in a directory given by `-L`"));
                continue;
            }
            None if kind == LibKind::Framework => format!("/System/Library/Frameworks/{file}"),
            None => format!("/usr/lib/{file}"),
        };
        // The libraries of a Mac are in a cache and not in files: only the loader knows whether there is such a one.
        #[cfg(target_os = "macos")]
        if mac && its_name.starts_with('/') {
            if !crate::system::is_library(&its_name) {
                lacks(Why::OfLinker, format!(
                    "cannot find the library `{name}`: neither in a directory given by `-L`, nor as `{its_name}`"
                ));
                continue;
            }
        }
        // A library may be made without a name in it: then its file is the name.
        let its_name = if its_name.is_empty() { file } else { its_name };
        if !dynamic.contains(&its_name) {
            dynamic.push(its_name);
        }
    }
    Native { dynamic, files, archives, missing }
}

/// The file `file` in the directory of the newest gcc: what C++ needs is there.
#[cold]
fn of_gcc(file: &str) -> Option<String> {
    let versions = std::fs::read_dir("/usr/lib/gcc/x86_64-linux-gnu").ok()?;
    let number = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split('.').next()?.parse().ok())
            .unwrap_or(0u32)
    };
    versions
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(file).is_file())
        .max_by_key(|p| number(p))
        .map(|p| p.join(file).to_string_lossy().into_owned())
}

/// What to say of a static library that is nowhere.
fn no_static(name: &str) -> String {
    format!(
        "could not find native static library `{name}`, perhaps an -L flag is missing? There is no `lib{name}.a` in \
        the directories that it gives"
    )
}

/// The static libraries of a library must be there when it is made, though only a program needs them.
pub fn check_static_libs(g: &G) {
    for (name, kind) in own_libs(g) {
        let there = |d: &String| std::path::Path::new(&format!("{d}/lib{name}.a")).is_file();
        if kind == LibKind::Static && !crate::image::DIRS.lock().unwrap().iter().any(there) {
            fail(0, no_static(&name));
        }
    }
}
