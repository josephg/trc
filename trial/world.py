"""What rustc's driver (core/body/lab/dump) says of a program, for the compiler to load: `World(folder).of(source)` gives the value
of SLICE. All of std is one file, which exists: loading it takes 0.3 s. Also `run`, with limits for all that is started."""
import os, re, resource, shutil, subprocess, tempfile, time
H = os.path.dirname(os.path.abspath(__file__)); BODY = H + "/../core/body/lab"; V = "1.101.0"; TRIPLE = "x86_64-unknown-linux-gnu"
DEV = f"/scratch/derust/joined/dev-{TRIPLE}/rustc-dev/lib/rustlib/{TRIPLE}/lib"
FEATURES = "prelude_import,fmt_internals,fmt_helpers_for_derive,stmt_expr_attributes,libstd_sys_internals,rt,forced_keywords,panic_internals,derive_eq_internals,structural_match,core_intrinsics,derive_clone_copy_internals,print_internals,hint_must_use,liballoc_internals,rustc_attrs,coverage_attribute,panic_unwind,format_args_nl,super_let,derive_const,const_trait_impl,trivial_clone,thread_local"
MOST = {}
def run(c, e=None, t=60, cwd=None):
    """A program gets 2 GB of memory, a compiler 6 (looked at every few ms); each may write 400 MB. Who used how much is kept."""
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
        self.t = folder; self.features = FEATURES; root = subprocess.run(["rustc", f"+{V}", "--print", "sysroot"], capture_output=True, text=True, check=True).stdout.strip()
        self.rustc = root + "/bin/rustc"; lib = root + "/lib"; self.dump = folder + "/dump"
        r = run([self.rustc, "--edition", "2024", "--cap-lints=allow", "-Copt-level=1", f"{BODY}/dump/main.rs", "-o", self.dump, "-L", DEV, f"-Clink-arg=-L{lib}", f"-Clink-arg=-Wl,-rpath,{lib}"], {"RUSTC_BOOTSTRAP": "1"}, 300)
        if r[0]: raise SystemExit("the driver: " + r[2][-3000:])
        # All of std, as this driver writes it.
        self.ext = []; os.makedirs(f"{folder}/std"); open(f"{folder}/std/all.rs", "w").write("extern crate alloc;"); r = self.told("all", f"{folder}/std/all.rs", f"{folder}/std", "rlib", False)
        if not os.path.exists(f"{folder}/std/std.world"): raise SystemExit("the world of std: " + r[2][-3000:])
        if lab:
            os.makedirs(f"{folder}/lab"); r = self.told("lab", lab, f"{folder}/lab", "rlib", False)
            if r[0]: raise SystemExit("the world of lab.rs: " + r[2][-3000:])
            self.ext = ["--extern", f"lab={folder}/lab/liblab.rmeta"]
    def told(self, name, source, d, kind, bodies):
        e = {"LAB_OUT": d, "LAB_MEND": f"{BODY}/crates_mend.py", "LAB_CRATES": name if bodies else "", "LAB_FEATURES": self.features}
        return run([self.dump, self.rustc, "--crate-name", name, "--edition=2024", f"--crate-type={kind}", "-Awarnings", "--emit=metadata", "--out-dir", d, *self.ext, source], e, 120)
    def of(self, source, name=None):
        """The value of SLICE, or None and what went wrong."""
        name = name or "p_" + os.path.basename(source).split(".")[0]; d = f"{self.t}/w_{name}"; shutil.rmtree(d, True); os.makedirs(d)
        os.symlink(f"{self.t}/std/std.world", d + "/std.world")
        if self.ext: os.symlink(f"{self.t}/lab/lab@.world", d + "/lab@.world")
        err = f"{d}/{name}@.err"; own = f"{d}/{name}@+own.bodies"
        # The expanded text names unstable parts of std; rustc says which.
        for _ in range(5):
            used = self.features
            r = self.told(name, source, d, "bin", True); more = set(re.findall(r"unstable library feature `(\w+)`", open(err).read() if os.path.exists(err) else "")) - set(used.split(","))
            if not more: break
            self.features = ",".join(sorted({*self.features.split(","), *more}))
        if r[0] or not os.path.exists(own): return None, r[2][-1500:] + (open(err).read()[-1500:] if os.path.exists(err) else "")
        return f"{d}/{name}@", ""
    def drop(self, slice_): shutil.rmtree(os.path.dirname(slice_), True)
if __name__ == "__main__":
    import sys
    t = tempfile.mkdtemp(); w = World(t, f"{H}/cases/lab.rs")
    for f in sys.argv[1:]: print(*w.of(os.path.abspath(f)))
