// Large statics of zeros are aligned as their type asks for.
#[repr(align(128))] struct A([u8; 5000]);
static X: A = A([0; 5000]); static Y: A = A([0; 5000]); static mut Z: A = A([0; 5000]); static P: [u8; 4200] = [0; 4200]; static W: A = A([0; 5000]);
fn main() {
    for p in [&X as *const A, &Y, &raw const Z, &W] { assert_eq!(p as usize % 128, 0); }
    println!("{}", P[4199] + W.0[4999]);
}
