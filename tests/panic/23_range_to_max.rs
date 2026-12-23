// The end of an inclusive range is looked at before 1 is added.
fn main() { let m = std::hint::black_box(usize::MAX); let a = [1, 2, 3]; println!("{:?} {:?}", &a[..=2], &a[3..=2]); println!("{:?}", &a[1..=m]); }
