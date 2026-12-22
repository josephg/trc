// compile_error! in code that never runs
fn main() {
    if cfg!(any()) {
        compile_error!("not even here");
    }
}
