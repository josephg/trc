// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for functions
trait T1<A> { } fn f<T>(x: T) where T: T1<_> { }
