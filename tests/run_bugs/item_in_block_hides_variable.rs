// An item in a block hides the variable of that name around the block, also above where it stands.
fn main() {
    let f = || 1;
    let n = {
        let n = f();
        fn f() -> i32 {
            2
        }
        n
    };
    println!("{n} {}", f());
}
