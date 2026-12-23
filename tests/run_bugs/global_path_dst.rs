// What follows a path that begins with `::` decides what is expected of it, as with other paths.
macro_rules! nz { ($t:ident, $v:literal) => { ::core::num::NonZero::<$t>::new($v).unwrap() }; }
fn main() {
    println!("{:?}", [nz!(usize, 1), nz!(usize, 6), nz!(usize, 11)]);
    println!("{:?}", [[0; 3], ::std::hint::black_box(Some([5usize; 3])).unwrap(), ::std::convert::identity([[7; 3]; 2])[1]]);
    let x: u8 = ::std::cmp::max(300u32, 2) as u8; let y: String = ::std::option::Option::Some("a").map(|x| x.to_string()).unwrap(); let b: bool = ::std::cmp::max(3u64, 4) == 4;
    println!("{x} {y} {b} {:?}", (|| -> Option<[u64; 4]> { Some([::std::option::Option::Some([1u64; 4])?, [2; 4]][1]) })());
}
