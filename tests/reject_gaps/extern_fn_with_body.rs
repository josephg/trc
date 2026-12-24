extern "C" {
    fn first(x: [u8; 4]);
    fn second() { //~ ERROR
        first([0; 4]);
    }
}

fn main() {}
