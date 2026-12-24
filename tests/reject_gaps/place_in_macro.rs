// What a macro of the crate wrote is told in the text of the macro, not at the call.
macro_rules! twice {
    ($e:expr) => {
        $e.doubled() //~ ERROR
    };
}

fn main() {
    let x = twice!(3);
}
