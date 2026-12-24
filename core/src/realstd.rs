//! `--std real`: programs on the real core, alloc and std. Their images are made the first time, in a cache, from the text in the compiler (stdpack.rs) or a directory;
//! where the compiler does not take a text yet, `lib/std.patch` says what stands there instead. See tools/realstd.sh, which writes that, and docs/design/shipping-std.md.
use crate::{stdpack, target::Target};
use std::{collections::HashMap, path::{Component, Path, PathBuf}, sync::OnceLock};

/// `rust VERSION COMMIT SUM`, `= FILE`, below it `LINE FROM LENGTH TEXT`, bytes of a line that are replaced; `LINE-LINE`, lines that are blank; and `+TEXT`, a line at the end.
/// `? TARGET..`: what follows, up to the next `?`, is for these only.
const PATCH: &str = include_str!("lib/std.patch");
fn head() -> (&'static str, &'static str, &'static str) { let mut l = PATCH.lines().next().unwrap().split(' ').skip(1); (l.next().unwrap(), l.next().unwrap(), l.next().unwrap()) }

/// The crates that std is made of: (name, edition, where, options, how the targets begin that have it, or their family). All before one are known to it, but core and alloc only by `--image`.
const CRATES: &[(&str, &str, &str, &str, &str)] = &[
    ("core", "2024", "core", "--no-core", ""),
    ("alloc", "2024", "alloc", "", ""),
    // What it would do in assembler it also has in Rust.
    ("compiler_builtins", "2024", "compiler-builtins/compiler-builtins", "feature=\"compiler-builtins\" feature=\"unmangled-names\" intrinsics_enabled optimizations_enabled mem_unaligned f16_enabled f128_enabled", ""),
    ("cfg_if", "2018", "vendor/cfg-if-", "", ""),
    // `freebsd12`: what its build script says if it does not run on FreeBSD, as for the std that rustc comes with.
    ("libc", "2021", "vendor/libc-0.2", "feature=\"extra_traits\" freebsd12", ""),
    ("hashbrown", "2024", "vendor/hashbrown-", "feature=\"nightly\" feature=\"rustc-internal-api\" feature=\"core\" feature=\"alloc\"", ""),
    ("rustc_demangle", "2018", "vendor/rustc-demangle-", "", ""),
    // What finds the names and lines of a backtrace in the program's file.
    ("adler2", "2021", "vendor/adler2-", "feature=\"rustc-dep-of-std\"", "unix"),
    ("miniz_oxide", "2021", "vendor/miniz_oxide-", "feature=\"rustc-dep-of-std\"", "unix"),
    ("memchr", "2021", "vendor/memchr-", "feature=\"rustc-dep-of-std\"", "unix"),
    ("gimli", "2024", "vendor/gimli-", "feature=\"rustc-dep-of-std\" feature=\"read\" feature=\"read-core\"", "unix"),
    ("object", "2018", "vendor/object-", "feature=\"rustc-dep-of-std\" feature=\"read_core\" feature=\"elf\" feature=\"macho\" feature=\"pe\" feature=\"coff\" feature=\"unaligned\" feature=\"archive\"", "unix"),
    ("addr2line", "2018", "vendor/addr2line-", "feature=\"rustc-dep-of-std\"", "unix"),
    ("unwind", "2024", "unwind", "", ""),
    ("std_detect", "2024", "std_detect", "", ""),
    ("wasip1", "2021", "vendor/wasip1-", "feature=\"rustc-dep-of-std\"", "wasm32-wasip1"),
    ("dlmalloc", "2021", "vendor/dlmalloc-", "feature=\"rustc-dep-of-std\"", "wasm32-unknown-unknown"),
    // Ours, `wasmlink::library`.
    (crate::wasmlink::CRATE, "2021", "", "", "wasm32"),
    ("panic_abort", "2024", "panic_abort", "", ""),
    // Which of the two a program gets is told by its `-C panic`.
    ("panic_unwind", "2024", "panic_unwind", "", ""),
    ("std", "2024", "std", "backtrace_in_libstd feature=\"backtrace\"", ""),
];
/// Crates of the library that a program has only if it names them, or with `--test`: (name, edition, where, what it stands on, `` for std).
const MORE: &[(&str, &str, &str, &str)] = &[
    ("getopts", "2021", "vendor/getopts-", ""),
    ("test", "2024", "test", "getopts"),
    ("rustc_literal_escaper", "2021", "vendor/rustc-literal-escaper-", ""),
    ("proc_macro", "2024", "proc_macro", "rustc_literal_escaper"),
    // Ours, `MACROS`.
    ("derust_macros", "2021", "", "proc_macro"),
];
/// The `main` of crates of macros, with the other side of the bridge that the real `proc_macro` calls.
const MACROS: &str = concat!("#![feature(proc_macro_internals, proc_macro_diagnostic)]\n#![allow(internal_features)]\nextern crate proc_macro;\n#[allow(dead_code, unused_macros, unused_imports)]\nmod ours {\n", include_str!("lib/proc_macro.rs"), "}\n", include_str!("lib/pm_server.rs"), include_str!("lib/pm_main.rs"));
/// Of these a program may name.
pub const NAMED: &[&str] = &["test", "proc_macro", "<quote>"];
/// How `image` was called, and those of `NAMED` that turned out to be needed.
static FROM: OnceLock<(&'static Target, Option<String>, bool)> = OnceLock::new();
pub static WANTED: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(vec![]);
/// Is `name` one that is not there yet, but can be? Then another go has it.
#[cold]
pub fn want(name: &str) -> bool { FROM.get().is_some() && NAMED.iter().find(|n| **n == name).is_some_and(|n| { WANTED.lock().unwrap().push(n); true }) }
/// `--make-std`: all images for these targets, so that no compilation has to make them.
pub fn make_all(targets: &[&'static Target], src: Option<&str>) -> Result<(), String> {
    for t in targets { for bare in [false, true] { image(t, src, bare)?; for c in MORE { more_for(c.0, &(t, src.map(|s| s.into()), bare))?; } } }
    Ok(())
}
/// `--licenses`
pub fn licenses() -> Vec<u8> {
    let mut t = format!("This compiler has the library of Rust {} in it, and programs that it makes have parts of that. The text of the library was changed: lines with nothing but a comment\nare empty, and some lines are others, those that core/src/lib/std.patch lists.\n\n", head().0).into_bytes();
    t.extend(stdpack::notices().unwrap_or_default());
    t
}
/// Path of the image of `name`, one of `MORE`.
pub fn more(name: &str) -> Result<String, String> { more_for(name, FROM.get().ok_or("there is no real std")?) }
fn more_for(name: &str, from: &(&'static Target, Option<String>, bool)) -> Result<String, String> {
    let (target, src, bare) = from;
    let std = image(target, src.as_deref(), *bare)?;
    let (d, exe) = (Path::new(&std).parent().unwrap(), std::env::current_exe().map_err(|e| e.to_string())?);
    let to = d.join(format!("lib{}", name.trim_matches(['<', '>'])));
    // `proc_macro::quote!` is a macro of the compiler: here the fn that it is made of, in a program for this machine like other macros.
    if name == "<quote>" {
        if to.exists() { return Ok(to.to_string_lossy().into_owned()); }
        let (new, text) = (d.join(format!("libquote.{}-0", std::process::id())), d.join(format!("libquote.{}-1", std::process::id())));
        std::fs::write(&text, "#![feature(proc_macro_quote)]\nextern crate proc_macro;\n#[proc_macro]\npub fn quote(t: proc_macro::TokenStream) -> proc_macro::TokenStream { proc_macro::quote(t) }\n").map_err(|e| format!("cannot write to `{}`: {e}", text.display()))?;
        let o = std::process::Command::new(&exe).args(["--std", "real"]).args(src.iter().flat_map(|s| ["--rust-src", s])).args(["--crate-type", "proc-macro", "--crate-name", "quote", "--edition", "2021", "-o"]).arg(&new).arg(&text).output();
        let _ = std::fs::remove_file(&text);
        let o = o.map_err(|e| format!("cannot run `{}`: {e}", exe.display()))?;
        if !o.status.success() { return Err(format!("`quote!` does not compile\n{}", String::from_utf8_lossy(&o.stderr))); }
        std::fs::rename(&new, &to).map_err(|e| format!("cannot write to `{}`: {e}", to.display()))?;
        return Ok(to.to_string_lossy().into_owned());
    }
    if !to.exists() {
        let &(_, edition, at, below) = MORE.iter().find(|c| c.0 == name).unwrap();
        let below = if below.is_empty() { std.clone() } else { more_for(below, from)? };
        // If several compilers do it at once, the first file stays: a library works only with the image that it was made with.
        let new = d.join(format!("lib{name}.{}-0", std::process::id()));
        one(&exe, target, &source(src.as_deref())?, *bare, (name, edition, at), Some(&below), &["-C", "metadata=std"], &new)?;
        let r = std::fs::hard_link(&new, &to);
        let _ = std::fs::remove_file(&new);
        if let (Err(e), false) = (r, to.exists()) { return Err(format!("cannot write to `{}`: {e}", to.display())); }
    }
    Ok(to.to_string_lossy().into_owned())
}
const CORE_CFGS: &str = "target_c_char=\"i8\" target_c_short=\"i16\" target_c_int=\"i32\" target_c_long=\"i64\" target_c_longlong=\"i64\" target_c_float=\"f32\" target_c_double=\"f64\" target_has_atomic target_has_atomic_load_store";

/// `library/` and what the patch says, by the files below it: while a crate of these is compiled (`--rust-src` with `--library`).
/// The text too, if it is that in the compiler.
static OVER: OnceLock<(PathBuf, HashMap<&'static str, Vec<&'static str>>, Option<HashMap<&'static str, &'static [u8]>>)> = OnceLock::new();
/// The text of the crate that is compiled, if it is one of ours. It has a place among the others, `library/derust/NAME.rs`, that is the same for all images: that is a part of what the crate is (`crate_id`).
static OURS: OnceLock<(String, &'static [u8])> = OnceLock::new();
fn place_of_ours(krate: &str) -> String { format!("derust/{krate}.rs") }
/// `krate`: the one that is compiled.
pub fn overlay(src: &str, target: &Target, krate: &str) {
    let (mut m, mut on, mut file): (HashMap<&str, Vec<&str>>, _, _) = (HashMap::new(), true, "");
    for l in PATCH.lines().skip(1) {
        if let Some(t) = l.strip_prefix("? ") { on = t.split(' ').any(|t| t == target.name); } else if let Some(f) = l.strip_prefix("= ") { file = f; } else if on { m.entry(file).or_default().push(l); }
    }
    let ours = match krate { crate::wasmlink::CRATE => Some(crate::wasmlink::library(target)), "derust_macros" => Some(MACROS.into()), _ => None };
    if let Some(t) = ours { let _ = OURS.set((place_of_ours(krate), t.leak().as_bytes())); }
    let _ = OVER.set((clean(&Path::new(src).join("library")), m, (Path::new(src) == own()).then(|| stdpack::files(krate).unwrap_or_default())));
}
/// Without `.` and `..`, as far as names tell.
fn clean(p: &Path) -> PathBuf {
    let mut r = PathBuf::new();
    for c in p.components() { match c { Component::ParentDir => { r.pop(); } Component::CurDir => {} c => r.push(c) } }
    r
}
/// Stands for the directory with the text in the compiler. It is what rustc calls that of its own library, so names of files are right without more.
fn own() -> PathBuf { format!("/rustc/{}", head().1).into() }
/// The text of the file `p`, if it is in the compiler, or the patch has something about it, or it is `-`, the standard input.
pub fn patched(p: &str) -> Option<std::io::Result<&'static [u8]>> {
    // It is read once: another start from the beginning must find it, too.
    if p == "-" {
        static TEXT: OnceLock<Vec<u8>> = OnceLock::new();
        return Some(Ok(TEXT.get_or_init(|| { let mut t = vec![]; let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut t); t })));
    }
    let (dir, m, texts) = OVER.get()?;
    let p = clean(Path::new(p));
    let name = p.strip_prefix(dir).ok()?.to_str()?;
    if let Some(o) = OURS.get().filter(|o| o.0 == name) { return Some(Ok(o.1)); }
    let l = m.get(name);
    if let Some(m) = texts { let Some(&t) = m.get(name) else { return Some(Err(std::io::ErrorKind::NotFound.into())) }; if l.is_none() { return Some(Ok(t)); } }
    let l = l?;
    Some(texts.as_ref().map_or_else(|| std::fs::read(&p), |m| Ok(m[name].to_vec())).and_then(|t| apply(&t, l).map(|t| &*t.leak()).ok_or_else(|| std::io::Error::other("this is not the text that the compiler knows"))))
}
fn apply(t: &[u8], l: &[&str]) -> Option<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = t.split(|c| *c == b'\n').map(|l| l.to_vec()).collect();
    // From the end of a line to its start, so that places stay right.
    let mut edits: Vec<(usize, usize, usize, &str)> = vec![];
    for x in l {
        if let Some(x) = x.strip_prefix('+') { let n = lines.len() - 1; lines.insert(n, x.as_bytes().to_vec()); continue; }
        let (n, r) = x.split_once(' ').unwrap_or((x, ""));
        if let Some((a, b)) = n.split_once('-') { for l in lines.get_mut(a.parse::<usize>().ok()? - 1..b.parse().ok()?)? { l.clear(); } continue; }
        let mut r = r.splitn(3, ' ');
        edits.push((n.parse().ok()?, r.next()?.parse().ok()?, r.next()?.parse().ok()?, r.next().unwrap_or("")));
    }
    edits.sort_by_key(|e| std::cmp::Reverse((e.0, e.1)));
    for (n, at, len, new) in edits { let l = lines.get_mut(n - 1)?; if at + len > l.len() { return None; } l.splice(at..at + len, new.bytes()); }
    Some(lines.join(&b'\n'))
}

/// Where a crate of the library starts: `library/core/src/lib.rs`, `library/vendor/libc-0.2.177/src/lib.rs`.
fn root(lib: &Path, at: &str, name: &str) -> Option<PathBuf> {
    if lib.parent() == Some(&own()) { return stdpack::root(name).map(|r| lib.join(r)); }
    let Some(n) = at.strip_prefix("vendor/") else { return Some(lib.join(at).join("src/lib.rs")) };
    let mut l: Vec<PathBuf> = std::fs::read_dir(lib.join("vendor")).ok()?.flatten().filter(|e| e.file_name().to_str().is_some_and(|f| f.strip_prefix(n).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit() || c == '.')))).map(|e| e.path()).collect();
    l.sort();
    Some(l.pop()?.join("src/lib.rs"))
}
/// One sum over the sources of all these crates.
pub fn sum(src: &Path) -> Option<u64> {
    let lib = src.join("library");
    let mut l = vec![];
    let mut dirs: Vec<PathBuf> = CRATES.iter().map(|c| c.2).chain(MORE.iter().map(|c| c.2)).filter(|c| !c.is_empty()).map(|c| Some(root(&lib, c, "")?.parent()?.to_path_buf())).collect::<Option<_>>()?;
    dirs.extend(["backtrace/src", "stdarch/crates/core_arch/src", "portable-simd/crates/core_simd/src", "portable-simd/crates/std_float/src", "compiler-builtins/libm/src"].map(|d| lib.join(d)));
    while let Some(d) = dirs.pop() { for e in std::fs::read_dir(d).ok()?.flatten() { let p = e.path(); if p.is_dir() { dirs.push(p); } else if p.extension().is_some_and(|x| x == "rs") { l.push(p); } } }
    l.sort();
    let mut b = vec![];
    for p in l { b.extend(p.strip_prefix(&lib).ok()?.to_str()?.bytes()); b.extend(crate::image::hash(&std::fs::read(&p).ok()?).to_le_bytes()); }
    Some(crate::image::hash(&b))
}
/// The directory with `library/`: the one that is given, or that which stands for the text in the compiler.
fn source(given: Option<&str>) -> Result<PathBuf, String> {
    let Some(p) = given else { return Ok(own()) };
    let (version, _, want) = head();
    let need = format!("`--rust-src` needs the source of the library of Rust {version}");
    if !Path::new(p).join("library/core/src/lib.rs").exists() { return Err(format!("{need}: there is no `{p}/library`")); }
    if sum(Path::new(p)).is_some_and(|s| format!("{s:016x}") == want) { Ok(p.into()) } else { Err(format!("{need}, and `{p}` has another one")) }
}
/// Where images go, the best first: `DERUST_CACHE`, or the cache of the user, or if neither can be written the directory for temporary files. A compiler that cargo has just built keeps
/// them beside itself: there are many such, and they go with its directory.
fn places(exe: &Path) -> Vec<PathBuf> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
    let cache = var("DERUST_CACHE").or_else(|| exe.parent().filter(|d| d.join(".cargo-lock").exists()).map(|d| d.into())).or_else(|| {
        if cfg!(target_os = "macos") { return Some(var("HOME")?.join("Library/Caches/derust")); }
        Some(var("XDG_CACHE_HOME").or_else(|| Some(var("HOME")?.join(".cache")))?.join("derust"))
    });
    cache.into_iter().chain([std::env::temp_dir()]).collect()
}

const NAME: &str = "derust-std-"; const BARE: &str = "-O";
/// Images that nobody has used for so long go, and so often is noted that one is used.
const OLD: u64 = 24 * 3600; const NOTED: u64 = 6 * 3600;
/// How long ago a file was written, in seconds.
fn age(m: &std::fs::Metadata) -> u64 { m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(0, |t| t.as_secs()) }
/// Path of the image of std, on which programs stand; makes it and those below it if they are not there. `bare`: that for programs without checks for overflow and
/// `ub_checks()`, which lies in a directory of its own: they would have to compile again whatever has such checks. Other compilers may ask for it at the same time.
pub fn image(target: &'static Target, src: Option<&str>, bare: bool) -> Result<String, String> {
    use std::{io::Write, os::{fd::AsRawFd, unix::fs::MetadataExt}};
    if !PATCH.lines().any(|l| l.strip_prefix("? ").is_some_and(|l| l.split(' ').any(|t| t == target.name))) { return Err(format!("`--std real` is not supported for {}", target.name)); }
    let _ = FROM.set((target, src.map(|s| s.into()), bare));
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = format!("{NAME}{:016x}-{}{}", crate::image::ID, target.name, if bare { BARE } else { "" });
    let mut why = String::new();
    for dir in places(&exe) {
        let d = dir.join(&name);
        if !why.is_empty() && !d.join("libstd").exists() { eprintln!("derust: {why}; the images of the library go to `{}`", d.display()); }
        // Only what is ours.
        let mine = || std::fs::symlink_metadata(&d).is_ok_and(|m| m.is_dir() && m.uid() == unsafe { geteuid() });
        let last = d.join("libstd");
        let done = || last.exists().then(|| last.to_string_lossy().into_owned());
        if mine() { if let Some(p) = done() { used(&d); return Ok(p); } } else if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::create_dir(&d)) { if !mine() { why = format!("cannot write to `{}`: {e}", dir.display()); continue; } }
        let mut lock = match std::fs::File::options().create(true).append(true).open(d.join("lock")) { Ok(f) => f, Err(e) => { why = format!("cannot write to `{}`: {e}", d.display()); continue; } };
        // 2: alone, 4: do not wait.
        if unsafe { flock(lock.as_raw_fd(), 2 | 4) } != 0 { eprintln!("derust: waiting for another compiler that makes the images of std"); unsafe { flock(lock.as_raw_fd(), 2); } }
        if let Some(p) = done() { return Ok(p); }
        // Makes it new, too: `old` looks at its time.
        lock.set_len(0).and_then(|_| lock.write_all(MARK)).map_err(|e| format!("cannot write to `{}`: {e}", d.display()))?;
        // What a compiler left that was killed: we are alone, and without `libstd` there is no more than this.
        empty(&d);
        make(&exe, target, &source(src)?, &d, bare)?;
        // A mistake in the making is not to last.
        if let Err(e) = crate::image::open(&last.to_string_lossy(), target) { let _ = std::fs::remove_file(&last); return Err(format!("the image of std is not as it should be: {e}")); }
        old(&dir, target);
        return done().ok_or_else(|| format!("no image of std in `{}`", d.display()));
    }
    Err(why)
}
/// Removes the images in `d`.
fn empty(d: &Path) { for f in std::fs::read_dir(d).into_iter().flatten().flatten() { if f.file_name().to_str().is_some_and(is_image) { let _ = std::fs::remove_file(f.path()); } } }
/// After an error: are some of these images ours, and damaged? Then they are made again.
#[cold]
pub fn mended<'a>(on: impl Iterator<Item = &'a str>) -> bool {
    use std::os::fd::AsRawFd;
    let Some(from) = FROM.get() else { return false };
    let bad = |p: &str| crate::image::open(p, from.0).is_err_and(|e| e.starts_with("cannot use"));
    let ours: Vec<&str> = on.filter(|p| Path::new(p).parent().and_then(|d| d.file_name()?.to_str()).is_some_and(|d| d.starts_with(NAME)) && Path::new(p).file_name().and_then(|n| n.to_str()).is_some_and(is_image)).collect();
    let Some(first) = ours.iter().find(|p| bad(p)) else { return false };
    let d = Path::new(first).parent().unwrap();
    {
        let Ok(lock) = std::fs::File::options().append(true).open(d.join("lock")) else { return false };
        unsafe { flock(lock.as_raw_fd(), 2); }
        // Perhaps another compiler was here first. All others stand on that of std.
        if bad(&d.join("libstd").to_string_lossy()) { eprintln!("derust: the images in `{}` are damaged", d.display()); empty(d); } else { for p in &ours { if bad(p) { eprintln!("derust: `{p}` is damaged"); let _ = std::fs::remove_file(p); } } }
    }
    ours.iter().all(|p| { let n = Path::new(p).file_name().unwrap().to_str().unwrap(); if n == "libstd" { image(from.0, from.1.as_deref(), from.2) } else { more(&n[3..]) }.is_ok() })
}
/// Notes now and then that the images in `d` are used.
fn used(d: &Path) {
    let lock = d.join("lock");
    if std::fs::metadata(&lock).is_ok_and(|m| age(&m) > NOTED) { if let Ok(f) = std::fs::File::options().append(true).open(lock) { let _ = f.set_modified(std::time::SystemTime::now()); } }
}
/// `libcore`, or `libcore.PID-N`, which a compiler that was killed has left.
fn is_image(n: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    n.strip_prefix("lib").is_some_and(|n| { let (n, r) = n.split_once('.').unwrap_or((n, "0-0")); (CRATES.iter().any(|c| c.0 == n) || MORE.iter().any(|c| c.0 == n)) && r.split_once('-').is_some_and(|(a, b)| digits(a) && digits(b)) })
}
fn make(exe: &Path, target: &'static Target, src: &Path, d: &Path, bare: bool) -> Result<(), String> {
    eprintln!("derust: compiling the library of Rust {} for {}{} into `{}`: once for this compiler, about a second", head().0, target.name, if bare { " and `-O`" } else { "" }, d.display());
    let file = |n: &str| d.join(format!("lib{n}"));
    let l: Vec<_> = CRATES.iter().filter(|c| target.name.starts_with(c.4) || c.4 == target.family).collect();
    for (i, &&(name, edition, at, cfgs, _)) in l.iter().enumerate() {
        let mut c = vec![];
        for x in if i == 0 { CORE_CFGS } else { cfgs }.split_whitespace() { c.extend(["--cfg", x]); }
        // It then has `sin`, `pow` and so on, which our libc for WASI does not.
        if name == "compiler_builtins" && target.name == "wasm32-wasip1" { c.extend(["--cfg", "target_os=\"unknown\""]); }
        // With metadata of their own: a program may use another cfg_if or libc.
        if i == 0 { c.push("--no-core"); } else if i > 1 && name != "std" { c.extend(["-C", "metadata=std"]); }
        let on = (i != 0).then(|| file(l[i - 1].0).to_string_lossy().into_owned());
        one(exe, target, src, bare, (name, edition, at), on.as_deref(), &c, &file(name))?;
    }
    // That of std has the tables of all, and the code of the others: `image::bundle`.
    for c in l.iter().filter(|c| c.0 != "std") { let _ = std::fs::remove_file(file(c.0)); }
    Ok(())
}
/// Compiles a crate of the library on the image `on`.
#[allow(clippy::too_many_arguments)]
fn one(exe: &Path, target: &'static Target, src: &Path, bare: bool, (name, edition, at): (&str, &str, &str), on: Option<&str>, args: &[&str], to: &Path) -> Result<(), String> {
    let lib = src.join("library");
    let mut c = std::process::Command::new(exe);
    // As rustc has it; `panic=unwind` also for programs with `-C panic=abort`.
    c.args(["--library", "--crate-type", "lib", "--crate-name", name, "--edition", edition, "--target", target.name, "-C", "debug-assertions=off"]).arg("--rust-src").arg(src);
    if target.unwinds() { c.args(["-C", "panic=unwind"]); }
    if bare { c.arg("--no-checks"); }
    if src != own() { c.arg("--remap-path-prefix").arg(format!("{}={}/library", lib.display(), own().display())); }
    if let Some(p) = on { c.args(["--image", p]); }
    let r = if at.is_empty() { lib.join(place_of_ours(name)) } else { root(&lib, at, name).ok_or_else(|| format!("no `{at}` in `{}`", lib.display()))? };
    c.args(args).arg(r).arg("-o").arg(to).env("STD_ENV_ARCH", target.name.split('-').next().unwrap());
    if std::env::var_os("PRE").is_some() { c.arg("--time"); }
    let o = c.output();
    let o = o.map_err(|e| format!("cannot run `{}`: {e}", exe.display()))?;
    if std::env::var_os("PRE").is_some() { eprint!("{name}: {}", String::from_utf8_lossy(&o.stderr)); }
    if let (true, Some(p)) = (o.status.success() && !at.is_empty(), std::env::var_os("STD_FILES")) { note(p, name, to); }
    if !o.status.success() { let said = String::from_utf8_lossy(&o.stderr).lines().take(8).collect::<Vec<_>>().join("\n");
        // Killed, by a limit of memory for instance.
        return Err(format!("the real {name} does not compile\n{}", if said.is_empty() { o.status.to_string() } else { said })); }
    Ok(())
}
/// For tools/stdpack.py: adds a line for each file that the crate `name` was read from.
#[cold]
fn note(list: std::ffi::OsString, name: &str, image: &Path) {
    use std::io::Write;
    let Ok(i) = crate::image::open(&image.to_string_lossy(), FROM.get().unwrap().0) else { return };
    let (root, l) = i.sources();
    let mut l: Vec<_> = l.into_keys().collect();
    l.sort();
    let t: String = l.iter().map(|f| format!("{name} {} {}\n", (*f == root) as u8, clean(Path::new(f)).display())).collect();
    let _ = std::fs::File::options().create(true).append(true).open(list).and_then(|mut f| f.write_all(t.as_bytes()));
}
/// Takes away the images that other builds of the compiler have made in `dir` and not used for a day: 160 MB each. Only a directory of ours with nothing in it but what we
/// have made: its `lock` says so, and images begin as such. Links are not followed; if anything else is there, all stays.
fn old(dir: &Path, target: &Target) {
    use std::{io::Read, os::unix::fs::MetadataExt};
    let begins = |p: &Path, with: &[u8]| { let mut b = vec![0; with.len()]; std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut b)).is_ok() && b == with };
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name(); let Some(n) = n.to_str() else { continue };
        let Some(h) = n.strip_prefix(NAME).and_then(|r| r.strip_suffix(BARE).unwrap_or(r).strip_suffix(target.name)?.strip_suffix('-')) else { continue };
        let hex = h.len() == 16 && h.bytes().all(|c| c.is_ascii_hexdigit());
        let d = e.path();
        let Ok(m) = std::fs::symlink_metadata(&d) else { continue };
        let Ok(l) = std::fs::symlink_metadata(d.join("lock")) else { continue };
        if !hex || h == format!("{:016x}", crate::image::ID) || !m.is_dir() || m.uid() != unsafe { geteuid() } || !l.is_file() || age(&l) <= OLD || !begins(&d.join("lock"), MARK) { continue; }
        let Ok(all) = std::fs::read_dir(&d).and_then(|l| l.collect::<Result<Vec<_>, _>>()) else { continue };
        let ours = |f: &std::fs::DirEntry| f.file_type().is_ok_and(|t| t.is_file()) && f.file_name().to_str().is_some_and(|n| n == "lock" || n == "libquote" || is_image(n) && begins(&f.path(), &crate::image::MAGIC.to_le_bytes()));
        if !all.iter().all(ours) { continue; }
        // The mark goes last.
        for f in all.iter().filter(|f| f.file_name() != "lock") { let _ = std::fs::remove_file(f.path()); }
        let _ = std::fs::remove_file(d.join("lock"));
        let _ = std::fs::remove_dir(&d);
    }
}
extern "C" { fn geteuid() -> u32; fn flock(f: i32, how: i32) -> i32; }
/// What `lock` begins with.
const MARK: &[u8] = b"images of the library of Rust, made by derust\n";
