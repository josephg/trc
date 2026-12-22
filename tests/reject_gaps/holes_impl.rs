// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for implementations
struct P<T> { x: T } impl P<_> { fn f() {} }
