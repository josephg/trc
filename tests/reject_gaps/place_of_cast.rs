fn address(x: f32) -> *const u8 {
    x as *const u8 //~ ERROR
}

fn main() {}
