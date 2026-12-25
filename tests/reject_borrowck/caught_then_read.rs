// E0503
// A closure that is still used has the variable, a number, borrowed for its change.
fn main() {
    let mut x = 1;
    let mut c = || x += 1;
    let y = x + 1; //~ ERROR
    c();
    println!("{y}");
}
