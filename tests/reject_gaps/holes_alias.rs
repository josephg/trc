// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for type aliases
type A = (u8, _); fn main() { let a: A = (1, 2); }
