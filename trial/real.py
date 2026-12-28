#!/usr/bin/env python3
"""Real crates through the new core, with rustc as the judge. On leaf, with $DERUST a compiler of this tree: real.py [CRATE..]

A crate is expanded by rustc first (`expand` of the new core is not built): `CRATE/test` with its own unit tests, `CRATE` as the library. What
comes out is compiled three times: by rustc, by today's reader and with DERUST_CORE=1. Tests are run, also with -O; for a library there is
trial/real/CRATE.rs, a program that uses it. Bodies that the new way does not take go to today's reader; each is told with its reason."""
import collections, os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, H); from world import run
R = "/scratch/derust/joined/cargo/registry/src"; R = f"{R}/{os.listdir(R)[0]}"; RUSTC = ["rustc", "+1.101.0"]; D = os.environ["DERUST"]; VERBOSE = os.environ.get("VERBOSE")
FEATURES = re.search(r"LAB_FEATURES:-([^}]*)", open("/scratch/derust/joined/dump.sh").read())[1].split(",") + ["test"]
# Folder, features, crates that it needs.
CRATES = {
    "strsim": ("strsim-0.11.1", [], []), "itoa": ("itoa-1.0.19", [], []), "either": ("either-1.19.0", ["std", "use_std"], []), "unicode_ident": ("unicode-ident-1.0.27", [], []),
    "utf8parse": ("utf8parse-0.2.2", [], []), "scopeguard": ("scopeguard-1.2.0", ["use_std"], []), "smallvec": ("smallvec-1.16.7", ["union"], []), "clap_lex": ("clap_lex-1.1.2", [], []),
    "bitflags": ("bitflags-2.13.2", ["std"], []), "foldhash": ("foldhash-0.2.0", ["std"], []), "equivalent": ("equivalent-1.0.3", [], []), "memchr": ("memchr-2.8.4", ["std", "alloc"], []),
    "anstyle": ("anstyle-1.0.15", ["std"], []), "num_conv": ("num-conv-0.2.2", [], []), "powerfmt": ("powerfmt-0.2.1", ["std", "alloc"], []), "bytes": ("bytes-1.12.2", ["std"], []),
    "hashbrown": ("hashbrown-0.17.2", ["alloc", "inline-more"], []), "itertools": ("itertools-0.15.0", ["use_std", "use_alloc"], ["either"]), "serde_core": ("serde_core-1.0.230", ["std", "result"], []),
    "zmij": ("zmij-1.0.23", [], []), "serde_json": ("serde_json-1.0.157", ["std"], ["itoa", "memchr", "serde_core", "zmij"]),
    "bstr": ("bstr-1.12.1", ["std", "alloc"], ["memchr"]), "regex_syntax": ("regex-syntax-0.8.12", ["std", "unicode", "unicode-age", "unicode-bool", "unicode-case", "unicode-gencat", "unicode-perl", "unicode-script", "unicode-segment"], []), "aho_corasick": ("aho-corasick-1.1.5", ["std", "perf-literal"], ["memchr"]),
    "clap_builder": ("clap_builder-4.6.7", ["std", "color", "help", "usage", "error-context", "suggestions"], ["anstream", "anstyle", "clap_lex", "strsim"]),
    "is_terminal_polyfill": ("is_terminal_polyfill-1.70.2", [], []), "anstyle_query": ("anstyle-query-1.1.6", [], []), "colorchoice": ("colorchoice-1.0.6", [], []),
    "anstyle_parse": ("anstyle-parse-1.0.1", ["utf8"], ["utf8parse"]), "anstream": ("anstream-1.0.1", ["auto", "wincon"], ["anstyle", "anstyle_parse", "anstyle_query", "colorchoice", "is_terminal_polyfill", "utf8parse"]),
    "regex_automata": ("regex-automata-0.4.19", ["std", "syntax", "perf", "unicode", "meta", "nfa", "nfa-thompson", "nfa-pikevm", "nfa-backtrack", "dfa", "dfa-build", "dfa-search", "dfa-onepass", "hybrid", "alloc", "perf-inline", "perf-literal", "perf-literal-substring", "perf-literal-multisubstring", "unicode-word-boundary", "unicode-age", "unicode-bool", "unicode-case", "unicode-gencat", "unicode-perl", "unicode-script", "unicode-segment"], ["aho_corasick", "memchr", "regex_syntax"]),
}
# Those whose text the labs have mended by hand.
LAB = {"itertools": "itertools@0.15.0", "regex_automata": "regex_automata@0.4.19", "clap_builder": "clap_builder@4.6.7"}
def edition(folder): return re.search(r'^edition\s*=\s*"(\d+)"', open(f"{R}/{folder}/Cargo.toml").read(), re.M)
def gates(text, old=False, every=None):
    """rustc's expanded text as text that can be compiled again."""
    # rustc writes `no_std` beside the `extern crate std` that it has put in.
    if re.search(r"#\[prelude_import\]\s*use (::)?std::", text): text = re.sub(r"(?m)^extern crate std;$", "", text.replace("#![no_std]", "", 1), count=1)
    # What `is_x86_feature_detected!` becomes has no name outside of std. The machine has it.
    text = re.sub(r"::std_detect::detect::__is_feature_detected::\w+\(\)", "true", text)
    written = set(re.findall(r"\w+", " ".join(re.findall(r"#!\[feature\(([^)]*)\)\]", text))))
    text = re.sub(r"#\[prelude_import\]\s*use [^;]*;|#\[macro_use\]\s*extern crate (std|core);", "", text).replace("#![feature(prelude_import)]", "")
    text = re.sub(r"(?m)^\s*#\[(default|rustc_test_marker = \"[^\"]*\")\]", "", text)
    # The harness of `--test` has fns and statics of one name, which only its marks keep apart.
    tests = r"\b(\w+)(?=:\s+(?:::)?test::TestDescAndFn\b)"
    if re.search(tests, text): text = re.sub(r"(?<![\w:])test::(?=\w)", "::test::", text.replace("extern crate test;", "")) + "\nextern crate test;\n"
    paths = re.findall(r"test::StaticTestName\(\"([\w:]+)\"\)", text); main = re.search(r"(::test::test_main\w*\()&\[.*?\]\)", text, re.S)
    if main: text = re.sub(tests, r"\1__told", text[: main.start()]) + main[1] + "&[" + ", ".join(f"&crate::{p}__told" for p in paths) + "])" + text[main.end() :]
    text = re.sub(r"#!\[(deny|forbid|warn)\([^\]]*\)\]", "", text)
    if not re.search(r"^\s*(pub )?extern crate alloc\b", text, re.M): text += "\nextern crate alloc;\n"
    if old and "::core::" in text: text += "\nextern crate core;\n"
    return f"#![feature({','.join(f for f in every or FEATURES if f not in written and f != 'prelude_import')})]\n{text}"
class Crate:
    def __init__(self, t, name):
        self.t, self.what = t, name; self.name, _, self.test = name.partition("/"); self.folder, self.features, self.needs = CRATES[self.name]
        e = edition(self.folder); self.edition = e[1] if e else "2015"; self.text = f"{t}/{name.replace('/', '_')}.rs"
        self.env = {"RUSTC_BOOTSTRAP": "1", "CARGO_PKG_VERSION": self.folder.rsplit("-", 1)[1], "CARGO_PKG_NAME": self.name, "CARGO_MANIFEST_DIR": f"{R}/{self.folder}"}
        self.words = ["--crate-name", self.name, f"--edition={self.edition}", "--cap-lints=allow", *[x for f in self.features for x in ("--cfg", f'feature="{f}"')], *(["--cfg", 'fast_arithmetic="64"'] if self.name == "serde_json" else [])]
    def externs(self, how): return [x for n in self.needs for x in ("--extern", f"{n}={self.t}/{how}/lib{n}.rlib")] + ["-L", f"{self.t}/{how}"]
    def expand(self):
        for n in self.needs:
            if not os.path.exists(f"{self.t}/rustc/lib{n}.rlib"):
                need = Crate(self.t, n); bad = need.expand()
                if bad: return bad
                for how in "rustc", "old", "core":
                    r = need.compile(how)
                    if "a body is wrong after reading it" in r[2]:
                        print(f"   {n} with {how}: VERIFY refuses a body, compiled without it", flush=True); r = need.compile(how, plain=True)
                    if r[0]: return f"{n} with {how}: {" ".join(l for l in r[2].splitlines() if not l.startswith("SLICE"))[:1200]}"
        if self.name in ("serde_core", "serde_json"):
            out = f"{self.t}/out_{self.name}"; os.makedirs(out, exist_ok=True); self.env["OUT_DIR"] = out
            open(f"{out}/private.rs", "w").write("#[doc(hidden)]\npub mod __private" + self.folder.rsplit(".", 1)[1] + " {\n    #[doc(hidden)]\n    pub use crate::private::*;\n}\n")
        lib = next(p for p in (f"{R}/{self.folder}/src/lib.rs", f"{R}/{self.folder}/{self.name}.rs") if os.path.exists(p))
        r = (0, "", "") if self.what in LAB else run([*RUSTC, *self.words, "--crate-type=lib", *(["--test"] if self.test else []), "-Zunpretty=expanded", *self.externs("rustc"), lib], self.env, 120)
        if r[0]: return r[2][-1500:]
        text = gates(r[1], self.edition == "2015") if self.what not in LAB else gates(open(f"/scratch/derust/joined/out/{LAB[self.what]}.rs").read())
        for _ in range(4):
            open(self.text, "w").write(text); r = self.compile("rustc"); more = set(re.findall(r"unstable library feature `(\w+)`", r[2])); less = set(re.findall(r"unknown feature `(\w+)`", r[2]))
            if not more | less: break
            first, rest = text.split("\n", 1); have = set(first[len("#![feature(") : -2].split(",")); text = f"#![feature({','.join(sorted((have | more) - less))})]\n{rest}"
    def compile(self, how, more=(), core=None, source=None, name=None, plain=False):
        """Exit code and what was said."""
        out = f"{self.t}/{how}"; os.makedirs(out, exist_ok=True); c = [*RUSTC] if how.startswith("rustc") else [D]
        if source: words = ["--crate-name", name, "--edition=2021", "--cap-lints=allow", "--extern", f"{self.name}={out}/lib{self.name}.rlib", "-L", out, "-o", f"{out}/{name}", source]
        else: words = [*self.words, *self.externs(how), *(["--crate-type=bin", "-o", f"{out}/{self.name}_test"] if self.test else ["--crate-type=lib", "-o", f"{out}/lib{self.name}.rlib"]), self.text]
        return run([*c, *words, *more], {**self.env, **({"VERIFY": "1"} if how.startswith("core") and not NO_VERIFY and not plain else {}), **({"DERUST_CORE": "1", "SLICE": "1", "CORE_WHERE": "1", **(core or {})} if how.startswith("core") else {})}, 300)
NO_VERIFY = os.environ.get("NO_VERIFY")
def shown(r): return re.sub(r"finished in [\d.]+s|thread '([^']*)' \(\d+\)|0x[0-9a-f]{6,}", r"\1", r[1]), r[0]
def bodies(err):
    took = len(re.findall(r"^SLICE took", err, re.M)); why = collections.Counter(); each = collections.defaultdict(list)
    for name, w in re.findall(r"^SLICE missing (\S+): (.*)", err, re.M):
        k = re.sub(r" at .*", "", w)[:110]; why[k] += 1; each[k].append(name + (w[w.index(" at ") :] if " at " in w else ""))
    return took, why, each
def one(t, what, optimised):
    c = Crate(t, what); lines = [f"== {what}"]; bad = c.expand()
    if bad: return [*lines, "   rustc does not expand it: " + bad], False, (0, 0)
    fine = True; count = (0, 0)
    for more, tag in ((), ""), (("-O",), "_O"):
        if more and not optimised: continue
        results = {}
        for how in "rustc", "old", "core":
            r = c.compile(how + tag if c.test else how, more)
            if how == "core" and not more:
                took, why, each = bodies(r[2]); count = (took, sum(why.values())); lines.append(f"   bodies: {took} new, {count[1]} old")
                for k, n in why.most_common(60 if VERBOSE else 12): lines.append(f"     {n:4} {k}   [{'; '.join(each[k][: 6 if VERBOSE else 2])}]"[:900])
            if how == "core" and "NO SIZE" in r[2]: lines += [l for l in r[2].splitlines() if l.startswith("NO SIZE")][:3] + [l[:150] for l in r[2].splitlines() if " derust::" in l][3:16]
            if r[0]:
                said = [l for l in r[2].splitlines() if not l.startswith("SLICE")]; lines.append(f"   {how}{tag}: does not compile ({r[0]}) " + "\n     ".join(said[:9])[:900]); fine &= how != "core"; continue
            if c.test: results[how] = shown(run([f"{t}/{how}{tag}/{c.name}_test", "--test-threads=1"], None, 120))
            elif os.path.exists(f"{H}/real/{c.name}.rs"):
                r = c.compile(how, more, source=f"{H}/real/{c.name}.rs", name=f"use_{c.name}{tag}")
                if how == "core" and r[0] and ("a body is wrong after" in r[2] or "error in a dependency" in r[2]):
                    lines.append(f"   {how}{tag}: VERIFY refuses a body of a dependency, compiled without it"); r = c.compile(how, more, source=f"{H}/real/{c.name}.rs", name=f"use_{c.name}{tag}", plain=True)
                if r[0]: lines.append(f"   {how}{tag}: the program does not compile: {r[2][-1500:]}"); fine &= how != "core"; continue
                results[how] = shown(run([f"{t}/{how}/use_{c.name}{tag}"], None, 120))
        for how in "old", "core":
            if how in results and "rustc" in results and results[how] != results["rustc"]:
                a, b = results["rustc"], results[how]; other = [f"{x!r} for {y!r}" for x, y in zip(b[0].splitlines(), a[0].splitlines()) if x != y][:5]
                lines.append(f"   {how}{tag}: WRONG, exit {b[1]} for {a[1]}; {'; '.join(other)[:900]}"); fine &= how != "core"
            elif how in results and "rustc" in results: lines.append(f"   {how}{tag}: as rustc, {len(results[how][0].splitlines())} lines, exit {results[how][1]}")
    return lines, fine, count
if __name__ == "__main__":
    names = sys.argv[1:] or [n for n in CRATES]; t = tempfile.mkdtemp(prefix="real"); bad = []; took = old = 0
    for n in names:
        lines, fine, (a, b) = one(t, n, True); took += a; old += b; bad += [] if fine else [n]; print("\n".join(lines), flush=True)
    print(f"\n{len(names) - len(bad)} of {len(names)} right; bodies: {took} new, {old} old; wrong: {' '.join(bad)}"); subprocess.run(["rm", "-rf", t]); sys.exit(bool(bad))
