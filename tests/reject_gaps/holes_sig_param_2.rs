// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for functions
struct P<T> { x: T } fn f(x: P<_>) {}
