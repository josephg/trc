// Elements moved out of arrays by assignments that take them apart.
struct D(u32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn arr() -> [D; 3] { [D(1), D(2), D(3)] }
fn main() {
    let (a, b);
    [a, _, b] = arr(); println!("{} {}", a.0, b.0);
    let mut c = D(10); [_, c, _] = arr(); println!("c {}", c.0);
    let x = arr(); let e; [e, ..] = x; println!("e {}", e.0);
    let y = arr(); let f; [.., f] = y; println!("f {}", f.0);
    let z = arr(); [_, _, _] = z; println!("z {}", z[0].0);
    let g; ([g, ..], _) = (arr(), D(7)); println!("g {}", g.0);
    let w = [(D(20), D(21)), (D(22), D(23))]; let h; [(h, _), _] = w; println!("h {}", h.0);
    let v = [D(30), D(31)]; [_, c] = v; println!("end {}", c.0);
}
