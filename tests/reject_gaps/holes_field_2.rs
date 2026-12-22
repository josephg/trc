// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for structs
struct P<T> { x: T } struct Q { x: P<_> }
