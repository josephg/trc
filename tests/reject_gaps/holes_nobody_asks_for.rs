// rustc: error[E0282]: type annotations needed
// Nothing asks for these type arguments, so nothing but the end of the body notices that they stay open.
fn foo<T, U>(_: U) {}
fn size<T>() -> usize { 0 }
fn main() {
    foo(|| {});
    let _ = size::<_>();
}
