// E0716
// A fn of our own with the name of one whose calls are promoted.
trait Me: Sized { fn me(&self) -> &Self { self } }
impl Me for usize {}
fn size_of<T>() -> usize { 8 }
fn main() {
    let x = size_of::<u64>().me(); //~ ERROR
    println!("{x}");
}
