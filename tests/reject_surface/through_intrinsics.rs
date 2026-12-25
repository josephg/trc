// Stable by accident: a lint, denied by default since 1.101.
fn main() {
    println!("{}", unsafe { std::intrinsics::transmute::<u32, f32>(7) }); //~ ERROR
}
