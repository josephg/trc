// Variables of all kinds that are not `mut`.
fn change(a: u8, b: Vec<u8>) {
    b.push(1);
    let (c, d) = (1, vec![1]);
    d.push(2);
    for f in [String::new()] {
        f.push('c');
    }
    let g = Box::new(a);
    *g = c;
}
fn main() {
    change(1, vec![]);
}
