// Some elements moved out of an array: conditionally, in loops, generic, nested, through a box and a closure.
struct D(u32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn two<T>(a: [T; 3], x: &mut T, y: &mut T, c: bool) { if c { [*x, .., *y] = a; } else { [_, *x, _] = a; } }
fn vals() -> [D; 3] { [D(1), D(2), D(3)] }
struct P { l: [D; 2], n: D }
fn main() {
    let (mut p, mut q) = (D(100), D(200));
    for i in 0..3 { let a = [D(i), D(i + 10), D(i + 20)]; if i != 1 { [p, _, q] = a; } else { [_, q, ..] = a; } println!("{i}: {} {}", p.0, q.0); }
    two(vals(), &mut p, &mut q, true); println!("{} {}", p.0, q.0); two(vals(), &mut p, &mut q, false); println!("{} {}", p.0, q.0);
    let s = P { l: [D(40), D(41)], n: D(42) }; [_, p] = s.l; println!("n {}", s.n.0);
    let mut a = vals(); a[1] = D(50); [p, ..] = a; println!("{}", p.0);
    let mut m = vals(); [p, _, _] = m; m = [D(60), D(61), D(62)]; println!("{}", m[0].0);
    let n = [vals(), vals()]; [[_, p, _], _] = n; println!("{}", p.0);
    let b = Box::new([D(70), D(71)]); [p, _] = *b; println!("{}", p.0);
    let t = [String::from("x"), String::from("y"), String::from("z")]; let mut u = String::new(); let f = || { [_, u, _] = t; }; f(); println!("{u}");
    let k = [(D(80), 1), (D(81), 2)]; let j; [_, (_, j)] = k; println!("{j}");
}
