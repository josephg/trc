// flags: -C debug-assertions
// Raw pointers that are null or not aligned, and enums that `transmute` makes of a wrong number: each case ends a process of its own.
#![allow(dead_code, invalid_value, unused)]
use std::mem::transmute;
#[repr(C)] struct Two { a: u32, b: u8 }
#[repr(u16)] #[derive(Clone, Copy)] enum Few { A = 2, B, C = 9 }
#[derive(Clone, Copy)] enum Small { X, Y }
fn read_of<T: Copy>(p: *const T) -> T { unsafe { *p } }
fn lent_of<T>(p: *const T) -> bool { let r = unsafe { &*p }; true }
fn cases() -> Vec<(&'static str, fn(&[u32; 4]))> { vec![
    ("read", |x| { let p = x.as_ptr(); println!("{}", unsafe { *p.byte_add(4) }); let y = unsafe { *p.byte_add(2) }; println!("{y}") }),
    ("write", |x| { let mut y = [1u32, 2]; let p = y.as_mut_ptr(); unsafe { *p.byte_add(1) = 3 }; println!("{y:?}") }),
    ("lent", |x| { let p = unsafe { x.as_ptr().byte_add(3) }; let r = unsafe { &*p }; println!("lent") }),
    ("raw", |x| { let p = unsafe { x.as_ptr().byte_add(3) }; let r = unsafe { &raw const *p }; println!("{}", r == p) }),
    ("part lent", |x| { let p = unsafe { x.as_ptr().byte_add(1) } as *const Two; let r = unsafe { &(*p).b }; println!("{r}") }),
    ("part read", |x| { let p = unsafe { x.as_ptr().byte_add(1) } as *const Two; let r = unsafe { (*p).b }; println!("{r}") }),
    ("null", |_| { let p = std::ptr::null::<u8>(); println!("{}", unsafe { *p }) }),
    ("null lent", |_| { let p = std::ptr::null::<()>(); let r = unsafe { &*p }; println!("{r:?}") }),
    ("nothing at null", |_| { let p = std::ptr::null::<()>(); println!("{:?}", unsafe { *p }) }),
    ("of a parameter", |x| { println!("{}", read_of(x.as_ptr())); println!("{}", read_of(unsafe { x.as_ptr().byte_add(2) })) }),
    ("lent of a parameter", |x| { println!("{}", lent_of(x.as_ptr())); println!("{}", lent_of(unsafe { x.as_ptr().byte_add(2) })) }),
    ("two pointers", |x| { let p = x.as_ptr(); let q = &raw const p; println!("{}", unsafe { **q }); let q = unsafe { q.byte_add(4) }; println!("{}", unsafe { **q }) }),
    ("enum", |_| { for n in [2, 3, 9, 4] { println!("{}", unsafe { transmute::<u16, Few>(n) } as u16) } }),
    ("small enum", |_| { for n in [0, 1, 2] { println!("{}", unsafe { transmute::<u8, Small>(n) } as u8) } }),
    ("option", |_| { for n in [0, 1, 2, 3] { println!("{}", unsafe { transmute::<u8, Option<Small>>(n) }.is_some()) } }),
    ("char", |_| println!("{:?}", unsafe { transmute::<u32, Option<char>>(97) })),
] }
fn main() {
    // There are no processes on wasm.
    if cfg!(target_family = "wasm") { return; }
    let x = [0u32, 1, 2, 3];
    if let Some(n) = std::env::args().nth(1) { return cases()[n.parse::<usize>().unwrap()].1(&x); }
    for (n, (name, _)) in cases().into_iter().enumerate() {
        let done = std::process::Command::new(std::env::current_exe().unwrap()).arg(n.to_string()).output().unwrap();
        let said = String::from_utf8_lossy(&done.stderr).into_owned();
        // An address is another one each time.
        let words = said.lines().find(|l| !l.contains(".rs:") && ["pointer", "reference", "enum"].iter().any(|w| l.contains(w))).unwrap_or("").split(" but is ").next().unwrap();
        println!("{name}: {:?} {:?} {words}", done.status.success(), String::from_utf8_lossy(&done.stdout));
    }
}
