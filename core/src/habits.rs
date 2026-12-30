//! Lints about bodies that rustc warns of without being asked, like those of advice.rs: a `transmute` that a method of
//! the library does as well, a `clone` that only copies a reference, and fns that cannot return without calling
//! themselves.
