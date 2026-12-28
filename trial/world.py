"""Programs for the new core, which has no macros yet: `World(folder).of(source)` lets rustc expand them and gives the file with that text as
the value of SLICE; `run` then compiles it in the place of the program, with DERUST_CORE=1. Also `run`, with limits for all that is started."""
import os, re, resource, shutil, subprocess, tempfile, time
H = os.path.dirname(os.path.abspath(__file__)); BODY = H + "/../core/body/lab"; V = "1.101.0"; TRIPLE = "x86_64-unknown-linux-gnu"
FEATURES = "prelude_import,fmt_internals,fmt_helpers_for_derive,stmt_expr_attributes,libstd_sys_internals,rt,forced_keywords,panic_internals,derive_eq_internals,structural_match,core_intrinsics,derive_clone_copy_internals,print_internals,hint_must_use,liballoc_internals,rustc_attrs,coverage_attribute,panic_unwind,format_args_nl,super_let,derive_const,const_trait_impl,trivial_clone,thread_local"
MOST = {}
def run(c, e=None, t=60, cwd=None):
    """A program gets 2 GB of memory, a compiler 6 (looked at every few ms); each may write 400 MB. Who used how much is kept."""
    text = (e or {}).get("SLICE", "")
    if text.endswith(".rs"): c = [text if x.endswith(".rs") and "/" in x else x for x in c]; e = {**e, "SLICE": "1", "DERUST_CORE": "1", "RUSTC_BOOTSTRAP": "1"}
    kind = os.path.basename(c[0]); ours = kind in ("rustc", "derust", "dump") or c[0] == os.environ.get("DERUST")
    if not ours: kind = "programs"
    def limits():
        if not ours: resource.setrlimit(resource.RLIMIT_AS, (2 << 30, 2 << 30))
        resource.setrlimit(resource.RLIMIT_FSIZE, (400 << 20, 400 << 20)); os.setsid()
    out, err = tempfile.TemporaryFile(), tempfile.TemporaryFile()
    p = subprocess.Popen(c, stdout=out, stderr=err, env={**os.environ, **(e or {})}, preexec_fn=limits, cwd=cwd); end = time.time() + t; code = None
    while True:
        pid, status, use = os.wait4(p.pid, os.WNOHANG)
        if pid: break
        if time.time() > end: code = "timeout"
        try:
            if int(open(f"/proc/{p.pid}/statm").read().split()[1]) * 4096 > 6 << 30: code = "too much memory"
        except (OSError, IndexError, ValueError): pass
        if code: p.kill(); _, status, use = os.wait4(p.pid, 0); break
        time.sleep(0.004)
    p.returncode = os.waitstatus_to_exitcode(status); code = p.returncode if code is None else code
    m = (use.ru_maxrss >> 10, os.fstat(out.fileno()).st_size >> 20, " ".join(c[-3:]))
    if m[0] > MOST.get(kind, (0,))[0]: MOST[kind] = m
    out.seek(0); err.seek(0); o, r = out.read(30 << 20), err.read(20 << 20); out.close(); err.close()
    return code, o.decode(errors="replace"), r.decode(errors="replace")
class World:
    def __init__(self, folder, lab=None):
        self.t = folder; self.ext = []; self.rustc = ["rustc", f"+{V}", "--edition=2024", "-Awarnings"]
        if lab:
            os.makedirs(f"{folder}/lab"); r = run([*self.rustc, "--crate-type=rlib", "--crate-name=lab", "-o", f"{folder}/lab/liblab.rlib", lab])
            if r[0]: raise SystemExit("lab.rs: " + r[2][-3000:])
            self.ext = ["--extern", f"lab={folder}/lab/liblab.rlib"]
    def of(self, source, name=None):
        """The value of SLICE, or None and what went wrong."""
        from real import gates
        name = name or "p_" + os.path.basename(source).split(".")[0]; d = f"{self.t}/w_{name}"; shutil.rmtree(d, True); os.makedirs(d); out = f"{d}/{name}.rs"; e = {"RUSTC_BOOTSTRAP": "1"}
        r = run([*self.rustc, "-Zunpretty=expanded", *self.ext, source], e)
        if r[0]: return None, r[2][-1500:]
        text = gates(r[1], every=FEATURES.split(","))
        # What `#[global_allocator]` became is known to rustc alone.
        text = re.sub(r"(static \w+: [^;]*;\n)const _: \(\) =\n    \{\n        #\[rustc_std_internal_symbol\].*?\n    \};\n", r"#[global_allocator]\n\1", text, flags=re.S)
        # The expanded text names unstable parts of std; rustc says which.
        for _ in range(5):
            open(out, "w").write(text); r = run([*self.rustc, "--emit=metadata", "-o", f"{d}/meta", *self.ext, out], e); more = set(re.findall(r"unstable library feature `(\w+)`", r[2])); less = set(re.findall(r"unknown feature `(\w+)`", r[2]))
            if not more | less: break
            first, rest = text.split("\n", 1); have = set(first[len("#![feature(") : -2].split(",")); text = f"#![feature({','.join(sorted((have | more) - less))})]\n{rest}"
        if r[0]: return None, r[2][-1500:]
        return out, ""
    def drop(self, slice_): shutil.rmtree(os.path.dirname(slice_), True)
if __name__ == "__main__":
    import sys
    t = tempfile.mkdtemp(); w = World(t, f"{H}/cases/lab.rs")
    for f in sys.argv[1:]: print(*w.of(os.path.abspath(f)))
