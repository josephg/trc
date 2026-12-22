// `extern "C"` blocks in several files, the same fn declared more than once.
mod out;
mod out2;
fn main() { out::show(72); out2::show(105); out2::show(10); }
