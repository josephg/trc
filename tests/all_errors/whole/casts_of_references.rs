fn main() {
    let a = &mut 1 as &u8;
    let b = &mut 1u8 as &u8;
    let mut x = 3u16;
    let c = &mut x as &u16;
    println!("{a} {b} {c}");
    let d = &[1, 2] as &[u8];
    let e = &mut [1, 2] as &[u8];
    let f = &mut [1u8, 2] as &mut [u8];
    let g = &1 as &u8;
    let h = &mut 5 as &mut i64;
    let i = &mut 5 as *mut i64;
    let j = &mut 1 as *const u8;
    let k = &&1 as &&u8;
    let l = Box::new(1) as Box<u8>;
    let m = "a" as &str;
    let n = &String::from("ab") as &str;
    let o = &vec![1, 2] as &[u8];
    let p = &mut 1 as &dyn std::fmt::Display;
    let q = &1 as &dyn std::fmt::Debug;
    let r = Some(1) as Option<u8>;
    let s = [1, 2] as [u8; 2];
    let t = (1, 2) as (u8, u16);
    let u = &Box::new(1) as &u8;
    println!("{d:?} {e:?} {f:?} {g} {h} {k} {l} {m} {n} {o:?} {p} {q:?} {r:?} {s:?} {t:?} {u}");
    unsafe { println!("{} {}", *i, *j) };
}
