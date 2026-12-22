// E0267: `break` in a closure does not reach the loop around it
fn main() {
    loop {
        let f = || {
            break;
        };
        f();
    }
}
