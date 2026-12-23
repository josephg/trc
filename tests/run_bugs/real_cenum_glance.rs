#[derive(PartialEq)] enum O { A, B } struct St { l: u8, status: O } struct Sk { v: [St; 2] } impl Sk { fn last(&self) -> &St { &self.v[1] } }
fn main() { let s = Sk { v: [St { l: 1, status: O::A }, St { l: 2, status: O::B }] }; println!("{} {} {}", s.last().status != O::A, s.last().status == O::B && s.last().l == 2, O::A == s.last().status); }
