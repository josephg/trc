//! `#[target_feature]`, `-C target-feature` and `-C target-cpu`: which there are, and who may call whom. The code that
//! we make uses what `isa` has.
use crate::{glob::*, lex::*, target::Arch};
use rustc_hash::FxHashMap;
use std::sync::OnceLock;

/// A letter for the processor, the name, `-` or the feature of the language that it needs, and those that come with it.
static TABLE: &str = include_str!("target_features.txt");
/// Processors with what they have, made by tools/cpus.py from what rustc says: a letter for the machine, the name, the
/// features. `x86-64-v3+` and its kin are ours: a level of the psABI with what the machines of it have besides.
static CPUS: &str = include_str!("cpus.txt");

/// What of the features the code generator itself makes use of, where nobody asked for an instruction: `G::isa`. That a
/// processor has them is said by `-C target-cpu` or `-C target-feature`.
pub mod isa {
    pub const POPCNT: u32 = 1;
    pub const SSE41: u32 = 2;
    pub const AVX: u32 = 4;
    pub const LZCNT: u32 = 8;
    /// `tzcnt`.
    pub const BMI1: u32 = 16;
    /// Shifts that change no flags and leave their operand.
    pub const BMI2: u32 = 32;
}
/// The features in `l`, for `G::isa`.
pub fn isa(a: Arch, l: &[String]) -> u32 {
    if a != Arch::X64 {
        return 0;
    }
    [
        ("popcnt", isa::POPCNT),
        ("sse4.1", isa::SSE41),
        ("avx", isa::AVX),
        ("lzcnt", isa::LZCNT),
        ("bmi1", isa::BMI1),
        ("bmi2", isa::BMI2),
    ]
    .iter()
    .filter(|f| l.iter().any(|x| x == f.0))
    .fold(0, |bits, f| bits | f.1)
}

fn letter(a: Arch) -> &'static str {
    match a {
        Arch::Arm64 => "a ",
        Arch::X64 => "x ",
        Arch::Wasm32 => "w ",
    }
}
/// What `name` needs and what comes with it.
fn find(a: Arch, name: &str) -> Option<(&'static str, &'static str)> {
    // By the letter and the name. It is asked for at each call of a fn that has some, which are many in libraries.
    static ROWS: OnceLock<FxHashMap<(&str, &str), (&str, &str)>> = OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        let row = |l: &'static str| {
            let (letter, l) = l.split_at_checked(2)?;
            let (name, l) = l.split_once(' ')?;
            Some(((letter, name), l.split_once(' ').unwrap_or((l, ""))))
        };
        // The first of a name counts.
        TABLE.lines().rev().filter_map(row).collect()
    });
    rows.get(&(letter(a), name)).copied()
}
/// Adds `name` and all that come with it.
fn add(a: Arch, name: &str, l: &mut Vec<String>) {
    if l.iter().any(|x| x == name) {
        return;
    }
    l.push(name.into());
    for n in find(a, name).map_or("", |x| x.1).split_whitespace() {
        add(a, n, l);
    }
}
/// What `-C target-cpu=CPU` and the `-C target-feature`s in `l` make of the features `base` of a target.
pub fn chosen(a: Arch, base: &str, cpu: &str, l: &[&str]) -> Result<Vec<String>, String> {
    let mut r: Vec<String> = base.split(' ').map(|x| x.to_string()).collect();
    if cpu == "native" {
        if a != crate::target::host().arch {
            return Err("`-C target-cpu=native` is only for the machine that the compiler runs on".into());
        }
        for n in host() {
            add(a, n, &mut r);
        }
    } else if !cpu.is_empty() {
        let Some(has) = cpus(a).find_map(|(name, has)| (name == cpu).then_some(has)) else {
            return Err(format!(
                "unsupported: `-C target-cpu={cpu}`; `--print target-cpus` lists those that there are"
            ));
        };
        for n in has.split_whitespace() {
            add(a, n, &mut r);
        }
    }
    for x in l.iter().flat_map(|x| x.split(',')).filter(|x| !x.is_empty()) {
        let (on, n) = match x.split_at(1) {
            ("+", n) => (true, n),
            ("-", n) => (false, n),
            _ => {
                return Err(format!(
                    "unknown feature specified for \
                `-Ctarget-feature`: `{x}`: features must begin with a `+` to enable or `-` to disable it"
                ))
            }
        };
        // This one says how to link.
        if n != "crt-static" && find(a, n).is_none() {
            return Err(format!("unknown feature specified for `-Ctarget-feature`: `{n}`"));
        }
        if on {
            add(a, n, &mut r);
        } else {
            r.retain(|x| {
                let mut w = vec![];
                add(a, x, &mut w);
                !w.iter().any(|y| y == n)
            });
        }
    }
    r.sort();
    Ok(r)
}
/// The processor that a program is made for if nobody says. On x86-64 it is not that of rustc, which is any since 2003:
/// see docs/design/targets.md.
pub fn usual(a: Arch) -> &'static str {
    match a {
        Arch::X64 => "x86-64-v3+",
        _ => "",
    }
}
/// Names of processors, with their features.
fn cpus(a: Arch) -> impl Iterator<Item = (&'static str, &'static str)> {
    CPUS.lines()
        .filter_map(move |l| l.strip_prefix(letter(a)))
        .map(|l| l.split_once(' ').unwrap_or((l, "")))
        .chain((a != Arch::Arm64).then_some(("generic", "")))
        .chain((a == Arch::Wasm32).then_some(("mvp", "")))
}
/// What `--print target-cpus` says.
pub fn processors(a: Arch) -> String {
    let mut l: Vec<&str> = cpus(a).map(|c| c.0).collect();
    l.sort_unstable();
    l.dedup();
    let native = if a == crate::target::host().arch {
        "    native          - Select the CPU of the current host.\n"
    } else {
        ""
    };
    let names: String = l.iter().map(|n| format!("    {n}\n")).collect();
    format!("Available CPUs for this target:\n{native}{names}\n")
}
/// What `--print target-features` says for the target of this name, or nothing if its processor is unknown. We have no
/// names of LLVM's own.
pub fn listed(target: &str) -> Option<String> {
    let a = match target.split('-').next()? {
        "aarch64" | "arm64" => Arch::Arm64,
        "x86_64" | "i686" | "i586" => Arch::X64,
        "wasm32" => Arch::Wasm32,
        _ => return None,
    };
    let mut names: Vec<&str> = TABLE
        .lines()
        .filter_map(|l| l.strip_prefix(letter(a))?.split(' ').next())
        .filter(|n| find(a, n).is_some_and(|x| x.0 != "!"))
        .chain(["crt-static"])
        .collect();
    names.sort_unstable();
    names.dedup();
    Some(format!(
        "Features supported by rustc for this target:\n{}\nCode-generation features supported by LLVM for \
        this target:\n\nUse +feature to enable a feature, or -feature to disable it.\n",
        names.iter().map(|n| format!("    {n}\n")).collect::<String>()
    ))
}
/// What the processor has on which the compiler runs.
fn host() -> Vec<&'static str> {
    macro_rules! list {
        ($m:ident $($n:tt)*) => { [$(($n, std::arch::$m!($n))),*].into_iter().filter(|x| x.1).map(|x| x.0).collect() }
    }
    #[cfg(target_arch = "aarch64")]
    {
        let mut l: Vec<&'static str> = list!(is_aarch64_feature_detected "aes" "bf16" "bti" "crc" "dit" "dotprod" "dpb"
            "dpb2"
            "fcma"
            "fhm"
            "flagm"
            "fp16"
            "frintts"
            "i8mm"
            "jsconv"
            "lse"
            "neon"
            "paca"
            "pacg"
            "rcpc"
            "rcpc2"
            "rdm"
            "sb"
            "sha2"
            "sha3"
            "ssbs");
        // macOS does not tell all by themselves, but the name: `Apple M1 Pro`.
        if cfg!(target_os = "macos") {
            let said = std::process::Command::new("/usr/sbin/sysctl")
                .args(["-n", "machdep.cpu.brand_string"])
                .output();
            let said = said
                .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase())
                .unwrap_or_default();
            let name = said.split_whitespace().take(2).collect::<Vec<_>>().join("-");
            l.extend(cpus(Arch::Arm64).filter(|c| c.0 == name).flat_map(|c| c.1.split_whitespace()));
        }
        l
    }
    #[cfg(target_arch = "x86_64")]
    {
        let mut l: Vec<&'static str> = list!(is_x86_feature_detected "adx" "aes" "avx" "avx2" "avx512bf16"
            "avx512bitalg"
            "avx512bw"
            "avx512cd"
            "avx512dq"
            "avx512f"
            "avx512ifma"
            "avx512vbmi"
            "avx512vbmi2"
            "avx512vl"
            "avx512vnni"
            "avx512vpopcntdq"
            "bmi1"
            "bmi2"
            "cmpxchg16b"
            "f16c"
            "fma"
            "fxsr"
            "gfni"
            "lzcnt"
            "movbe"
            "pclmulqdq"
            "popcnt"
            "rdrand"
            "rdseed"
            "sha"
            "sse"
            "sse2"
            "sse3"
            "sse4.1"
            "sse4.2"
            "sse4a"
            "ssse3"
            "vaes"
            "vpclmulqdq"
            "xsave"
            "xsavec"
            "xsaveopt"
            "xsaves");
        // `std` does not know these.
        let (leaf7, more) = (std::arch::x86_64::__cpuid_count(7, 0), std::arch::x86_64::__cpuid(0x8000_0001));
        l.extend((leaf7.ebx >> 23 & 1 != 0).then_some("clflushopt"));
        l.extend((more.ecx & 1 != 0).then_some("lahfsahf"));
        l.extend((more.ecx >> 8 & 1 != 0).then_some("prfchw"));
        l
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        vec![]
    }
}
/// Calls `f` with each name in `#[target_feature(enable = "a,b", ..)]` at `p`.
fn names(g: &G, p: u32, end: u32, f: &mut dyn FnMut(u32, &str)) {
    let mut q = p + 2;
    while q + 1 < end {
        if g.tok(q).kind() != k::IDENT
            || g.name(g.tok(q).payload()) != "enable"
            || g.tok(q + 1) != k::EQ
            || g.tok(q + 2).kind() != k::STR
        {
            return crate::attr::malformed(g, p, end);
        }
        let s = str_bytes(g.lit(g.tok(q + 2).payload()), 0);
        for n in String::from_utf8_lossy(&s).split(',') {
            f(q + 2, n);
        }
        q += 4;
    }
}
/// Are those of the attribute at `p` known?
#[cold]
pub fn check(g: &G, p: u32, end: u32) {
    let a = g.target.arch;
    names(g, p, end, &mut |q, n| match find(a, n) {
        None => crate::attr::refuse(g, end, q, format!("the feature named `{n}` is not valid for this target")),
        Some(("!", _)) if !crate::inside() => {
            crate::attr::refuse(g, end, q, format!("target feature `{n}` cannot be enabled with `#[target_feature]`"))
        }
        // Those features change nothing else, so they are not in unstable.rs: who names one somewhere has it.
        Some((x, _)) if x != "-" && !crate::inside() && !g.writes(x) => {
            crate::attr::refuse(g, end, q, format!("the target feature `{n}` is currently unstable"))
        }
        _ => {}
    });
}
impl G {
    /// See `Fx::level`.
    #[cold]
    pub fn level(&self, f: Option<FnId>) -> u32 {
        // A body of the library is the same from its image and read anew, whatever the processor of the program.
        let of_library = f.is_some_and(|f| self.in_lib(self.fns[f].module));
        let mut l: Vec<String> = if of_library {
            self.target.base.split_whitespace().map(String::from).collect()
        } else {
            self.features.clone()
        };
        if let Some(f) = f {
            self.features_of(&self.fns[f], &mut l);
        }
        let has = |n: &str| l.iter().any(|x| x == n);
        ["avx512bw", "avx512f", "avx2", "avx", "sse4.2", "sse4.1", "ssse3"]
            .iter()
            .position(|n| has(n))
            .map_or(0, |i| 7 - i as u32)
            | (has("fma") as u32) << 3
            | (has("avx512fp16") as u32) << 4
    }
    #[cold]
    pub fn has_feature(&self, f: Option<FnId>, n: &str) -> bool {
        let mut l: Vec<String> = self.features.clone();
        if let Some(f) = f {
            self.features_of(&self.fns[f], &mut l);
        }
        l.iter().any(|x| x == n)
    }
    /// Does fn `caller` say that it has all features that fn `callee` says it has?
    #[cold]
    pub fn has_all_features_of(&self, caller: Option<FnId>, callee: FnId) -> bool {
        let (mut own, mut asked) = (vec![], vec![]);
        if let Some(caller) = caller {
            self.features_of(&self.fns[caller], &mut own);
        }
        self.features_of(&self.fns[callee], &mut asked);
        // What every processor of the target has is not among those that a feature brings with it.
        let is_base = |feature: &str| !own.is_empty() && self.target.base.split_whitespace().any(|base| base == feature);
        asked.iter().all(|feature| own.contains(feature) || is_base(feature))
    }
    /// The features that fn `f` says it has.
    fn features_of(&self, f: &Func, l: &mut Vec<String>) {
        // Back over the attributes, to where the item before ends.
        let mut p = self.fn_start(f);
        while p > 1 && self.tok(p - 1).kind() == k::RB {
            let (mut q, mut d) = (p - 1, 1);
            while d != 0 && q > 0 {
                q -= 1;
                match self.tok(q).kind() {
                    k::RB => d += 1,
                    k::LB => d -= 1,
                    _ => {}
                }
            }
            if q == 0 || self.tok(q - 1) != k::HASH {
                break;
            }
            p = q - 1;
        }
        crate::attr::each(self, p, f.sig, &mut |p, end| {
            if self.name(self.tok(p).payload()) == "target_feature" {
                names(self, p, end, &mut |_, n| add(self.target.arch, n, l));
            }
        });
    }
}
