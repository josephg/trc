// A place without a size is only named by `let _: T = ..`, whatever its expression begins and ends with.
struct Tail {
    text: [u8],
}
struct Pair(u8, str);

fn tail(x: &[u8; 5]) -> &Tail {
    let whole: *const [u8] = std::ptr::slice_from_raw_parts(x.as_ptr(), 1);
    // Never read: only its places are named.
    unsafe { &*(whole as *const Tail) }
}
fn named(tail: &Tail, pair: &Pair) {
    let _: [u8] = tail.text;
    let _: [u8] = (*tail).text;
    let _: [u8] = (tail.text);
    let _: str = pair.1;
    let _: str = (*pair).1;
}

fn main() {
    let text = String::from("xy");
    let by_ref = &text;
    let _: [u8] = (*by_ref).as_bytes()[..];
    let _: [u8] = (text).as_bytes()[..];
    let _: str = (*by_ref)[..];
    let _: str = (*by_ref).trim()[..];
    let _: str = ((*by_ref).trim()[1..]);
    let _: fn(&[u8; 5]) -> &Tail = tail;
    let _: fn(&Tail, &Pair) = named;
    println!("{text} {}", size_of::<&Tail>());
}
