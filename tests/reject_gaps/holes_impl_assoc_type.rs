// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for associated types
struct P<T> { x: T } trait T1 { type A; } impl T1 for P<u8> { type A = P<_>; }
