// cannot borrow `*self` as mutable more than once at a time
// The borrow of one round is only returned in that round; the next one borrows again.
struct Source {
    items: Vec<i32>,
    at: usize,
}
impl Source {
    fn next(&mut self) -> Option<&mut i32> {
        self.at += 1;
        self.items.get_mut(self.at - 1)
    }
    fn next_even(&mut self) -> Option<&mut i32> {
        while let Some(x) = self.next() {
            if *x % 2 == 0 {
                return Some(x);
            }
        }
        None
    }
}
fn main() {
    let mut s = Source { items: vec![1, 3, 4, 5, 6], at: 0 };
    *s.next_even().unwrap() += 10;
    *s.next_even().unwrap() += 10;
    assert!(s.next_even().is_none());
    assert_eq!(s.items, [1, 3, 14, 5, 16]);
}
