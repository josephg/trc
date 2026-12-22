#[derive(PartialEq)] struct T(&'static T); static A: T = T(&B); static B: T = T(&A); const C: &T = &A; fn main() { if let C = C {} }
