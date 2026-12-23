struct A; #[derive(Debug)] struct B<T>(T); fn main() { println!("{:?}", B(A)); }
