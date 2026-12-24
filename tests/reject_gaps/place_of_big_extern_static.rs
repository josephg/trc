const N: usize = 1 << 61;
struct Big([u8; N]);
unsafe extern "C" {
    static B: Big; //~ ERROR
}
fn main() {}
