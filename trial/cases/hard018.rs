use lab::*; fn first<I: Iterator<Item = T>, T: Default>(mut i: I) -> T { match i.next() { Some(x) => x, None => T::default() } }
fn main() { show!(first(5..9), first(3u8..3)); }
