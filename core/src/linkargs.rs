//! What `-C link-arg` and `-C link-args` ask of a linker, which we have none of: we do it, or know that it changes
//! nothing for a finished program, or say that we cannot. Cargo passes the `cargo:rustc-link-arg` of build scripts in
//! the same way.
use crate::{link::LibKind, undefined::Unresolved};

/// What to do with an argument that is neither carried out nor in the lists below: `true` is an error, `false` a
/// warning. This is the only place that decides it.
const UNKNOWN_IS_ERROR: bool = true;

#[derive(Default, Clone)]
pub struct Args {
    /// As from `-l`: name or file, kind.
    pub libs: Vec<(String, LibKind)>,
    pub dirs: Vec<String>,
    /// Where the loader looks for libraries.
    pub rpath: Vec<String>,
    /// For wasm: names, and whether each must be there.
    pub exports: Vec<(String, bool)>,
    pub stack: Option<u64>,
    pub unresolved: Unresolved,
    unknown: Vec<String>,
    not_done: Vec<String>,
}

/// Carried out, with a value: behind `=`, as the next argument, or right behind it for those of one letter.
const VALUED: &str = "-l --library -L --library-path -F -framework -rpath --rpath -R -z -stack_size \
    --export --export-if-defined";
/// They change how fast, how large or how well checked a program is, or its symbols and addresses, but not what it
/// does. For the driver (`cc`), then for linkers of ELF, of the Mac, and of wasm. A `*` stands for any end.
const HARMLESS: &str = "-fuse-ld=* --ld-path=* -B* -O* -g* -s -S -x -w -v -m64 -march=* -mcpu=* -mtune=* \
    -pthread -pipe -flto* -fno-lto -fPIC -fpic -fPIE -fpie -pie -no-pie -nodefaultlibs -W* --target=* \
    --sysroot=* \
    -mmacosx-version-min=* -mmacos-version-min=* \
    --as-needed --no-as-needed --push-state --pop-state --gc-sections --no-gc-sections \
    --print-gc-sections --icf=* --threads* --thread-count=* --no-threads --hash-style=* --build-id* \
    --compress-debug-sections=* \
    --gdb-index --no-gdb-index --debug-names --eh-frame-hdr --no-eh-frame-hdr --rosegment \
    --no-rosegment --enable-new-dtags --disable-new-dtags --rpath-link=* --exclude-libs=* \
    --allow-multiple-definition \
    --no-allow-shlib-undefined --allow-shlib-undefined --warn-* --no-warn-* \
    --fatal-warnings --no-fatal-warnings --color-diagnostics* --demangle --no-demangle --verbose --stats \
    --time-trace* --pack-dyn-relocs=* \
    --sort-section=* --sort-common --relax --no-relax --no-copy-dt-needed-entries --start-group \
    --end-group --strip-all --strip-debug --discard-all --discard-locals --no-keep-memory \
    --reduce-memory-overheads --Map=* -Map=* -Bsymbolic* \
    -dead_strip -dead_strip_dylibs -headerpad* -search_paths_first -ld_classic -ld_new -ld64 \
    -no_deduplicate -no_uuid -random_uuid -reproducible -no_compact_unwind -no_fixup_chains -fixup_chains \
    -no_warn_* -no_pie \
    --stack-first --export-memory --no-entry --no-check-features --no-merge-data-segments";
/// The same, and the argument behind it belongs to it.
const HARMLESS_VALUED: &str = "-target -arch -isysroot --sysroot -syslibroot -lto_library \
    -object_path_lto -Map -m --build-id -rpath-link --rpath-link --exclude-libs -soname \
    --soname -install_name";
/// What may stand behind `-z`, besides `stack-size=`.
const HARMLESS_Z: &str = "now lazy relro norelro noexecstack text notext muldefs origin \
    separate-code noseparate-code separate-loadable-segments nostart-stop-gc start-stop-gc \
    pack-relative-relocs nopack-relative-relocs \
    combreloc nocombreloc keep-text-section-prefix max-page-size=* common-page-size=* rosegment norosegment";

/// They let a program or its plugins find its own fns by name when it runs, which few do; but the crate `pkg-config`
/// passes them on for GTK. We do not do it, and always say so as a warning.
const EXPORT_ALL: &str = "-rdynamic --export-dynamic -export_dynamic -E";

fn listed(list: &str, a: &str) -> bool {
    list.split_whitespace()
        .any(|x| x.strip_suffix('*').map_or(a == x, |x| a.starts_with(x)))
}

/// The arguments one by one, without `-Wl,` and `-Xlinker`, by which the driver passes them on.
fn single<'a>(given: &[(bool, &'a str)]) -> Vec<&'a str> {
    let words = given
        .iter()
        .flat_map(|&(many, x)| if many { x.split_whitespace().collect() } else { vec![x] });
    words
        .filter(|x| *x != "-Xlinker" && !x.is_empty())
        .flat_map(|x| x.strip_prefix("-Wl,").map_or_else(|| vec![x], |x| x.split(',').collect()))
        .collect()
}
/// `0x100000` or `1048576`; the linker of the Mac takes only the first, with or without `0x`.
fn number(s: &str, hex: bool) -> Option<u64> {
    match s.strip_prefix("0x") {
        Some(s) => u64::from_str_radix(s, 16).ok(),
        None => u64::from_str_radix(s, if hex { 16 } else { 10 }).ok(),
    }
}

fn read(given: &[(bool, &str)]) -> Args {
    let mut o = Args::default();
    let mut kind = LibKind::Dynamic;
    let mut l = single(given).into_iter();
    while let Some(x) = l.next() {
        match x {
            "-Bstatic" | "-static-libgcc" => {
                if x == "-Bstatic" {
                    kind = LibKind::Static;
                }
                continue;
            }
            "-Bdynamic" => {
                kind = LibKind::Dynamic;
                continue;
            }
            "--unresolved-symbols=ignore-all"
            | "--unresolved-symbols=ignore-in-object-files"
            | "--unresolved-symbols=import-dynamic"
            | "--allow-undefined"
            | "--import-undefined" => {
                o.unresolved = Unresolved::Allowed;
                continue;
            }
            "--unresolved-symbols=report-all" | "--unresolved-symbols=ignore-in-shared-libs" | "--no-undefined" => {
                o.unresolved = Unresolved::Error;
                continue;
            }
            "--warn-unresolved-symbols" => {
                o.unresolved = Unresolved::Warning;
                continue;
            }
            "-undefined" => {
                o.unresolved = match l.next() {
                    Some("dynamic_lookup" | "suppress") => Unresolved::Allowed,
                    Some("warning") => Unresolved::Warning,
                    _ => Unresolved::Error,
                };
                continue;
            }
            "--error-unresolved-symbols" => {
                o.unresolved = Unresolved::Error;
                continue;
            }
            _ => {}
        }
        if x.ends_with(".a") && !x.starts_with('-') {
            o.libs.push((x.into(), LibKind::Archive));
            continue;
        }
        if !x.starts_with('-') && (x.ends_with(".so") || x.ends_with(".dylib") || x.contains(".so.")) {
            o.libs.push((x.into(), LibKind::Shared));
            continue;
        }
        // `--name=value`, `--name value`, `-nvalue`.
        let (name, value) = match x.split_once('=') {
            Some((n, v)) if listed(VALUED, n) => (n, Some(v)),
            _ => (x, None),
        };
        let short = VALUED.split(' ').find(|n| {
            n.len() == 2
                && x.len() > 2
                && x.starts_with(n)
                && x != "-ld_classic"
                && x != "-ld_new"
                && x != "-ld64"
                && x != "-lto_library"
        });
        let (name, value) = match short {
            Some(n) if value.is_none() && !listed(VALUED, name) => (n, Some(&x[2..])),
            _ => (name, value),
        };
        if !listed(VALUED, name) {
            if listed(EXPORT_ALL, x) {
                o.not_done.push(x.into());
            } else if listed(HARMLESS_VALUED, x) {
                l.next();
            } else if !listed(HARMLESS, x) {
                o.unknown.push(x.into());
            }
            continue;
        }
        let Some(v) = value.or_else(|| l.next()) else {
            o.unknown.push(x.into());
            continue;
        };
        match name {
            // `-l:file` is a file with that very name.
            "-l" | "--library" if v.starts_with(':') => o.unknown.push(format!("-l{v}")),
            "-l" | "--library" => o.libs.push((v.into(), kind)),
            "-framework" => o.libs.push((v.into(), LibKind::Framework)),
            "-L" | "--library-path" | "-F" => o.dirs.push(v.into()),
            "-rpath" | "--rpath" | "-R" => o.rpath.push(v.into()),
            "--export" | "--export-if-defined" => o.exports.push((v.into(), name == "--export")),
            "-stack_size" => match number(v, true) {
                Some(n) => o.stack = Some(n),
                None => o.unknown.push(format!("-stack_size {v}")),
            },
            _ => match v.strip_prefix("stack-size=").map(|n| number(n, false)) {
                Some(Some(n)) => o.stack = Some(n),
                None if v == "undefs" => o.unresolved = Unresolved::Allowed,
                None if v == "defs" => o.unresolved = Unresolved::Error,
                None if listed(HARMLESS_Z, v) => {}
                _ => o.unknown.push(format!("-z {v}")),
            },
        }
    }
    o
}

/// Reads those of the command line, for a crate that is linked. `given`: is it a list with spaces, as of `link-args`,
/// and the text.
pub fn of(given: &[(bool, &str)]) -> Args {
    let o = read(given);
    if let Some(x) = o.not_done.first() {
        crate::opts::tell(
            "warning",
            &format!(
                "the link argument `{x}` is not carried out: the program will not find its own functions by name \
                with `dlsym`"
            ),
            "",
        );
    }
    if !o.unknown.is_empty() {
        let text = format!(
            "derust links programs itself, and does not know what to do for the link argument{} `{}`",
            if o.unknown.len() == 1 { "" } else { "s" },
            o.unknown.join("`, `")
        );
        crate::opts::tell(if UNKNOWN_IS_ERROR { "error" } else { "warning" }, &text, "");
        if UNKNOWN_IS_ERROR {
            std::process::exit(1);
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn of(s: &str) -> Args {
        read(&[(true, s)])
    }
    #[test]
    fn carried_out() {
        let o = of("-lz -l ssl -Wl,-Bstatic,-lx,-Bdynamic -Wl,-rpath,$ORIGIN/lib -Wl,-rpath=/b -L/c -L /d -framework \
            Metal ./libk.a /l/libm.so.1 -Wl,-z,stack-size=65536 --export=f --export-if-defined=g -Xlinker -rpath -Xlinker /e");
        let libs: Vec<_> = o.libs.iter().map(|x| (&x.0[..], x.1)).collect();
        assert_eq!(
            libs,
            [
                ("z", LibKind::Dynamic),
                ("ssl", LibKind::Dynamic),
                ("x", LibKind::Static),
                ("Metal", LibKind::Framework),
                ("./libk.a", LibKind::Archive),
                ("/l/libm.so.1", LibKind::Shared)
            ]
        );
        assert_eq!(
            (o.rpath.join(" "), o.dirs.join(" "), o.stack),
            ("$ORIGIN/lib /b /e".into(), "/c /d".into(), Some(65536))
        );
        assert_eq!(o.exports, [("f".into(), true), ("g".into(), false)]);
        assert!(o.unknown.is_empty(), "{:?}", o.unknown);
        assert_eq!(of("-Wl,-stack_size,0x800000").stack, Some(0x800000));
        // One argument with a space in it.
        assert_eq!(read(&[(false, "-L/a b")]).dirs, ["/a b"]);
    }
    #[test]
    fn unresolved() {
        for (given, how) in [
            ("-Wl,--no-undefined -Wl,-z,defs", Unresolved::Error),
            ("-Wl,--unresolved-symbols=ignore-all", Unresolved::Allowed),
            ("-Wl,-z,undefs", Unresolved::Allowed),
            ("-Wl,--warn-unresolved-symbols", Unresolved::Warning),
            ("-Wl,-z,undefs,-z,defs", Unresolved::Error),
            ("-Wl,-undefined,dynamic_lookup", Unresolved::Allowed),
            ("-undefined error", Unresolved::Error),
        ] {
            let o = of(given);
            assert_eq!((o.unresolved, o.unknown), (how, vec![]), "{given}");
        }
    }
    #[test]
    fn harmless() {
        let l = "-fuse-ld=mold -fuse-ld=/usr/bin/mold -Wl,-O1,--as-needed,--sort-common -Wl,-z,relro,-z,now -znow \
            -Wl,--icf=all -Wl,--threads=1 -Wl,-ld_classic -ld_new -undefined dynamic_lookup -Wl,-dead_strip -isysroot \
            /x -Wl,--build-id=sha1 -s -pthread -arch arm64 -Wl,-headerpad_max_install_names -Wl,--no-rosegment \
            -Wl,--compress-debug-sections=zstd";
        let o = of(l);
        assert!(
            o.unknown.is_empty() && o.libs.is_empty() && o.dirs.is_empty(),
            "{:?} {:?} {:?}",
            o.unknown,
            o.libs,
            o.dirs
        );
    }
    #[test]
    fn unknown() {
        assert_eq!(of("-Wl,--export-dynamic -rdynamic").not_done.len(), 2);
        assert_eq!(
            of("-Tlink.x -nostartfiles -static -Wl,--defsym=a=1 -sectcreate -z odd a.o -l:libz.so.1").unknown,
            ["-Tlink.x", "-nostartfiles", "-static", "--defsym=a=1", "-sectcreate", "-z odd", "a.o", "-l:libz.so.1"]
        );
    }
}
