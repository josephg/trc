// A format string that a macro has: its line there, not that of the call.
macro_rules! say {
    () => {
        println!("{"); //~ ERROR
    };
}
fn main() {
    say!();
}
