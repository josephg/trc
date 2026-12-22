//! The command line: what rustc takes, as far as cargo needs it, and a few options of our own.
use crate::target::{self, Target};
use std::sync::OnceLock;

#[derive(Clone)]
pub struct Opts {
    pub input: String, pub target: &'static Target, pub threads: usize, pub time: bool, pub map: bool, pub reps: usize,
    pub cfgs: Vec<String>, pub name: String, pub lib: bool, pub edition: String, pub metadata: String,
    /// Names of crates and where their images are; the image that every crate stands on (`--image`, else the compiler's own): all crates in it can be named.
    pub externs: Vec<(String, String)>, pub base: Option<String>,
    /// Files to write; none if empty.
    pub bin: String, pub rlib: String, pub rmeta: String, pub dep: String,
    /// The program or library that a file for make is about.
    pub about: String,
}
/// Report as cargo wants it: `--error-format=json`; and what was written, for `--json=artifacts`.
pub static JSON: OnceLock<bool> = OnceLock::new();
fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() { match c { '"' => o += "\\\"", '\\' => o += "\\\\", '\n' => o += "\\n", c if c < ' ' => o += &format!("\\u{:04x}", c as u32), c => o.push(c) } }
    o + "\""
}
pub fn error(msg: &str, at: &str) {
    if JSON.get().is_none() { eprintln!("error: {msg}{at}"); return; }
    eprintln!("{{\"$message_type\":\"diagnostic\",\"message\":{},\"code\":null,\"level\":\"error\",\"spans\":[],\"children\":[],\"rendered\":{}}}", json(msg), json(&format!("error: {msg}{at}\n\n")));
}
/// Tells that `file` is written.
pub fn wrote(file: &str, what: &str) { if JSON.get() == Some(&true) { eprintln!("{{\"$message_type\":\"artifact\",\"artifact\":{},\"emit\":\"{what}\"}}", json(file)); } }
fn bad(m: String) -> ! { eprintln!("error: {m}"); std::process::exit(2) }
const USAGE: &str = "usage: derust INPUT.rs [-o OUTPUT] [--crate-type bin|lib] [--crate-name NAME] [--extern NAME=FILE] [--edition YEAR] [--target T] [--cfg X] [--emit link,metadata,dep-info] [--out-dir DIR] [-C metadata=X] [-C extra-filename=X] [--print X] [--image FILE] [-j N] [--dep-info FILE] [--time]";
/// Pretend to be this rustc.
const VERSION: &str = "1.100.0";

pub fn parse(args: &[String]) -> Opts {
    // (option, its value) and what is not an option.
    let (mut l, mut free): (Vec<(&str, &str)>, Vec<&str>) = (vec![], vec![]);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        i += 1;
        if a == "-" || !a.starts_with('-') { free.push(a); continue; }
        let mut value = || { i += 1; args.get(i - 1).unwrap_or_else(|| bad(format!("`{a}` needs a value"))).as_str() };
        if a.starts_with("--") {
            let (n, v) = a.split_once('=').map_or((a, None), |(n, v)| (n, Some(v)));
            match n {
                "--time" | "--map" | "--verbose" | "--version" | "--help" | "--test" => l.push((n, "")),
                "--target" | "--cfg" | "--check-cfg" | "--dep-info" | "--reps" | "--crate-type" | "--crate-name" | "--extern" | "--edition" | "--emit" | "--out-dir" | "--codegen" | "--print" | "--error-format" | "--json" | "--cap-lints" | "--color" | "--diagnostic-width" | "--remap-path-prefix" | "--image"
                    | "--warn" | "--allow" | "--deny" | "--forbid" | "--force-warn" => l.push((if n == "--codegen" { "-C" } else { n }, v.unwrap_or_else(value))),
                _ => bad(format!("unknown option `{a}`\n{USAGE}")),
            }
            continue;
        }
        match a { "-g" | "-O" | "-v" | "-V" | "-h" => { l.push((a, "")); continue; } "-vV" | "-Vv" => { l.extend([("-v", ""), ("-V", "")]); continue; } _ => {} }
        let Some(n) = a.get(..2).filter(|n| matches!(*n, "-o" | "-j" | "-C" | "-L" | "-l" | "-W" | "-A" | "-D" | "-F" | "-Z")) else { bad(format!("unknown option `{a}`\n{USAGE}")) };
        l.push((n, if a.len() > 2 { &a[2..] } else { value() }));
    }
    let all = |n: &str| -> Vec<&str> { l.iter().filter(|x| x.0 == n).map(|x| x.1).collect() };
    let last = |n: &str| all(n).last().copied();
    let has = |n: &str| last(n).is_some();
    if has("-h") || has("--help") { println!("{USAGE}"); std::process::exit(0); }
    if has("-V") || has("--version") {
        println!("rustc {VERSION} (derust)");
        if has("-v") || has("--verbose") { println!("binary: rustc\ncommit-hash: {:016x}\ncommit-date: unknown\nhost: {}\nrelease: {VERSION}", crate::image::ID, target::host().name); }
        std::process::exit(0);
    }
    let target = last("--target").map_or(target::host(), |t| target::find(t).unwrap_or_else(|| bad(format!("unknown target `{t}`; known: {}", target::TARGETS.map(|t| t.name).join(", ")))));
    if let Some(f) = last("--error-format") { if f.starts_with("json") { let _ = JSON.set(all("--json").iter().any(|x| x.split(',').any(|x| x == "artifacts"))); } }
    let codegen = |n: &str| all("-C").iter().rev().find_map(|x| x.split_once('=').filter(|x| x.0 == n).map(|x| x.1.to_string())).unwrap_or_default();
    let (mut types, extra) = (vec![], codegen("extra-filename"));
    for t in all("--crate-type").iter().flat_map(|t| t.split(',')) { types.push(t); }
    if free.len() > 1 { bad(format!("several files given: `{}` and `{}`", free[0], free[1])); }
    let name = last("--crate-name").map_or_else(|| free.first().map_or(String::new(), |i| std::path::Path::new(i).file_stem().map_or(String::new(), |s| s.to_string_lossy().replace('-', "_"))), |n| n.into());
    let dir = last("--out-dir").map_or(String::new(), |d| format!("{}/", d.trim_end_matches('/')));
    if has("--print") {
        for p in all("--print") { print(p, target, &types, &format!("{name}{extra}")); }
        std::process::exit(0);
    }
    let Some(input) = free.first() else { bad(format!("no input file\n{USAGE}")) };
    if has("--test") { bad("`--test` is not supported".into()); }
    let mut lib = None;
    for t in types { let l = match t { "bin" => false, "lib" | "rlib" => true, _ => bad(format!("crate type `{t}` is not supported")) }; if lib.is_some_and(|x| x != l) { bad("several crate types are not supported".into()); } lib = Some(l); }
    let lib = lib.unwrap_or(false);
    let out = last("-o");
    let stem = format!("{dir}{}{name}{extra}", if lib { "lib" } else { "" });
    let mut o = Opts {
        input: input.to_string(), target, time: has("--time"), map: has("--map"), threads: last("-j").map_or(0, |n| n.parse().unwrap_or_else(|_| bad("-j needs a number".into()))), reps: last("--reps").map_or(1, |n| n.parse().unwrap_or_else(|_| bad("--reps needs a number".into()))),
        cfgs: all("--cfg").iter().map(|x| x.to_string()).collect(), edition: last("--edition").unwrap_or("2021").into(), metadata: codegen("metadata"), lib, base: match last("--image") { Some("none") => None, Some(x) => Some(x.into()), None => crate::image::own(target) },
        externs: vec![], bin: String::new(), rlib: String::new(), rmeta: String::new(), dep: last("--dep-info").unwrap_or("").into(), about: String::new(), name,
    };
    if !matches!(o.edition.as_str(), "2015" | "2018" | "2021" | "2024") { bad(format!("unknown edition `{}`", o.edition)); }
    if o.name.is_empty() || !o.name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') || o.name.as_bytes()[0].is_ascii_digit() { if lib || has("--crate-name") { bad(format!("invalid crate name `{}`", o.name)); } }
    for e in all("--extern") {
        // `[priv,noprelude,..:]name[=file]`
        let (n, f) = e.split_once('=').unwrap_or((e, ""));
        let n = n.rsplit_once(':').map_or(n, |x| x.1);
        let f = if !f.is_empty() { f.into() } else { all("-L").iter().map(|d| format!("{}/lib{n}.rlib", d.split_once('=').map_or(*d, |d| d.1))).find(|f| std::path::Path::new(f).exists()).unwrap_or_else(|| bad(format!("can't find crate for `{n}`"))) };
        o.externs.push((n.into(), f));
    }
    let emit: Vec<(&str, Option<&str>)> = all("--emit").iter().flat_map(|e| e.split(',')).map(|e| e.split_once('=').map_or((e, None), |(e, f)| (e, Some(f)))).collect();
    let emit = if emit.is_empty() { vec![("link", None)] } else { emit };
    let alone = emit.len() == 1;
    for (e, f) in emit {
        let given = f.map(|f| f.to_string()).or(out.filter(|_| alone).map(|o| o.to_string()));
        match e {
            "link" if lib => o.rlib = given.or(out.map(|o| o.into())).unwrap_or(format!("{stem}.rlib")),
            "link" => o.bin = given.or(out.map(|o| o.into())).unwrap_or(if dir.is_empty() && !has("--crate-name") { "a.out".into() } else { format!("{stem}{}", if target.arch == target::Arch::Wasm32 { ".wasm" } else { "" }) }),
            "metadata" => o.rmeta = given.unwrap_or(format!("{dir}lib{}{extra}.rmeta", o.name)),
            "dep-info" => o.dep = given.unwrap_or(format!("{dir}{}{extra}.d", o.name)),
            _ => bad(format!("`--emit {e}` is not supported")),
        }
    }
    o.about = [&o.bin, &o.rlib, &o.rmeta].into_iter().find(|x| !x.is_empty()).cloned().unwrap_or_default();
    o
}
fn print(what: &str, target: &Target, types: &[&str], stem: &str) {
    match what {
        "cfg" => for c in target.cfgs() { println!("{c}"); },
        "crate-name" => println!("{stem}"),
        "file-names" => for t in if types.is_empty() { &["bin"] } else { types } { match *t { "bin" => println!("{stem}{}", if target.arch == target::Arch::Wasm32 { ".wasm" } else { "" }), "lib" | "rlib" => println!("lib{stem}.rlib"), "staticlib" => println!("lib{stem}.a"), _ => println!("lib{stem}.{}", if target.name.contains("apple") { "dylib" } else { "so" }) } }, // cargo wants a line for each
        "sysroot" => println!("{}", std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_string_lossy().into_owned())).unwrap_or_default()),
        "target-list" => for t in target::TARGETS { println!("{}", t.name); },
        "split-debuginfo" => println!("off"),
        "target-libdir" | "native-static-libs" => {}
        _ => bad(format!("`--print {what}` is not supported")),
    }
}
