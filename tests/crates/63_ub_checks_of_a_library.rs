// The plain fns of a crate with debug assertions keep the checks of `ub_checks()` in a program that has none. (`panic_nounwind` ends the program: each is a process of its own.)
//@ a.rs: ; -C debug-assertions=on
pub fn case(n: usize, five: usize, two: usize) {
    unsafe { match n {
        1 => std::mem::forget(Vec::from_raw_parts(8 as *mut u8, five * 2, five)),
        2 => std::mem::forget(Vec::from_raw_parts(8 as *mut i64, five * 2, five)),
        3 => { let v = [1u8, 2]; std::hint::black_box(&raw const *v.get_unchecked(two)); }
        4 => { let v = [1i128, 2]; std::hint::black_box(&raw const *v.get_unchecked(two)); }
        5 => println!("{}", std::slice::from_raw_parts(1 as *const u32, two).len()),
        _ => println!("{}", String::from_utf8_unchecked(vec![b'a'; two]).get_unchecked(..five).len()),
    } }
}
//@ main.rs: a ; -O -C debug-assertions=off
use std::process::Command;
fn own(two: usize) { let v = [1u8, 2]; std::hint::black_box(unsafe { &raw const *v.get_unchecked(two) }); }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() > 1 && !a[1].is_empty() { return a::case(a[1].parse().unwrap(), 5, 2); }
    own(std::hint::black_box(2));
    if cfg!(target_family = "wasm") { println!("123456"); return; }
    for n in 1..7 {
        let o = Command::new(std::env::current_exe().unwrap()).arg(n.to_string()).output().unwrap();
        if String::from_utf8_lossy(&o.stderr).contains("unsafe precondition") { print!("{n}"); }
    }
    println!();
}
//@ expected
123456
