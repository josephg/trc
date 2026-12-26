// The constant that panics is named with its path.
mod inner {
    pub const TOO_LARGE: u8 = 255 + 1;
}
const NONE: u8 = [1, 2][5];
const PANICS: () = panic!("text");
fn main() {}
