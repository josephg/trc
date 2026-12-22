trait B {} trait Q<T> { type A; } fn d(_: impl Q<(), A = <() as Q<impl B>>::A>) {} impl<T> Q<T> for () { type A = u32; } fn main() {}
