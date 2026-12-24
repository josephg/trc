#!/usr/bin/env python3
"""lockfuzz.py CC [-n N] [-s SEED] [-j JOBS] [-r RUNS] [--tmp DIR] [--cc-args STR]: random programs in which threads meet in what std has for that: Mutex, RwLock, Condvar, Once, OnceLock, LazyLock,
Barrier, mpsc, park, atomics, scoped threads, thread-locals, the panic hook, with and without panics while a lock is held. What they print does not depend on who comes first, and has to be
what rustc's program prints; each runs RUNS times, as a wake-up that is lost or a value that is not looked at again shows only now and then. With odd seeds `-O`. Only with the real std."""
import argparse, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
ap = argparse.ArgumentParser(description=__doc__); ap.add_argument('cc'); ap.add_argument('-n', type=int, default=8); ap.add_argument('-s', type=int, default=1); ap.add_argument('-j', type=int, default=2)
ap.add_argument('-r', type=int, default=12); ap.add_argument('--tmp', default=''); ap.add_argument('--cc-args', default='--std real'); a = ap.parse_args()
if '--std real' in a.cc_args and '--rust-src' not in a.cc_args and os.path.isdir(os.environ.get('RUST_SRC', '') + '/library'):
    a.cc_args += ' --rust-src ' + os.environ['RUST_SRC']
D = a.tmp or tempfile.mkdtemp(); os.makedirs(D, exist_ok=True)
# Each is the body of a fn that gives what is printed; T threads, K rounds, P: every how many rounds one panics (0: never), C a small number.
PARTS = {
'mutex': '''let m = Arc::new(Mutex::new((0usize, 0usize)));
    let h: Vec<_> = (0..T).map(|t| { let m = m.clone(); spawn(move || for i in 0..K {
        let r = catch_unwind(AssertUnwindSafe(|| { let mut g = m.lock().unwrap_or_else(|e| e.into_inner()); g.0 += 1; if P != 0 && (i + t) % P == 0 { g.1 += 1; panic!("held"); } g.1 += 1; }));
        assert!(r.is_err() == (P != 0 && (i + t) % P == 0));
    }) }).collect();
    let bad = h.into_iter().filter_map(|h| h.join().err()).count(); let p = m.is_poisoned(); m.clear_poison(); let g = m.lock().unwrap(); format!("{} {} {bad} {p}", g.0, g.1)''',
'rwlock': '''let l = Arc::new(RwLock::new([0usize; 8]));
    let h: Vec<_> = (0..T).map(|t| { let l = l.clone(); spawn(move || { let mut torn = 0; for i in 0..K {
        if (i + t) % C == 0 { let _ = catch_unwind(AssertUnwindSafe(|| { let mut g = l.write().unwrap_or_else(|e| e.into_inner()); for x in g.iter_mut() { *x += 1; } if P != 0 && i % P == 0 { panic!("write"); } })); }
        else { let _ = catch_unwind(AssertUnwindSafe(|| { let g = l.read().unwrap_or_else(|e| e.into_inner()); if g.iter().any(|x| *x != g[0]) { torn += 1; } if P != 0 && i % P == 1 { panic!("read"); } })); }
    } torn }) }).collect();
    let torn: usize = h.into_iter().map(|h| h.join().unwrap()).sum(); let g = l.read().unwrap_or_else(|e| e.into_inner()); format!("{:?} {torn}", *g)''',
'try_lock': '''let m = Arc::new(Mutex::new(0usize)); let l = Arc::new(RwLock::new(0usize));
    let h: Vec<_> = (0..T).map(|_| { let (m, l) = (m.clone(), l.clone()); spawn(move || for _ in 0..K {
        loop { match m.try_lock() { Ok(mut g) => { *g += 1; break; } Err(TryLockError::WouldBlock) => yield_now(), Err(_) => unreachable!() } }
        loop { if let Ok(mut g) = l.try_write() { *g += 1; break; } if let Ok(g) = l.try_read() { assert!(*g <= T * K); } yield_now(); }
    }) }).collect();
    for h in h { h.join().unwrap(); } format!("{} {}", m.lock().unwrap(), l.read().unwrap())''',
'condvar': '''let q = Arc::new((Mutex::new((VecDeque::new(), 0usize)), Condvar::new(), Condvar::new()));
    let h: Vec<_> = (0..T).map(|t| { let q = q.clone(); spawn(move || {
        for i in 0..K { let mut g = q.0.lock().unwrap(); while g.0.len() >= C { g = q.2.wait(g).unwrap(); } g.0.push_back(t * K + i); drop(g); q.1.notify_one(); }
        q.0.lock().unwrap().1 += 1; q.1.notify_all(); }) }).collect();
    let r: Vec<_> = (0..C).map(|_| { let q = q.clone(); spawn(move || { let (mut n, mut s) = (0usize, 0usize); loop {
        let mut g = q.0.lock().unwrap(); while g.0.is_empty() && g.1 < T { g = q.1.wait(g).unwrap(); }
        let Some(x) = g.0.pop_front() else { return (n, s) }; drop(g); q.2.notify_one(); n += 1; s += x; } }) }).collect();
    for h in h { h.join().unwrap(); } let r = r.into_iter().map(|h| h.join().unwrap()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)); format!("{r:?}")''',
'turns': '''let q = Arc::new((Mutex::new(0usize), Condvar::new()));
    let h: Vec<_> = (0..T).map(|t| { let q = q.clone(); spawn(move || for i in 0..K / 4 {
        let mut g = if i % 2 == 0 { q.1.wait_while(q.0.lock().unwrap(), |x| *x % T != t).unwrap() } else { q.1.wait_timeout_while(q.0.lock().unwrap(), Duration::from_secs(60), |x| *x % T != t).unwrap().0 }; *g += 1; drop(g); q.1.notify_all(); }) }).collect();
    for h in h { h.join().unwrap(); } format!("{}", q.0.lock().unwrap())''',
'once': '''let mut out = String::new(); for i in 0..K / 8 + 1 {
        let o = Arc::new((Once::new(), AtomicUsize::new(0), OnceLock::new(), AtomicUsize::new(0)));
        let h: Vec<_> = (0..T).map(|t| { let o = o.clone(); spawn(move || {
            let r = catch_unwind(AssertUnwindSafe(|| o.0.call_once(|| { o.1.fetch_add(1, Relaxed); if P != 0 && i % P == 0 { panic!("once"); } })));
            if P != 0 && i % P == 0 { assert!(r.is_err()); } else { r.unwrap(); assert!(o.0.is_completed()); }
            *o.2.get_or_init(|| { o.3.fetch_add(1, Relaxed); if t > T { 1 } else { 7usize } }) }) }).collect();
        let s: usize = h.into_iter().map(|h| h.join().unwrap()).sum();
        if P != 0 && i % P == 0 { o.0.call_once_force(|s| assert!(s.is_poisoned())); } assert!(o.0.is_completed());
        out = format!("{} {} {s}", o.1.load(Relaxed), o.3.load(Relaxed));
    } out''',
'lazy': '''static N: AtomicUsize = AtomicUsize::new(0); static L: LazyLock<Vec<usize>> = LazyLock::new(|| { N.fetch_add(1, SeqCst); sleep(Duration::from_millis(1)); (0..C).collect() });
    let h: Vec<_> = (0..T).map(|t| spawn(move || L[t % C] + L.len())).collect(); let s: usize = h.into_iter().map(|h| h.join().unwrap()).sum(); format!("{} {s}", N.load(SeqCst))''',
'barrier': '''let b = Arc::new((Barrier::new(T), AtomicUsize::new(0), AtomicUsize::new(0)));
    let h: Vec<_> = (0..T).map(|_| { let b = b.clone(); spawn(move || for i in 0..K / 4 { b.1.fetch_add(1, Relaxed); if b.0.wait().is_leader() { b.2.fetch_add(1, Relaxed); } assert!(b.1.load(Relaxed) >= (i + 1) * T); b.0.wait(); }) }).collect();
    let bad = h.into_iter().filter_map(|h| h.join().err()).count(); format!("{} {} {bad}", b.1.load(Relaxed), b.2.load(Relaxed))''',
'mpsc': '''let (s, r) = mpsc::channel(); let (s2, r2) = mpsc::sync_channel::<usize>(C - 1);
    let h: Vec<_> = (0..T).map(|t| { let (s, s2) = (s.clone(), s2.clone()); spawn(move || for i in 0..K { if P != 0 && t % 2 == 1 && i == P { panic!("sender"); } s.send(Box::new(i)).unwrap(); s2.send(i + 1).unwrap(); }) }).collect();
    drop((s, s2)); let e = spawn(move || r2.iter().fold((0usize, 0usize), |a, x| (a.0 + 1, a.1 + x)));
    let mut a = (0usize, 0usize); loop { match r.recv_timeout(Duration::from_secs(60)) { Ok(x) => { a.0 += 1; a.1 += *x; } Err(x) => { assert!(x == mpsc::RecvTimeoutError::Disconnected); break; } } }
    let bad = h.into_iter().filter_map(|h| h.join().err()).count(); format!("{a:?} {:?} {bad}", e.join().unwrap())''',
'closed': '''let mut n = 0; for i in 0..K / 8 + 1 { let (s, r) = mpsc::sync_channel::<String>(i % C); let h = spawn(move || { let mut k = 0; while s.send(k.to_string()).is_ok() { k += 1; } k });
        for j in 0..i % 5 { assert!(r.recv().unwrap() == j.to_string()); } drop(r); assert!(h.join().unwrap() >= i % 5); n += 1; } format!("{n}")''',
'park': '''let f = Arc::new(AtomicUsize::new(0)); let me = current();
    let h = { let f = f.clone(); spawn(move || for i in 0..K { while f.load(Acquire) != 2 * i + 1 { if i % 3 == 0 { park_timeout(Duration::from_secs(60)); } else { park(); } } f.store(2 * i + 2, Release); me.unpark(); }) };
    for i in 0..K { f.store(2 * i + 1, Release); h.thread().unpark(); while f.load(Acquire) != 2 * i + 2 { park(); } } h.join().unwrap(); format!("{}", f.load(Relaxed))''',
'spin': '''static A: AtomicU32 = AtomicU32::new(0); static B: AtomicBool = AtomicBool::new(false); static mut X: [usize; 3] = [0; 3];
    let h: Vec<_> = (0..T.min(4)).map(|t| spawn(move || { for _ in 0..K { while B.swap(true, Acquire) { while B.load(Relaxed) { yield_now(); } } unsafe { let x = &mut *(&raw mut X); x[t % 3] += 1; x[2] ^= x[0] ^ x[0]; } B.store(false, Release); }
        A.fetch_add(1, AcqRel); while A.load(Acquire) != T.min(4) as u32 { yield_now(); } })).collect();
    for h in h { h.join().unwrap(); } unsafe { format!("{:?}", *(&raw const X)) }''',
'atomics': '''let a = Arc::new((AtomicU8::new(0), AtomicI16::new(0), AtomicU64::new(0), AtomicUsize::new(0), AtomicI32::new(i32::MIN), AtomicU16::new(u16::MAX), AtomicPtr::new(null_mut::<u8>())));
    let h: Vec<_> = (0..T).map(|t| { let a = a.clone(); spawn(move || for i in 0..K { a.0.fetch_add(3, Relaxed); a.1.fetch_sub(5, AcqRel); a.2.fetch_xor(1 << ((i * T + t) % 64), SeqCst);
        let mut x = a.3.load(Relaxed); while let Err(y) = a.3.compare_exchange_weak(x, x + C, SeqCst, Relaxed) { x = y; } a.4.fetch_max((i * t) as i32 - 9, Relaxed); a.5.fetch_min((40000 - i * t) as u16, Relaxed);
        let _ = a.6.fetch_update(AcqRel, Acquire, |p| Some(p.wrapping_add(1))); }) }).collect();
    for h in h { h.join().unwrap(); } format!("{:?} {:?} {:?} {:?} {:?} {:?} {}", a.0, a.1, a.2, a.3, a.4, a.5, a.6.load(Relaxed) as usize)''',
'arc': '''struct D(Arc<AtomicUsize>); impl Drop for D { fn drop(&mut self) { self.0.fetch_add(1, SeqCst); } }
    let n = Arc::new(AtomicUsize::new(0)); for i in 0..K / 4 + 1 { let d = Arc::new(D(n.clone())); let w = Arc::downgrade(&d);
        let h: Vec<_> = (0..T).map(|t| { let (d, w) = (d.clone(), w.clone()); spawn(move || { let e = w.upgrade(); if P != 0 && (t + i) % P == 0 { panic!("arc"); } drop(d); drop(e); w.strong_count() <= T * 2 + 1 }) }).collect();
        drop(d); for h in h { let _ = h.join(); } assert!(w.upgrade().is_none()); } format!("{} {}", n.load(SeqCst), Arc::strong_count(&n))''',
'hook': '''let h: Vec<_> = (0..T).map(|t| spawn(move || for i in 0..C { if (t + i) % 3 != 0 { set_hook(Box::new(move |_| { black_box(t); })); } else { drop(take_hook()); set_hook(Box::new(|_| {})); } if (t + i) % 2 == 0 { let _ = catch_unwind(|| panic!("x")); } else if i + 1 == C { panic!("y {t}"); } })).collect();
    let mut l: Vec<String> = h.into_iter().filter_map(|h| h.join().err()).map(|e| *e.downcast::<String>().unwrap()).collect(); l.sort(); set_hook(Box::new(|_| {})); format!("{l:?} {}", panicking())''',
'scope': '''let m = Mutex::new(vec![]); let mut v = vec![1usize; T * 3]; let r = catch_unwind(AssertUnwindSafe(|| scope(|s| { for (t, c) in v.chunks_mut(3).enumerate() { let m = &m; s.spawn(move || { for x in c.iter_mut() { *x += t; } m.lock().unwrap().push(t); if P != 0 && t == P { panic!("scoped"); } }); } })));
    let mut l = m.into_inner().unwrap(); l.sort(); format!("{v:?} {l:?} {}", r.is_err())''',
'local': '''static N: AtomicUsize = AtomicUsize::new(0); struct D(Cell<usize>); impl Drop for D { fn drop(&mut self) { N.fetch_add(self.0.get(), SeqCst); } } thread_local! { static L: D = D(Cell::new(1)); static M: RefCell<Vec<usize>> = const { RefCell::new(vec![]) }; }
    let h: Vec<_> = (0..T).map(|t| spawn(move || { for i in 0..K { L.with(|d| d.0.set(d.0.get() + 1)); M.with_borrow_mut(|m| m.push(i)); } if P != 0 && t % P == 0 { panic!("local"); } M.with_borrow(|m| m.len()) })).collect();
    let s: usize = h.into_iter().map(|h| h.join().unwrap_or(1)).sum(); format!("{s} {}", N.load(SeqCst))''',
}
def prog(seed):
    r = random.Random(seed); fns, calls = [], []
    for i in range(r.randint(4, 8)):
        n = r.choice(list(PARTS)); t, k, p, c = r.choice([2, 3, 4, 8, 13]), r.choice([1, 8, 40, 200]), r.choice([0, 0, 2, 3, 7]), r.choice([1, 2, 3, 5])
        fns.append(f'fn f{i}() -> String {{\n    const T: usize = {t}; const K: usize = {k}; const P: usize = {p}; const C: usize = {c};\n    {PARTS[n]}\n}}'); calls.append((i, n))
    # Some at the same time as others; not two with the hook, which there is once.
    hook = [x for x in calls if x[1] == 'hook']; rest = [x for x in calls if x[1] != 'hook']; r.shuffle(rest); cut = r.randint(0, len(rest))
    main = ''.join(f'    println!("{n} {{}}", f{i}());\n' for i, n in hook + rest[:cut])
    main += '    let h = [' + ', '.join(f'("{n}", spawn(f{i}))' for i, n in rest[cut:]) + '];\n    for (n, h) in h { println!("{n} {}", h.join().unwrap()); }\n' if cut < len(rest) else ''
    return '''#![allow(warnings)]
use std::{cell::*, collections::VecDeque, hint::black_box, panic::*, ptr::null_mut, sync::{*, atomic::{*, Ordering::*}}, thread::*, time::Duration};
''' + '\n'.join(fns) + '\nfn main() {\n    set_hook(Box::new(|_| {}));\n' + main + '}\n'
def go(c, t):
    try: return subprocess.run(c, capture_output=True, text=True, timeout=t)
    except subprocess.TimeoutExpired: return subprocess.CompletedProcess(c, 124, '', 'timeout')
def one(s):
    b = f'{D}/l{s}'; open(b + '.rs', 'w').write(prog(s)); how = ['--edition', '2021', '-C', 'panic=unwind', *(['-O'] if s & 1 else []), b + '.rs', '-o']
    r = go(['rustc', '-Awarnings', *how, b + '.r'], 120)
    if r.returncode: return f'seed {s}: rustc: {r.stderr[:400]}'
    m = go([a.cc, *a.cc_args.split(), *how, b + '.d'], 120)
    if m.returncode: return f'seed {s}: {m.stderr[:400]}'
    x = go([b + '.r'], 40)
    if x.returncode: return f'seed {s}: the program of rustc: exit {x.returncode} {x.stderr[-300:]}'
    for i in range(a.r):
        y = go([b + '.d'], 40)
        if y.returncode == 124: return f'seed {s}: hangs, run {i}'
        if (x.returncode, x.stdout) != (y.returncode, y.stdout):
            return f'seed {s}, run {i}: exit {y.returncode}' + ''.join(f'\n  rustc `{p[:100]}`, derust `{q[:100]}`' for p, q in zip(x.stdout.split('\n'), y.stdout.split('\n') + [''] * 9) if p != q)[:600] + y.stderr[-200:]
    for e in ('.rs', '.r', '.d'): os.unlink(b + e)
with ThreadPoolExecutor(a.j) as ex: bad = [x for x in ex.map(one, range(a.s, a.s + a.n)) if x]
for x in bad[:10]: print(x)
print(f'{a.n - len(bad)} programs ok, {len(bad)} bad' + (f' (in {D})' if bad else '')); sys.exit(bool(bad))
