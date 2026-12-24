// Arrays of fn items: of one and the same they keep its type, else they are of pointers. Fragments that end within a `>>=`.
fn g(x: i32) -> i32 { x } fn h(x: i32) -> i32 { x * 2 }
unsafe fn us(x: i32) -> i32 { x + 7 }
const K: Option<i32> = [Some][0](5);
const Z: Option<i32> = { let f = [Some, Some]; f[1](6) };
fn id<T>(t: T) -> T { t }
macro_rules! two { ($($n:ident: $t:ty = $e:expr);*) => { $(let $n: $t = $e; println!("{:?} {}", $n, stringify!($t));)* } }

fn main() {
    two!(a: Vec<Vec<u32>>= vec![vec![1]]; b: Option<u8>= None; c: Vec<Vec<Vec<i8>>>= vec![vec![vec![4]]]);
    let a = [g]; let b = [g, g]; let c = [g, h]; let d = [g, h, g]; let e = [g as fn(i32) -> i32, h]; let f = [g, us]; let i = [us, g];
    println!("{} {} {} {} {} {} {}", std::mem::size_of_val(&a), std::mem::size_of_val(&b), std::mem::size_of_val(&c), std::mem::size_of_val(&d), std::mem::size_of_val(&e), std::mem::size_of_val(&f), std::mem::size_of_val(&i));
    println!("{} {} {} {} {}", a[0](1), b[1](2), c[1](3), d[2](4), unsafe { f[1](5) + i[0](1) + i[1](2) });
    let j = [|x: i32| x + 1, |x: i32| x + 2]; println!("{} {}", std::mem::size_of_val(&j), j[1](5));
    let k = [|x: i32| x + 1]; println!("{} {}", std::mem::size_of_val(&k), k[0](5));
    let l = [g, |x: i32| x + 5]; println!("{} {}", std::mem::size_of_val(&l), l[1](5));
    let m = [|x: i32| x + 5, g]; println!("{} {}", std::mem::size_of_val(&m), m[0](5));
    let n = [id, id]; println!("{} {}", std::mem::size_of_val(&n), n[1](5));
    let o = vec![g, h]; println!("{} {}", o.len(), o[1](5));
    for f in [g, h] { println!("{}", f(7)); }
    let t: [(&str, fn(i32) -> i32); 2] = [("g", g), ("h", h)]; println!("{}", t[1].1(4));
    println!("{K:?} {Z:?}"); let _: [!; 0] = [const { panic!() }; 0];
    let p = &[g, h][..]; println!("{}", p[1](9));
    let q = [g, |_| 2, |_| 3]; println!("{} {}", q[0](4), q[2](4));
}
