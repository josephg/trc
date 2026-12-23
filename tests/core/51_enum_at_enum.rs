// Wrong code: an enum that begins where the enum around it does was tested with the tag of that one.
#[derive(Clone, Copy)] enum E1 { V0, V1(isize, (i16, i8, bool)), V2 }
#[derive(Clone, Copy)] struct S4(u16, i8, E1);
enum E5 { V0, V1([u8; 17]), V2(S4, char) }
enum G<T> { A(T, char), B([u16; 3]), C }
#[inline(never)] fn n(e: &E5) -> i32 { match *e { E5::V2(S4(_, _, E1::V1(..)), ..) => 2, E5::V2(S4(_, _, E1::V0), _) => 5, E5::V2(..) => 3, E5::V1(_) => 6, _ => 4 } }
#[inline(never)] fn m(e: E5) -> i32 { match e { E5::V2(S4(a, _, E1::V1(b, (_, c, _))), d) => a as i32 + b as i32 + c as i32 + d as i32, E5::V2(S4(_, _, E1::V2), _) => 1, E5::V1(b) => b[16] as i32, _ => 0 } }
#[inline(never)] fn g<T>(e: &G<G<T>>, f: fn(&T) -> i32) -> i32 { match e { G::A(G::A(x, _), _) => f(x), G::A(G::B(l), 'b') => l[2] as i32, G::A(G::B(_), _) => 7, G::A(G::C, _) => 8, G::B(_) => 9, G::C => 10 } }
fn main() {
    let v = |e| E5::V2(S4(73, -1, e), 'a'); let one = E1::V1(95, (3, 5, false));
    let r = [n(&v(one)), n(&v(E1::V0)), n(&v(E1::V2)), n(&E5::V1([1; 17])), n(&E5::V0), m(v(one)), m(v(E1::V0)), m(v(E1::V2)), m(E5::V1([9; 17])), m(E5::V0)];
    if r != [2, 5, 3, 6, 4, 73 + 95 + 5 + 97, 0, 1, 9, 0] { panic!() }
    let f = |x: &E1| match x { E1::V0 => 1, E1::V1(..) => 2, E1::V2 => 3 };
    let r = [g(&G::A(G::A(one, 'x'), 'y'), f), g(&G::A(G::A(E1::V0, 'x'), 'y'), f), g::<E1>(&G::A(G::B([1, 2, 3]), 'b'), f), g::<E1>(&G::A(G::B([1, 2, 3]), 'c'), f), g::<E1>(&G::A(G::C, 'b'), f), g::<E1>(&G::B([1; 3]), f), g::<E1>(&G::C, f)];
    if r != [2, 1, 3, 7, 8, 9, 10] { panic!() }
}
