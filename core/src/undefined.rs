//! Names that a program imports and no library has. Without a linker nobody would say so before the program starts, and
//! then it does not. What we know of the libraries: `elf::GLIBC`, `elf::FBSD` and libsystem.txt, the unwinder's fns,
//! the files that `-l` names, and only for what is in none of these the libraries or the SDK of this machine.
use crate::{
    cg::{Gen, RelocTarget},
    glob::*,
    insts::CodeRef,
    link::{extern_name_places, system_dirs, Batch, FnPlace, Native, Order},
    util::*,
};
use std::collections::HashSet;

/// What is to be done with such a name, by the linker arguments.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Unresolved {
    #[default]
    Error,
    Warning,
    Allowed,
}

/// libgcc_s has them, on FreeBSD too.
const UNWINDER: [&str; 18] = [
    "_Unwind_Backtrace",
    "_Unwind_DeleteException",
    "_Unwind_FindEnclosingFunction",
    "_Unwind_Find_FDE",
    "_Unwind_ForcedUnwind",
    "_Unwind_GetCFA",
    "_Unwind_GetDataRelBase",
    "_Unwind_GetGR",
    "_Unwind_GetIP",
    "_Unwind_GetIPInfo",
    "_Unwind_GetLanguageSpecificData",
    "_Unwind_GetRegionStart",
    "_Unwind_GetTextRelBase",
    "_Unwind_RaiseException",
    "_Unwind_Resume",
    "_Unwind_Resume_or_Rethrow",
    "_Unwind_SetGR",
    "_Unwind_SetIP",
];

/// The C library, and the others that every program of rustc is linked with, but for libgcc_s.
const OF_GLIBC: [&str; 6] = ["libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1", "libutil.so.1"];
/// On FreeBSD also those that std and the crate libc name in any case.
const OF_FREEBSD: [&str; 10] = [
    "libc.so.7",
    "libm.so.5",
    "libthr.so.3",
    "librt.so.1",
    "libutil.so.9",
    "libexecinfo.so.1",
    "libkvm.so.7",
    "libmemstat.so.3",
    "libprocstat.so.1",
    "libdevstat.so.7",
];

/// So many callers are told of each name.
const CALLERS: usize = 3;

/// All that the code of the program is found by.
pub struct Code<'a, C> {
    pub cgs: &'a [C],
    pub order: &'a Order,
    pub places: &'a VArr<FnPlace, FnId>,
}

/// Of the names `open` nothing is known so far: says which of them nobody has. A library of the machine that turns out
/// to have one is added to those of the program.
pub fn check<C: Gen>(g: &G, code: &Code<C>, mut open: Vec<&str>, libs: &mut Native) {
    let how = g.orders.link.unresolved;
    open.retain(|n| !UNWINDER.contains(n));
    if how == Unresolved::Allowed || open.is_empty() {
        return;
    }
    if g.target.os != "macos" {
        look_further(g, code, open, how, libs);
        return;
    }
    let mac::Missing { names, unread } = mac::missing(open, libs);
    if names.is_empty() {
        return;
    }
    if unread.is_empty() {
        report(g, code, &names);
        return;
    }
    // On a Mac somebody without an SDK would hear this of right programs.
    if cfg!(not(target_os = "macos")) {
        let more = format!(
            ": of {}, which may have it, nothing is known here (the variable SDKROOT can name an SDK of macOS)",
            unread.join(" and ")
        );
        names.iter().for_each(|name| warn(name, &more));
    }
}
/// Nobody has the names `missing`: says so, if the linker arguments do not allow it.
#[cold]
pub fn report<C: Gen>(g: &G, code: &Code<C>, missing: &[&str]) {
    match g.orders.link.unresolved {
        Unresolved::Error => undefined(g, code, missing),
        Unresolved::Warning => missing.iter().for_each(|name| warn(name, "")),
        Unresolved::Allowed => {}
    }
}

#[cold]
fn look_further<C: Gen>(g: &G, code: &Code<C>, mut missing: Vec<&str>, how: Unresolved, libs: &mut Native) {
    for file in &libs.files {
        // One that cannot be read may have them all.
        let Some(has) = std::fs::read(file).ok().and_then(|f| exported(&f)) else {
            return;
        };
        missing.retain(|n| !has.contains(*n));
    }
    let of_system: &[&str] = if g.target.os == "freebsd" {
        &OF_FREEBSD
    } else {
        &OF_GLIBC
    };
    let more: Vec<String> = of_system.iter().map(|x| x.to_string()).chain(libs.dynamic.clone()).collect();
    let mut is_here = false;
    for file in &more {
        if missing.is_empty() {
            return;
        }
        let read = system_dirs(g).iter().find_map(|d| std::fs::read(format!("{d}/{file}")).ok());
        let Some(has) = read.and_then(|f| exported(&f)) else {
            continue;
        };
        is_here |= file == of_system[0];
        let before = missing.len();
        missing.retain(|n| !has.contains(*n));
        // The C library is loaded in any case.
        if missing.len() != before && file != of_system[0] && !libs.dynamic.contains(file) {
            libs.dynamic.push(file.clone());
        }
    }
    if missing.is_empty() {
        return;
    }
    // Of FreeBSD the tables have all names, of glibc those that are older than most of its systems.
    let is_known = is_here || g.target.os == "freebsd";
    if how == Unresolved::Error && is_known {
        undefined(g, code, &missing);
    }
    let known = if is_known {
        ""
    } else {
        ": whether the system that the program is for has it is not known here"
    };
    missing.iter().for_each(|name| warn(name, known));
}
fn warn(name: &str, more: &str) {
    crate::opts::tell("warning", &format!("undefined symbol: `{name}`{more}"), "");
}

mod mac {
    use crate::link::Native;
    use std::{collections::HashSet, path::Path};

    /// The names of libraries of the system, by tools/libsystem.py: behind the path of each what it has, or hands on.
    /// In front of a name is how much of it is as in the one before.
    const LISTED: &str = include_str!("libsystem.txt");
    const LIBSYSTEM: &str = "/usr/lib/libSystem.dylib";

    pub struct Missing<'a> {
        /// Nobody whose names are known has them.
        pub names: Vec<&'a str>,
        /// The libraries of the program that nothing here tells the names of.
        pub unread: Vec<String>,
    }
    /// Which of the names `open` nobody has. The libraries of the system are no files, not even on a Mac: the SDK,
    /// where there is one, has a text about each. They are not loaded for this, since then their code would run here.
    pub fn missing<'a>(mut open: Vec<&'a str>, libs: &Native) -> Missing<'a> {
        without_listed(LIBSYSTEM, &mut open);
        #[cfg(target_os = "macos")]
        open.retain(|n| !loader::in_libsystem(n));
        let mut unread = vec![];
        for file in &libs.files {
            if open.is_empty() {
                break;
            }
            match std::fs::read(file).ok().and_then(|f| exported(&f)) {
                Some(has) => open.retain(|n| !has.contains(*n)),
                // One that cannot be read, or that hands on what others have, may have them all.
                None => unread.push(format!("`{file}`")),
            }
        }
        let is_of_system = |l: &&String| l.starts_with("/usr/lib/") || l.starts_with("/System/");
        let mut todo: Vec<String> = libs.dynamic.iter().filter(is_of_system).cloned().collect();
        // An SDK may be newer than the list.
        todo.push(LIBSYSTEM.into());
        let sdk = sdk();
        let mut next = 0;
        while let Some(library) = todo.get(next).filter(|_| !open.is_empty()).cloned() {
            next += 1;
            let is_listed = without_listed(&library, &mut open);
            let Some(text) = described(sdk.as_deref(), &library) else {
                if !is_listed {
                    unread.push(format!("`{library}`"));
                }
                continue;
            };
            open.retain(|n| !is_named(&text, n));
            for more in handed_on(&text) {
                if !todo.contains(&more) {
                    todo.push(more);
                }
            }
        }
        Missing { names: open, unread }
    }
    /// Leaves of the names those that `library` does not have. False if it is not in the list.
    fn without_listed(library: &str, open: &mut Vec<&str>) -> bool {
        let mut lines = LISTED.lines().skip_while(|line| *line != library);
        let is_listed = lines.next().is_some();
        let mut name = String::new();
        for line in lines.take_while(|line| !line.starts_with('/')) {
            name.truncate((line.as_bytes()[0] - b'A') as usize);
            name.push_str(&line[1..]);
            open.retain(|n| *n != name);
        }
        is_listed
    }

    #[cfg(target_os = "macos")]
    mod loader {
        use std::ffi::{c_char, c_int, c_void, CString};
        extern "C" {
            fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
            fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
        }
        const RTLD_LAZY: c_int = 1;
        const RTLD_NOLOAD: c_int = 0x10;

        pub fn in_libsystem(name: &str) -> bool {
            let Ok(name) = CString::new(name) else { return false };
            // SAFETY: both get strings that end; this program has libSystem itself, so nothing is loaded.
            unsafe {
                let library = dlopen(c"/usr/lib/libSystem.B.dylib".as_ptr(), RTLD_LAZY | RTLD_NOLOAD);
                library.is_null() || !dlsym(library, name.as_ptr()).is_null()
            }
        }
    }

    fn sdk() -> Option<String> {
        let of_xcode = "/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk";
        let usual = ["/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk", of_xcode];
        let given = std::env::var("SDKROOT").ok();
        given
            .into_iter()
            .chain(usual.map(String::from))
            .find(|d| Path::new(&format!("{d}/usr/lib/libSystem.tbd")).is_file())
    }

    /// What the SDK, or a folder given by `-L` or `-F`, says of a library: `libz.dylib` is described in `libz.tbd`,
    /// `libobjc.A.dylib` in `libobjc.tbd`, `X.framework/Versions/A/X` in `X.framework/X.tbd`.
    fn described(sdk: Option<&str>, library: &str) -> Option<String> {
        let stem = library.strip_suffix(".dylib").unwrap_or(library);
        let without_version = stem.rsplit_once('.').map_or(stem, |x| x.0);
        let in_folder = match stem.rfind(".framework/") {
            Some(at) => stem[..at].rfind('/').map_or(stem, |from| &stem[from..]),
            None => &stem[stem.rfind('/')?..],
        };
        let mut places: Vec<String> = vec![];
        for folder in crate::image::DIRS.lock().unwrap().iter() {
            places.push(format!("{folder}{in_folder}"));
        }
        for sdk in sdk {
            places.extend([format!("{sdk}{stem}"), format!("{sdk}{without_version}")]);
        }
        places.iter().find_map(|p| std::fs::read_to_string(format!("{p}.tbd")).ok())
    }

    /// Does the text list `name`? There it is `_name`, in quotes if it has a `$`. A class is listed by its own name.
    fn is_named(text: &str, name: &str) -> bool {
        let class = ["OBJC_CLASS_$_", "OBJC_METACLASS_$_"].iter().find_map(|p| name.strip_prefix(p));
        let wanted = class.map_or_else(|| format!("_{name}"), String::from);
        let ends = |c: Option<char>| c.is_none_or(|c| matches!(c, ' ' | ',' | '\'' | '[' | ']' | '\n'));
        text.match_indices(&wanted)
            .any(|(at, x)| ends(text[..at].chars().next_back()) && ends(text[at + x.len()..].chars().next()))
    }

    /// The libraries whose names it has as well. Those whose texts are in the same file are found there.
    fn handed_on(text: &str) -> Vec<String> {
        let Some((_, list)) = text.split_once("reexported-libraries:") else {
            return vec![];
        };
        let list = &list[..list.find("\nexports:").or(list.find("\n...")).unwrap_or(list.len())];
        let is_elsewhere = |l: &&str| l.starts_with('/') && !text.contains(&format!("install-name:    '{l}'"));
        list.split('\'').filter(is_elsewhere).map(String::from).collect()
    }

    /// The names that library `file` offers. `None` if it is none for this machine, or hands on what others have.
    fn exported(file: &[u8]) -> Option<HashSet<String>> {
        const SYMTAB: u32 = 2;
        const REEXPORT_DYLIB: u32 = 0x8000_001f;
        const ARM64: u32 = 0x0100_000c;
        const NLIST: usize = 16;
        const EXTERNAL: u8 = 1;
        const TYPE: u8 = 0xe;
        let number = |at: usize| Some(u32::from_le_bytes(file.get(at..at.checked_add(4)?)?.try_into().unwrap()));
        // Several files in one, whose header is big-endian.
        if number(0)? == 0xcafe_babe_u32.swap_bytes() {
            let count = number(4)?.swap_bytes() as usize;
            let part = (0..count.min(16))
                .map(|i| 8 + i * 20)
                .find(|at| number(*at) == Some(ARM64.swap_bytes()))?;
            let from = number(part + 8)?.swap_bytes() as usize;
            return file.get(from..).filter(|_| from != 0).and_then(exported);
        }
        if number(0)? != 0xfeed_facf || number(4)? != ARM64 {
            return None;
        }
        let mut names = HashSet::new();
        let mut at = 32;
        for _ in 0..number(16)? {
            match number(at)? {
                REEXPORT_DYLIB => return None,
                SYMTAB => {
                    let [symbols, count, strings] = [8, 12, 16].map(|i| number(at + i));
                    let (symbols, strings) = (symbols? as usize, strings? as usize);
                    for i in 0..count? as usize {
                        let symbol = symbols + i * NLIST;
                        let kind = *file.get(symbol + 4)?;
                        if kind & EXTERNAL != 0 && kind & TYPE != 0 {
                            let name = file.get(strings + number(symbol)? as usize..)?.split(|c| *c == 0).next()?;
                            names.insert(String::from_utf8_lossy(name.strip_prefix(b"_").unwrap_or(name)).into_owned());
                        }
                    }
                }
                _ => {}
            }
            at += number(at + 4)? as usize;
        }
        Some(names)
    }
}

fn undefined<C: Gen>(g: &G, code: &Code<C>, missing: &[&str]) -> ! {
    let places = extern_name_places(g, missing[0]);
    let mut error = CompileError::new(places.declared, format!("undefined symbol: `{}`", missing[0]));
    for name in missing {
        if *name != missing[0] {
            error = error.note(format!("undefined symbol: `{name}`"));
        }
        let targets = extern_name_places(g, name).targets;
        let callers = referrers(g, code, &targets);
        for c in callers.iter().take(CALLERS) {
            error = error.note(format!("`{name}` is referenced by `{c}`"));
        }
        if callers.len() > CALLERS {
            error = error.note(format!("`{name}` is referenced {} more times", callers.len() - CALLERS));
        }
        if targets.is_empty() {
            error = error.note(format!("`{name}` is referenced by a static library"));
        }
    }
    error
        .help(
            "some `extern` functions couldn't be found; some native libraries may need to be installed or have \
            their path specified",
        )
        .raise()
}

/// The fns whose code refers to one of `targets`, in the order of the source.
fn referrers<C: Gen>(g: &G, code: &Code<C>, targets: &[RelocTarget]) -> Vec<String> {
    let order = code.order;
    // The address of a fn may stand in an object.
    let stands_for = |x: usize| {
        order
            .code_objects
            .iter()
            .find(|c| c.0 as usize == x)
            .map(|c| RelocTarget::Code(c.1))
    };
    let is_wanted = |t: RelocTarget| {
        let t = match t {
            RelocTarget::Address(x) => RelocTarget::Code(x),
            RelocTarget::Object(x) => stands_for(x).unwrap_or(t),
            t => t,
        };
        targets.contains(&t)
    };
    let mut found: Vec<CodeRef> = vec![];
    for (k, b) in order.batches.iter().enumerate() {
        for r in b.relocs(code.cgs).iter().filter(|r| is_wanted(r.refers_to())) {
            let Some(who) = owner(g, code, k, b, r.at) else {
                continue;
            };
            if !found.contains(&who) {
                found.push(who);
            }
        }
    }
    // As they stand in the source: how the code of a project lies depends on more than the crate.
    let place = |c: &CodeRef| {
        let f = c
            .as_fn()
            .map_or_else(|| g.inst(c.as_instance().unwrap() as usize).f, CallableBits::from);
        g.order(g.srcpos(g.ftok(f)))
    };
    found.sort_by_cached_key(place);
    let mut names = crate::symbols::Writer::new(g);
    let named = found.into_iter().map(|f| {
        names.clear();
        names.out.clear();
        names.code(f);
        String::from_utf8_lossy(&names.out).into_owned()
    });
    named.collect()
}

/// The fn or instance that has its code at `at` in batch `k`, which is `b`.
fn owner<C>(g: &G, code: &Code<C>, k: usize, b: &Batch, at: u32) -> Option<CodeRef> {
    if let Some(i) = code.order.batch_of.iter().position(|x| *x as usize == k) {
        return Some(CodeRef::of_instance(i as u32));
    }
    let begins = |f: FnId| {
        let (batch, from) = code.places[f].batch()?;
        (g.fns[f].has_body() && g.fns[f].np == 0 && batch as usize == k && from <= at).then_some((from, f))
    };
    b.fns().filter_map(begins).max_by_key(|x| x.0).map(|x| CodeRef::of_fn(x.1))
}

/// The names that library `file` offers to programs. `None` if it has no table of its sections, by which they are
/// found.
fn exported(file: &[u8]) -> Option<HashSet<String>> {
    const SECTION: usize = 64;
    const SYMBOL: usize = 24;
    const DYNSYM: u64 = 11;
    let number = |at: usize, size: usize| {
        let mut bytes = [0; 8];
        bytes[..size].copy_from_slice(file.get(at..at.checked_add(size)?)?);
        Some(u64::from_le_bytes(bytes))
    };
    if file.get(..6)? != b"\x7fELF\x02\x01" {
        return None;
    }
    let (sections, count) = (number(40, 8)? as usize, number(60, 2)? as usize);
    let section = |i: usize| sections + i * SECTION;
    let symbols = (0..count).map(section).find(|at| number(at + 4, 4) == Some(DYNSYM))?;
    let (from, size) = (number(symbols + 24, 8)? as usize, number(symbols + 32, 8)? as usize);
    let strings = number(section(number(symbols + 40, 4)? as usize) + 24, 8)? as usize;

    let mut names = HashSet::new();
    for at in (from..from + size).step_by(SYMBOL) {
        let (is_local, is_defined) = (number(at + 4, 1)? >> 4 == 0, number(at + 6, 2)? != 0);
        if is_defined && !is_local {
            let name = file.get(strings + number(at, 4)? as usize..)?.split(|c| *c == 0).next()?;
            names.insert(String::from_utf8_lossy(name).into_owned());
        }
    }
    Some(names)
}
