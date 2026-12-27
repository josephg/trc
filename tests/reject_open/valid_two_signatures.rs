// We only look at the first bound with `Fn`. Nothing on stable has two signatures, so nobody can call this.
fn f<T: Fn(i16) -> i32 + Fn(u8) -> i32>(t: T) -> i32 {
    t(3u8) + t(3i16)
}

fn main() {}
