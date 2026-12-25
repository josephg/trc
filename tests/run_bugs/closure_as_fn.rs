// A closure in parentheses or blocks takes the types of its parameters from the fn pointer that it is cast to.
type Len = fn(&str) -> usize;
macro_rules! as_len { ($e:expr) => { $e as Len } }

fn main() {
    let f = (|x| *x) as fn(&u32) -> u32;
    let g = [((|s| s.len())) as Len, { |s| s.trim().len() } as Len, unsafe { |s| { let n = s.len(); n * 2 } } as Len, |s| s.len() + 1];
    let h = (|s| s.len()) as fn(&'static str) -> _;
    let same = (move |x| x) as fn(&str) -> &str;
    let i = as_len!(|s| s.len() + 5);
    // The cast is one of what the closure is given to, not of the closure.
    let j = (Some(|x: u8| x + 1).unwrap()) as fn(u8) -> u8;
    println!("{} {:?} {} {} {} {}", f(&3), g.map(|g| g(" ab ")), h("abc"), same("same"), i("a"), j(1));
}
