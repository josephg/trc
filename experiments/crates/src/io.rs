//! Ways to get many small files into memory. All take the same list and touch every byte's cache line once.
use crate::{opt, par::par, util::*};
use std::{ffi::{c_char, c_int, c_void, CString}, sync::atomic::{AtomicUsize, Ordering::*}, time::Instant};
extern "C" {
    fn open(p: *const c_char, f: c_int, ...) -> c_int;
    fn openat(d: c_int, p: *const c_char, f: c_int, ...) -> c_int;
    fn close(d: c_int) -> c_int;
    fn read(d: c_int, b: *mut c_void, n: usize) -> isize;
    fn mmap(a: *mut c_void, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut c_void;
    fn access(p: *const c_char, m: c_int) -> c_int;
}
const DIR: c_int = if cfg!(target_os = "macos") { 0x100000 } else { 0o200000 };
fn touch(p: *const u8, n: usize) -> u64 { let mut s = 0; let mut i = 0; while i < n { s += unsafe { *p.add(i) } as u64; i += 64; } s }
pub fn main(a: &[String]) {
    let list = std::fs::read_to_string(&a[0]).unwrap();
    let paths: Vec<CString> = list.lines().map(|l| CString::new(l).unwrap()).collect();
    let sizes: Vec<usize> = list.lines().map(|l| std::fs::metadata(l).unwrap().len() as usize).collect();
    let total: usize = sizes.iter().sum();
    let mut sorted = sizes.clone(); sorted.sort();
    println!("{} files, {:.2} MB, median {} B, mean {} B", paths.len(), total as f64 / 1e6, sorted[sorted.len() / 2], total / paths.len());
    // Relative names: (dir index, name)
    let mut dirs: Vec<CString> = vec![];
    let rel: Vec<(usize, CString)> = list.lines().map(|l| { let (d, n) = l.rsplit_once('/').unwrap(); let d = CString::new(d).unwrap(); let i = dirs.iter().position(|x| *x == d).unwrap_or_else(|| { dirs.push(d); dirs.len() - 1 }); (i, CString::new(n).unwrap()) }).collect();
    let missing: Vec<CString> = list.lines().map(|l| CString::new(format!("{}/mod.rs", l.trim_end_matches(".rs"))).unwrap()).collect();
    let (j, reps) = (opt(a, "-j", 1), opt(a, "-n", 10));
    if a.iter().any(|x| x == "--split") { return split(&paths, &sizes, reps); }
    let big = reserve(total * 2 + (64 << 20)) as usize;
    let one = std::env::temp_dir().join(format!("cratelab-one-{}", std::process::id()));
    { let mut v = vec![]; for l in list.lines() { v.extend(std::fs::read(l).unwrap()); } std::fs::write(&one, v).unwrap(); }
    let onec = CString::new(one.to_str().unwrap()).unwrap();
    let sum = AtomicUsize::new(0);
    let modes: [(&str, u32); 8] = [("map each: open fstat mmap close", 0), ("open fstat read close", 1), ("open read close", 2), ("open read read(=0) close", 3), ("openat(dir) read close", 4), ("access() of a missing file", 5), ("one large file, mapped", 6), ("one large file, read", 7)];
    let mut best = vec![f64::MAX; modes.len()];
    for _ in 0..reps { for (mi, &(_, m)) in modes.iter().enumerate() {
        let next = AtomicUsize::new(0); let at = AtomicUsize::new(0);
        let t = Instant::now();
        if m == 4 && dirs.len() > 800 { continue; } // more than may be open at once
        let dfd: Vec<c_int> = if m == 4 { dirs.iter().map(|d| unsafe { open(d.as_ptr(), DIR) }).collect() } else { vec![] };
        if m >= 6 {
            let fd = unsafe { open(onec.as_ptr(), 0) };
            let base = if m == 6 { unsafe { mmap(std::ptr::null_mut(), total, 1, 2, fd, 0) as usize } } else { reserve(total) as usize };
            const C: usize = 256 << 10;
            extern "C" { fn pread(d: c_int, b: *mut c_void, n: usize, o: i64) -> isize; }
            par(j, |_| loop { let i = next.fetch_add(C, Relaxed); if i >= total { break; } let n = C.min(total - i); if m == 7 { unsafe { pread(fd, (base + i) as *mut c_void, n, i as i64); } } sum.fetch_add(touch((base + i) as *const u8, n) as usize, Relaxed); });
            unsafe { close(fd); }
        } else {
            let fresh = if m == 0 || m == 5 { big } else { reserve(total * 2 + (64 << 20)) as usize };
            par(j, |_| {
                let (mut cur, mut end) = (0, 0);
                loop {
                    let i = next.fetch_add(1, Relaxed); if i >= paths.len() { break; }
                    unsafe {
                        if m == 5 { sum.fetch_add(access(missing[i].as_ptr(), 0) as usize, Relaxed); continue; }
                        let fd = if m == 4 { openat(dfd[rel[i].0], rel[i].1.as_ptr(), 0) } else { open(paths[i].as_ptr(), 0) };
                        assert!(fd >= 0);
                        let (p, n);
                        if m == 0 {
                            n = fsize(fd); p = mmap(std::ptr::null_mut(), n, 1, 2, fd, 0) as *const u8;
                        } else {
                            let want = if m == 1 { fsize(fd) } else { sizes[i] + 1 }; // the real thing gives all room that is left
                            if cur + want + 128 > end { let k = (want + 128).max(256 << 10); cur = at.fetch_add(k, Relaxed); end = cur + k; }
                            p = (fresh + cur) as *const u8;
                            n = read(fd, p as *mut c_void, want.max(1)) as usize;
                            if m == 3 { read(fd, p.add(n) as *mut c_void, 1); }
                            cur += n + 128;
                        }
                        close(fd);
                        assert_eq!(n, sizes[i]);
                        sum.fetch_add(touch(p, n) as usize, Relaxed);
                    }
                }
            });
        }
        for d in dfd { unsafe { close(d); } }
        best[mi] = best[mi].min(t.elapsed().as_secs_f64() * 1e6);
    } }
    for (b, m) in best.iter().zip(modes) { if *b == f64::MAX { continue; } println!("-j {j}  {:34} {:9.0} us  {:6.2} us/file", m.0, b, b / paths.len() as f64); }
    let _ = std::fs::remove_file(one);
}
fn fsize(fd: c_int) -> usize { use std::os::fd::FromRawFd; let f = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(fd) }); f.metadata().unwrap().len() as usize }
/// Where the time of one file goes, on one thread; the second time with the paths relative to the directory they share.
fn split(paths: &[CString], sizes: &[usize], reps: usize) {
    let common = { let f = paths[0].to_str().unwrap(); let mut n = f.len(); for p in paths { let p = p.to_str().unwrap(); n = n.min(p.bytes().zip(f.bytes()).take_while(|x| x.0 == x.1).count()); } f[..n].rfind('/').unwrap() + 1 };
    let short: Vec<CString> = paths.iter().map(|p| CString::new(&p.to_str().unwrap()[common..]).unwrap()).collect();
    let buf = reserve(sizes.iter().max().unwrap() + 1);
    for (name, l) in [("whole path", paths), ("relative path", &short[..])] {
        if name != "whole path" { std::env::set_current_dir(&paths[0].to_str().unwrap()[..common]).unwrap(); }
        let mut best = [f64::MAX; 4];
        for _ in 0..reps {
            let mut t = [0f64; 4];
            let mut last = Instant::now();
            let mut lap = |i: usize| { let n = Instant::now(); t[i] += (n - last).as_secs_f64() * 1e6; last = n; };
            for (p, n) in l.iter().zip(sizes) { unsafe {
                let fd = open(p.as_ptr(), 0); lap(0);
                fsize(fd); lap(1);
                assert_eq!(read(fd, buf as *mut c_void, n + 1) as usize, *n); lap(2);
                close(fd); lap(3);
            } }
            for i in 0..4 { best[i] = best[i].min(t[i]); }
        }
        let k = paths.len() as f64;
        let mut st = f64::MAX;
        for _ in 0..reps { let t = Instant::now(); for p in l { std::fs::symlink_metadata(p.to_str().unwrap()).unwrap(); } st = st.min(t.elapsed().as_secs_f64() * 1e6); }
        println!("{name}: lstat alone {:.2} us/file", st / k);
        println!("{name}: open {:.2} fstat {:.2} read (into warm memory) {:.2} close {:.2} us/file", best[0] / k, best[1] / k, best[2] / k, best[3] / k);
    }
}
