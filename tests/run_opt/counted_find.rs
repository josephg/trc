// How many went by before the one that is looked for: the count is read behind the branch and changed on the other side.
#[inline(never)]
fn find(v: &[u8], c: u8) -> Option<usize> { v.iter().copied().position(|x| x == c) }
#[inline(never)]
fn chars(v: &str, c: char) -> Option<usize> { v.chars().position(|x| x == c) }

fn main() {
    println!("{:?} {:?} {:?} {:?}", find(b"abc", b'a'), find(b"abc", b'b'), find(b"abc", b'c'), find(b"abc", b'd'));
    println!("{:?} {:?} {:?}", chars("snow", 's'), chars("snow", 'w'), chars("snow", 'x'));
}
