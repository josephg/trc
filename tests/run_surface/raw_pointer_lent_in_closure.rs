// What a closure captures is behind a `&` in it: a pointer to a raw pointer there does not stop writes through that.
fn main() {
    let mut m = (1, 2);
    let p = &raw mut m;
    let mut n = 0;
    let shared = || { let r = &p; unsafe { *p = (3, 4); } unsafe { (**r).0 } };
    println!("{}", shared());
    let mut counts = || { n += 1; let r = &p; unsafe { (*p).0 += 1; } unsafe { (**r).0 + n } };
    println!("{} {}", counts(), counts());
    let moved = move || { let r = &p; unsafe { *p = (7, 8); } unsafe { (**r).1 } };
    println!("{}", moved());
    let inner = move || (|x: i32| { let q = unsafe { &(*p).0 }; *q + x })({ unsafe { *p = (40, 2); } 1 });
    println!("{} {n} {m:?}", inner());
}
