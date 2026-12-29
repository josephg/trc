// edition: 2024
// References to what has no size, made of numbers, in patterns.
const ZST: &() = unsafe { std::mem::transmute(1usize) };
const ZST_ARR: &[u8; 0] = unsafe { std::mem::transmute(1usize) };
fn main() {
    let z = match &() { ZST => 9 }; println!("{}", z);
    let z = match b"" { ZST_ARR => 10 }; println!("{}", z);
    let z = match () { () => 11 }; println!("{}", z);
}
