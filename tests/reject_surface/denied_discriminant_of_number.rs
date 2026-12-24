fn main() {
    let _ = std::mem::discriminant(&1u8); //~ ERROR
}
