// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for return types
struct P<T> { x: T } fn f() -> P<_> { P { x: 3u8 } }
