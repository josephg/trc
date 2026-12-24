struct F<T> { d: T } fn n<T: ?Sized>() {} fn g<T: ?Sized>() { n::<F<T>>() } fn main() { g::<str>() }
