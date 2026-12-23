//! Differential tester for Mini compilers: compares `<cc> in.rs -o out` against rustc (SPEC §9).

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::Hasher;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const RUSTC_FLAGS: &[&str] = &[
    "--edition", "2021", "-A", "warnings", "-C", "opt-level=0", "-C", "debug-assertions=on", "-C",
    "overflow-checks=on", "-C", "panic=abort", "-C", "debuginfo=0", "--crate-name", "t", "--crate-type", "bin",
];
const USAGE: &str = "\
usage: difftest --cc COMPILER [options] FILES...
       difftest --cc COMPILER --fuzz N [--seed S] [--lines L] [--panics | --numbers] [--batch K] [options]
  COMPILER is run as `COMPILER input.rs -o output`; `--cc rustc` tests the harness against itself
  --jobs J        parallel jobs (default 6)
  --cache DIR     oracle result cache (default <repo>/target/oracle-cache)
  --timeout SECS  per process (default 10)
  --cc-arg ARG    extra argument for COMPILER (repeatable)
  --numbers       fuzz: floats, 128-bit integers, methods of numbers, atomics (minigen's profile `numbers`)
  --batch K       fuzz: put K programs in one executable; failing batches are split (default 8; 1 with --panics)
  --tmp DIR       work directory (default <repo>/target/difftest-tmp)
  -v              also list passing tests";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Ok,
    Panic,
}

struct Oracle {
    status: Result<Status, String>, // Err: the test is not valid
    stdout: Vec<u8>,
}

struct RunResult {
    code: Option<i32>,
    signal: Option<i32>,
    timed_out: bool,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    time: Duration,
}

struct Cfg {
    cc: String,
    cc_args: Vec<String>,
    cache: PathBuf,
    tmp: PathBuf,
    timeout: Duration,
    verbose: bool,
}

enum Verdict {
    Pass,
    Fail(String),
    Invalid(String),
}

fn repo_root() -> PathBuf {
    let baked = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    fs::canonicalize(&baked).unwrap_or_else(|_| std::env::current_dir().unwrap())
}

/// Runs `cmd` with output captured in files (so that a full pipe cannot block it) and a timeout.
fn run(cmd: &mut Command, base: &Path, timeout: Duration) -> Result<RunResult, String> {
    let (op, ep) = (base.with_extension("stdout"), base.with_extension("stderr"));
    let of = fs::File::create(&op).map_err(|e| format!("{}: {e}", op.display()))?;
    let ef = fs::File::create(&ep).map_err(|e| format!("{}: {e}", ep.display()))?;
    let t0 = Instant::now();
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(of)
        .stderr(ef)
        .spawn()
        .map_err(|e| format!("cannot run {:?}: {e}", cmd.get_program()))?;
    let mut nap = 1;
    let (status, timed_out) = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break (Some(s), false);
        }
        if t0.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            break (None, true);
        }
        std::thread::sleep(Duration::from_millis(nap));
        nap = (nap + 1).min(10);
    };
    use std::os::unix::process::ExitStatusExt;
    let read = |p: &Path| {
        let mut v = Vec::new();
        // A runaway test may have written gigabytes.
        if let Ok(f) = fs::File::open(p) {
            let _ = f.take(64 << 20).read_to_end(&mut v);
        }
        let _ = fs::remove_file(p);
        v
    };
    Ok(RunResult {
        code: status.and_then(|s| s.code()),
        signal: status.and_then(|s| s.signal()),
        timed_out,
        time: t0.elapsed(),
        stdout: read(&op),
        stderr: read(&ep),
    })
}

fn describe(r: &RunResult) -> String {
    if r.timed_out {
        format!("timeout after {:.0?}", r.time)
    } else if let Some(c) = r.code {
        format!("exit {c}")
    } else {
        format!("signal {}", r.signal.unwrap_or(-1))
    }
}

fn first_line(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    let l = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("(no stderr)");
    l.chars().take(200).collect()
}

fn hash_hex(parts: &[&[u8]]) -> String {
    let one = |salt: u8| {
        let mut h = DefaultHasher::new();
        h.write_u8(salt);
        for p in parts {
            h.write_usize(p.len());
            h.write(p);
        }
        h.finish()
    };
    format!("{:016x}{:016x}", one(1), one(2))
}

fn rustc_version() -> &'static str {
    static V: OnceLock<String> = OnceLock::new();
    V.get_or_init(|| {
        let o = Command::new("rustc").arg("-vV").output().expect("cannot run rustc");
        String::from_utf8_lossy(&o.stdout).into_owned()
    })
}

fn oracle(cfg: &Cfg, src_path: &Path, src: &[u8], work: &Path) -> Result<Oracle, String> {
    let key = hash_hex(&[src, rustc_version().as_bytes(), RUSTC_FLAGS.join(" ").as_bytes()]);
    let file = cfg.cache.join(&key);
    if let Ok(data) = fs::read(&file) {
        if let Some(nl) = data.iter().position(|&b| b == b'\n') {
            let head = String::from_utf8_lossy(&data[..nl]).into_owned();
            let status = match head.as_str() {
                "ok" => Ok(Status::Ok),
                "panic" => Ok(Status::Panic),
                other => Err(other.trim_start_matches("invalid ").to_string()),
            };
            return Ok(Oracle { status, stdout: data[nl + 1..].to_vec() });
        }
    }
    let exe = work.with_extension("oracle");
    let mut c = Command::new("rustc");
    c.args(RUSTC_FLAGS).arg(src_path).arg("-o").arg(&exe);
    let r = run(&mut c, work, Duration::from_secs(600))?;
    let mut cacheable = true;
    let o = if r.code != Some(0) {
        let err = String::from_utf8_lossy(&r.stderr);
        let mut msg = err.lines().filter(|l| l.starts_with("error"));
        Oracle { status: Err(format!("rustc: {}", msg.next().unwrap_or("failed"))), stdout: vec![] }
    } else {
        // What rustc's `println!` still has in glibc's buffer is lost when the program aborts.
        let mut c = if cfg!(target_os = "linux") { let mut c = Command::new("stdbuf"); c.arg("-o0").arg(&exe); c } else { Command::new(&exe) };
        let r = run(&mut c, work, cfg.timeout)?;
        let _ = fs::remove_file(&exe);
        let panicked = String::from_utf8_lossy(&r.stderr).contains("panicked at");
        // Timeouts depend on the machine's load, so they are not remembered.
        cacheable = !r.timed_out;
        let status = match (r.code, r.signal) {
            (Some(0), _) => Ok(Status::Ok),
            (_, Some(6)) if panicked => Ok(Status::Panic),
            _ => Err(format!("oracle run: {}", describe(&r))),
        };
        Oracle { status, stdout: r.stdout }
    };
    if cacheable {
        let head = match &o.status {
            Ok(Status::Ok) => "ok".to_string(),
            Ok(Status::Panic) => "panic".to_string(),
            Err(e) => format!("invalid {}", e.replace('\n', " ")),
        };
        let mut data = head.into_bytes();
        data.push(b'\n');
        data.extend_from_slice(&o.stdout);
        let tmp = work.with_extension("cache");
        if fs::write(&tmp, data).is_ok() {
            let _ = fs::rename(&tmp, &file);
        }
    }
    Ok(o)
}

fn diff(want: &[u8], got: &[u8]) -> String {
    let (w, g): (Vec<&[u8]>, Vec<&[u8]>) = (want.split(|&b| b == b'\n').collect(), got.split(|&b| b == b'\n').collect());
    let show = |l: Option<&&[u8]>, col: usize| match l {
        None => "<end of output>".to_string(),
        Some(l) => {
            let from = col.saturating_sub(40).min(l.len());
            let to = (from + 100).min(l.len());
            format!("{}{:?}", if from > 0 { "…" } else { "" }, String::from_utf8_lossy(&l[from..to]))
        }
    };
    for i in 0..w.len().max(g.len()) {
        if w.get(i) != g.get(i) {
            let col = match (w.get(i), g.get(i)) {
                (Some(a), Some(b)) => a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count(),
                _ => 0,
            };
            return format!("line {}:\n    want {}\n    got  {}", i + 1, show(w.get(i), col), show(g.get(i), col));
        }
    }
    "outputs equal".into()
}

fn test(cfg: &Cfg, src_path: &Path, id: usize) -> Result<Verdict, String> {
    let src = fs::read(src_path).map_err(|e| format!("{}: {e}", src_path.display()))?;
    let work = cfg.tmp.join(format!("{}-{id}", std::process::id()));
    let exe = work.with_extension("exe");
    // Compile first: a compiler that cannot handle the file makes the oracle run unnecessary.
    let mut c = Command::new(&cfg.cc);
    if Path::new(&cfg.cc).file_name().is_some_and(|n| n == "rustc") {
        c.args(RUSTC_FLAGS);
    }
    c.args(&cfg.cc_args).arg(src_path).arg("-o").arg(&exe);
    let r = run(&mut c, &work, cfg.timeout)?;
    let compiled = r.code == Some(0) && exe.exists();
    let compile_error = format!("compiler: {}: {}", describe(&r), first_line(&r.stderr));
    // Run it while the oracle is being produced: both executables wait for the system's first-launch check.
    let (o, r) = std::thread::scope(|s| {
        let h = s.spawn(|| oracle(cfg, src_path, &src, &work.with_file_name(format!("{}-{id}-o", std::process::id()))));
        let r = if compiled { Some(run(&mut Command::new(&exe), &work, cfg.timeout)) } else { None };
        (h.join().unwrap(), r)
    });
    let _ = fs::remove_file(&exe);
    let o = o?;
    let status = match o.status {
        Ok(s) => s,
        Err(e) => return Ok(Verdict::Invalid(e)),
    };
    let r = match r {
        None => return Ok(Verdict::Fail(compile_error)),
        Some(r) => r?,
    };
    let rustc_like = r.signal == Some(6) && String::from_utf8_lossy(&r.stderr).contains("panicked at");
    let status_ok = match status {
        Status::Ok => r.code == Some(0),
        Status::Panic => r.code == Some(101) || rustc_like,
    };
    let want = if status == Status::Ok { "exit 0" } else { "exit 101 (panic)" };
    Ok(match (status_ok, r.stdout == o.stdout) {
        (true, true) => Verdict::Pass,
        (true, false) => Verdict::Fail(format!("stdout differs at {}", diff(&o.stdout, &r.stdout))),
        (false, same) => {
            let mut m = format!("{}, want {want}", describe(&r));
            if !r.stderr.is_empty() {
                m += &format!("; stderr: {}", first_line(&r.stderr));
            }
            if !same {
                m += &format!("; stdout differs at {}", diff(&o.stdout, &r.stdout));
            }
            Verdict::Fail(m)
        }
    })
}

#[derive(Default)]
struct Totals {
    pass: AtomicUsize,
    fail: AtomicUsize,
    invalid: AtomicUsize,
}

/// Runs `f(0..n)` on `jobs` threads.
fn parallel(n: usize, jobs: usize, f: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..jobs.min(n) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Relaxed);
                if i >= n {
                    break;
                }
                f(i);
            });
        }
    });
}

fn main() {
    let mut cfg = Cfg {
        cc: String::new(),
        cc_args: vec![],
        cache: repo_root().join("target/oracle-cache"),
        tmp: repo_root().join("target/difftest-tmp"),
        timeout: Duration::from_secs(10),
        verbose: false,
    };
    let (mut jobs, mut fuzz, mut seed, mut lines, mut panics, mut numbers, mut batch) = (6usize, 0usize, 1u64, 300usize, false, false, None);
    let mut files: Vec<PathBuf> = vec![];
    let mut args = std::env::args().skip(1);
    let die = |m: &str| -> ! {
        eprintln!("difftest: {m}\n{USAGE}");
        std::process::exit(2)
    };
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| die(&format!("{a} needs a value")));
        macro_rules! num {
            () => {{
                let v = val();
                v.parse().unwrap_or_else(|_| die(&format!("bad number {v}")))
            }};
        }
        match a.as_str() {
            "--cc" => cfg.cc = val(),
            "--cc-arg" => cfg.cc_args.push(val()),
            "--jobs" | "-j" => jobs = num!(),
            "--cache" => cfg.cache = val().into(),
            "--tmp" => cfg.tmp = val().into(),
            "--timeout" => cfg.timeout = Duration::from_secs(num!()),
            "--fuzz" => fuzz = num!(),
            "--numbers" => numbers = true,
            "--seed" => seed = num!(),
            "--lines" => lines = num!(),
            "--batch" => batch = Some(num!()),
            "--panics" => panics = true,
            "-v" => cfg.verbose = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return;
            }
            _ if a.starts_with('-') => die(&format!("unknown option {a}")),
            _ => files.push(a.into()),
        }
    }
    if cfg.cc.is_empty() {
        die("--cc is required");
    }
    if files.is_empty() && fuzz == 0 {
        die("nothing to test");
    }
    // `target/x` must not be looked up in PATH.
    if cfg.cc.contains('/') {
        cfg.cc = fs::canonicalize(&cfg.cc).unwrap_or_else(|e| die(&format!("{}: {e}", cfg.cc))).to_string_lossy().into_owned();
    }
    for d in [&cfg.cache, &cfg.tmp] {
        fs::create_dir_all(d).unwrap_or_else(|e| die(&format!("{}: {e}", d.display())));
    }
    rustc_version();
    let t0 = Instant::now();
    let tot = Totals::default();
    let out = Mutex::new(());
    let jobs = jobs.max(1);
    let report = |name: &str, v: &Verdict| {
        let _g = out.lock().unwrap();
        match v {
            Verdict::Pass => {
                tot.pass.fetch_add(1, Relaxed);
                if cfg.verbose || fuzz == 0 {
                    println!("ok      {name}");
                }
            }
            Verdict::Fail(m) => {
                tot.fail.fetch_add(1, Relaxed);
                println!("FAIL    {name}: {m}");
            }
            Verdict::Invalid(m) => {
                tot.invalid.fetch_add(1, Relaxed);
                println!("INVALID {name}: {m}");
            }
        }
    };

    if !files.is_empty() {
        parallel(files.len(), jobs, |i| {
            let v = test(&cfg, &files[i], i).unwrap_or_else(|e| Verdict::Fail(format!("harness: {e}")));
            report(&files[i].display().to_string(), &v);
        });
    }
    if fuzz > 0 {
        let one = |s| if numbers { minigen::numbers::program(s, lines) } else { minigen::fuzz(s, lines, panics) };
        let keep = repo_root().join("target/fuzz-failures");
        let k = batch.unwrap_or(if panics { 1 } else { 8 }).max(1);
        let id = AtomicUsize::new(1_000_000);
        let one = |seeds: &[u64]| -> (Verdict, String) {
            let n = id.fetch_add(1, Relaxed);
            let text = if seeds.len() == 1 {
                one(seeds[0])
            } else {
                minigen::fuzz_batch(seeds, one)
            };
            let p = cfg.tmp.join(format!("fuzz-{}-{n}.rs", std::process::id()));
            fs::write(&p, &text).unwrap();
            let v = test(&cfg, &p, n).unwrap_or_else(|e| Verdict::Fail(format!("harness: {e}")));
            let _ = fs::remove_file(&p);
            (v, text)
        };
        let save = |name: &str, text: &str| -> String {
            let _ = fs::create_dir_all(&keep);
            let p = keep.join(name);
            let _ = fs::write(&p, text);
            p.display().to_string()
        };
        let tag = if panics { "p" } else { "" };
        parallel(fuzz.div_ceil(k), jobs, |b| {
            let seeds: Vec<u64> = (b * k..((b + 1) * k).min(fuzz)).map(|i| seed + i as u64).collect();
            let (v, text) = one(&seeds);
            if let (Verdict::Pass, _) = (&v, 0) {
                for s in &seeds {
                    report(&format!("fuzz seed {s}"), &Verdict::Pass);
                }
                return;
            }
            let mut failed = 0;
            for &s in &seeds {
                // Alone, a batch of one is the program that was just tested.
                let (v, text) = if seeds.len() == 1 { (one(&seeds).0, text.clone()) } else { one(&[s]) };
                let mut name = format!("fuzz seed {s}");
                if !matches!(v, Verdict::Pass) {
                    failed += 1;
                    let kind = if matches!(v, Verdict::Invalid(_)) { "invalid" } else { "fail" };
                    name += &format!(" [{}]", save(&format!("{kind}-{tag}{s}-{lines}.rs"), &text));
                }
                report(&name, &v);
            }
            if failed == 0 && seeds.len() > 1 {
                let p = save(&format!("batch-{tag}{}x{}-{lines}.rs", seeds[0], seeds.len()), &text);
                report(&format!("fuzz batch, though each program passes alone [{p}]"), &v);
            }
        });
    }
    let (p, f, i) = (tot.pass.load(Relaxed), tot.fail.load(Relaxed), tot.invalid.load(Relaxed));
    println!("{p} passed, {f} failed, {i} invalid in {:.1?}", t0.elapsed());
    std::process::exit(if f + i > 0 { 1 } else { 0 });
}
