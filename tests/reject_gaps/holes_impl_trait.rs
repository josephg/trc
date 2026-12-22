// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for implementations
struct P<T> { x: T } trait T1 { } impl T1 for P<_> { }
