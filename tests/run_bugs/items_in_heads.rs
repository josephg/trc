// Items in blocks anywhere in a discriminant, in the fields of variants and in arguments of types: each is found once.
enum E { A = 1 + { struct S(isize); S(2).0 }, B, C = { enum F { X = 9 } F::X as isize }, D = if true { const K: isize = 40; K } else { 5 } }
enum V { V([u8; { const K: usize = 2; K }]), W { a: [u8; { fn n() {} 3 }] } }
enum G<const N: usize> { A([u8; N]) }
type T = G<{ struct Q; 4 }>;
fn main() {
    println!("{} {} {} {}", E::A as i32, E::B as i32, E::C as i32, E::D as i32);
    for x in [V::V([1; 2]), V::W { a: [2; 3] }] { match x { V::V(v) => println!("{v:?}"), V::W { a } => println!("{a:?}") } }
    let T::A(x) = T::A([0; 4]);
    println!("{}", x.len());
}
