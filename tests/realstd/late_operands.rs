// The type of `s` is told by the last operator, for which the ones before it wait.
fn up(a: usize) -> usize { a }
fn align_up(a: usize, b: usize) -> usize { (a + b - 1) & !(b - 1) }
fn bits(a: u16) -> u16 { a }
fn main() {
    let f = |s| { let _k = s == 0; up(2) + s };
    let g = |s| if s == 0 { None } else { Some(up(3) + s) };
    let h = |s| { let _k = s + 0; let r = up(4) + s; r };
    println!("{} {:?} {}", f(1), g(1), h(1));
    let mut offset = 0;
    let mut bump = |size, align| {
        assert!(align <= 16);
        if size == 0 { None } else { let r = align_up(offset, align); offset = r + size; Some(r.try_into().unwrap()) }
    };
    let (a, b): (Option<u32>, Option<u32>) = (bump(3, 1), bump(4, 8));
    println!("{a:?} {b:?} {:?}", bump(0, 1));
    // A literal before `as _` does not have the type that it becomes.
    let x: u8 = -1 as _;
    println!("{x} {}", bits(-2 as _));
}
