// `let x;` that gets its type later, in constants: each body has variables of its own.
const A: [u8; { let i; i = 1; let mut j; j = 0; j += i; j }] = { let a; a = [1; 1]; a };
static B: ([u16; { let x; x = 2usize; x * 2 }], &str) = ([7; 4], "x");
struct G<T>(T);
impl<T> G<T> { const Q: [Option<u8>; { let k; k = 3; if k > 2 { 5 } else { 1 } }] = { let q; q = Some(3); [q; 5] }; }
fn main() {
    const L: [i32; { let z; z = 1; z + 1 }] = { let u; u = 4; [u, u + 1] };
    println!("{:?} {:?} {:?} {:?}", A, B, G::<u8>::Q, L);
}
