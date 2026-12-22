// core takes `(e)` for a tuple when a comma of a generic argument list is directly inside: "mismatched types: expected `u64`, found `(u64)`".
struct Pair<A, B> {
    a: A,
    b: B,
}
fn first<A, B>(a: A, _b: B) -> A {
    a
}
fn main() {
    let p = Pair { a: 1u64, b: 2u8 };
    let q = unsafe { (&p as *const Pair<u64, u8>).read() };
    let _n: u64 = (first::<u64, u8>(q.a, q.b));
}
