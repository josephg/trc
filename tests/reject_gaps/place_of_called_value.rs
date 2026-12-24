macro_rules! call {
    ($value:expr) => {
        $value()
    };
}

fn main() {
    call!(1u8); //~ ERROR
}
