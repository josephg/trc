// flags: --edition 2024
static mut LIST: [u32; 3] = [1, 2, 3];
fn list() {
    println!("{} {}", 1, unsafe { LIST.len() }); //~ ERROR
}
#[allow(static_mut_refs)]
fn allowed() { println!("{}", unsafe { LIST.len() }); }
fn main() {
    println!("{:?} {}", vec![1, 2], format!("{}", 3));
    list();
    allowed();
    println!("{:?}", [1, 2, 3].iter().map(|x| x + 1).collect::<Vec<_>>());
}
