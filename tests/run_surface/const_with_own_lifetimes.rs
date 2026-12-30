// Constants without a name may have labels and lifetimes of their own.
struct A<const N: usize>;
impl<const N: usize> A<N> {
    fn n(&self) -> usize { N }
}
const fn first<'a>(a: &'a [usize]) -> usize { a[0] }
fn of_result<'a>(_: &'a u8) -> A<{ 'a: loop { break 'a 7 } }> { A }
struct InField<'a>(&'a u8, [u8; { const fn f<'b, 'c: 'b>(a: &'b u8, _: &'c u8) -> usize { *a as usize } f(&3, &4) }]);
fn in_where<'a>(_: &'a u8) -> usize where [(); { let f: for<'b> fn(&'b [usize]) -> usize = first; let _ = f; 2 }]: Sized { 1 }
fn main() {
    let of_static = A::<{ let a: &'static usize = &5; *a }>;
    println!("{} {}", of_result(&1).n(), of_static.n());
    let field = InField(&1, [2; 3]);
    println!("{} {} {}", field.0, field.1.len(), in_where(&1));
}
