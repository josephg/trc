// A token that a macro wrote into the arguments of others, one of the library and one of the compiler's own among them.
macro_rules! show {
    () => {
        println!(
            "{} {}",
            line!(),
            missing, //~ ERROR
        );
    };
}

fn main() {
    show!();
}
