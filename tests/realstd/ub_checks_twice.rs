// What a program calls of the library's generic fns checks `ub_checks()`, whether the image has an instance for it (u8) or not; the library's own code does not.
use std::process::Command;
fn case(n: usize, five: usize, two: usize) {
    unsafe { match n {
        1 => std::mem::forget(Vec::from_raw_parts(8 as *mut u8, five * 2, five)),
        2 => std::mem::forget(Vec::from_raw_parts(8 as *mut i64, five * 2, five)),
        3 => std::mem::forget(String::from_raw_parts(8 as *mut u8, five * 2, five)),
        4 => { let v = [1u8, 2]; std::hint::black_box(&raw const *v.get_unchecked(two)); }
        5 => { let v = [1i128, 2]; std::hint::black_box(&raw const *v.get_unchecked(two)); }
        6 => println!("{}", std::slice::from_raw_parts(1 as *const u32, two).len()),
        7 => println!("{}", std::hint::black_box(std::ptr::NonNull::new_unchecked((two - 2) as *mut u8)).as_ptr() as usize),
        8 => println!("{}", String::from_utf8_unchecked(vec![b'a'; two]).get_unchecked(..five).len()),
        _ => println!("{}", String::from_utf8_unchecked(vec![b'a'; five]).get_unchecked(..two).len()),
    } }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() > 1 { return case(a[1].parse().unwrap(), 4 + a.len() / 2, a.len()); }
    // No processes there.
    if cfg!(target_family = "wasm") { return; }
    // With `-O` there are no checks: then nowhere.
    let ok = |n: usize| { let o = Command::new(&a[0]).arg(n.to_string()).output().unwrap(); (o.status.success(), String::from_utf8_lossy(&o.stderr).contains("unsafe precondition")) };
    let first = ok(2); assert!(first == (false, true) || first == (true, false));
    for n in 1..9 { assert_eq!(ok(n), first, "{n}"); }
    assert_eq!(ok(9), (true, false));
}
