// `&raw` of all sorts of places that are not temporaries.
const PAIR: (i32, (i64, &[u8; 2])) = (1, (2, &[3, 4])); const R: &(i32, i64) = &(5, 6); const A: [i32; 2] = [1, 2]; const S: &[i32] = &[7, 8];
static ST: (u8, [u8; 2]) = (9, [1, 2]); struct Q { a: Box<(u8, u8)>, v: Vec<u8> } fn q() -> Q { Q { a: Box::new((1, 2)), v: vec![3] } }
macro_rules! x { ($e:expr) => { std::ptr::addr_of!($e.1) } } macro_rules! y { ($e:expr) => { &raw const $e } }
union U { a: u32, b: f32 }
fn main() { unsafe {
    println!("{} {:?} {} {} {}", *&raw const R.1, &*&raw const *S, 1, *&raw const S[1], *&raw const PAIR.1.1[1]);
    let r = &raw const ST.1[1]; let z = (1, 2u8); println!("{} {} {}", *r, *x!(z), *y!((z).0)); let u = U { a: 1 }; println!("{}", *&raw const u.a);
    let s = [1u8, 2, 3]; println!("{:?}", &*&raw const s[1..]); let qq = q(); println!("{} {}", *&raw const qq.a.1, *&raw const qq.v[0]);
    let f = |a: &(u8, u8)| *&raw const a.1; println!("{}", f(&(1, 2))); let c = move || *&raw const z.1; println!("{}", c()); let t = &&(1, 2); println!("{}", *&raw const t.0);
    let mut m = (vec![1], 2); println!("{}", *&raw mut m.0[0]); (&raw mut m.1).write(4); let w = (&raw const m).read_unaligned().1; println!("{w}"); std::mem::forget(m.0);
} }
