// The callee is what the macro was given.
macro_rules! call { ($e:expr) => { $e () } }

fn main() {
    let _ = call!(5); //~ ERROR
}
