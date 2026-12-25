struct Any<X: ?Sized>(Box<X>);
struct B<X: ?Sized>(u8, X);
enum E<X: ?Sized> { A(Box<X>) } fn main() { let _ = Any::<str>;
let _ = E::<str>::A;
let b = Any::<str>("a".into());
println!("{}", b.0);
let r: &B<[u8]> = &B(1, [2u8, 3]);
println!("{}", r.1.len());
}
