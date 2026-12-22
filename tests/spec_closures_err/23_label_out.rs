// E0767: the label is outside of the closure
fn main() {
    'a: loop {
        let f = || loop {
            break 'a;
        };
        f();
    }
}
