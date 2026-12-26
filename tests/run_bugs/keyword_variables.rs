// A variable `r#return` is not what `return` means (boa_engine).
struct Has(u8);
impl Has { fn call(&self, x: u8) -> u8 { self.0 + x } }
fn close(m: Option<Has>) -> Option<u8> {
    let r#return = m;
    if let Some(r#return) = r#return { Some(r#return.call(1)) } else { return Some(9); }
}
fn silent(r#return: u8, n: &mut u8) { if r#return == 1 { return; } *n += r#return; }
fn from_loop(r#break: u8, r#continue: u8) -> u8 {
    let mut sum = 0;
    for i in 0..10 {
        if i == r#continue { continue }
        if i == r#break { break }
        sum += i;
    }
    let r#true = false;
    if true && !r#true { sum + { let r#loop = 100; loop { break r#loop } } } else { 0 }
}
fn main() {
    let mut n = 0;
    silent(1, &mut n);
    silent(2, &mut n);
    println!("{:?} {:?} {n} {}", close(Some(Has(1))), close(None), from_loop(5, 2));
    let r#match = 3; let r#if = match r#match { 3 => "three", _ => "?" }; println!("{}", if r#match == 3 { r#if } else { "" });
}
