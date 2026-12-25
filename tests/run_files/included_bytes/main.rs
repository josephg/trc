// `len` in constants, which has a short way, and byte strings with each kind of escape.
const fn sum(b: &[u8]) -> usize { let (mut n, mut i) = (0, 0); while i < b.len() { n += b[i] as usize; i += 1; } n }
struct Own([u8; 3]);
impl Own { const fn len(&self) -> usize { self.0.len() + 10 } }
const S: usize = "héllo".len();
const W: &[u16] = &[1, 2, 3];
const P: usize = (W as *const [u16]).len();
const Z: usize = [(); 1000].as_slice().len();
const O: usize = Own([1; 3]).len();
static ALL: &[u8] = b"a\\b\"c\rd\x00\x7f\x80\xfF\xAb\n\t\0\'e\
    f";
static HEX: &[u8] = b"\x5c\x22\x0d\\x41\"x41";
fn main() {
    println!("{S} {P} {Z} {O} {}", const { sum(b"abc\xff") });
    println!("{ALL:?} {HEX:?} {:?}", br"\x41\");
    println!("{:?}", include_bytes!("all.dat"));
}
