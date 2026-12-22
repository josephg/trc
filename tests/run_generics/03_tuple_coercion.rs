// Tuple elements coerce even where the tuple has no layout yet.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn say(n: u32) {
    if n > 9 {
        say(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn show(n: u32) {
    say(n);
    unsafe {
        putchar(10);
    }
}
fn pair<T: Copy>(t: T, n: &[T; 2]) -> T {
    let q: (&[T], T) = (n, t);
    let e: &[T] = &if q.0.len() == 2 {
        [t, q.0[1]]
    } else {
        [q.1, q.1]
    };
    e[1]
}
fn main() {
    show(pair(5u32, &[1, 2]));
    show(pair(5u8, &[1, 3]) as u32);
}
