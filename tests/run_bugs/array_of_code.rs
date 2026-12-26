// Generic fns and closures in an array become pointers (faer). What the first reading of an element asks of its type
// is not asked of nobody, and a pointer to a closure takes any lifetime, as the closure does.
struct View<'a, T>(&'a mut [T]);
struct Own<T>(Vec<T>);
impl<T> Own<T> {
    fn view(&mut self) -> View<'_, T> {
        View(&mut self.0)
    }
}

fn first<'a, T: Copy>(v: &'a mut [T], _: usize) -> View<'a, T> {
    View(&mut v[..1])
}
fn last<'a, T: Copy>(v: &'a mut [T], _: usize) -> View<'a, T> {
    let from = v.len() - 1;
    View(&mut v[from..])
}
fn whole<'a, T: Copy>(v: &'a mut [T], _: usize) -> View<'a, T> {
    View(v)
}

fn store<T: Copy>(to: View<'_, T>, from: Option<View<'_, T>>, _: bool) {
    if let Some(from) = from {
        to.0[0] = from.0[0];
    }
}
fn add(x: &mut u32) {
    *x += 1;
}

fn main() {
    let numbers = &mut *vec![1usize, 2, 3];
    for pick in [first, last, whole] {
        for k in [10, 20] {
            pick(numbers, k).0[0] += k;
        }
    }
    println!("{numbers:?}");

    for go in [|a: View<'_, _>, b: Option<View<'_, _>>, _| store(a, b, true), store] {
        for on in [true, false] {
            let mut to = Own(vec![0u32]);
            let mut from = Own(vec![7u32]);
            go(to.view(), Some(from.view()), on);
            println!("{} {}", to.0[0], from.0[0]);
        }
    }
    for go in [|x: &mut u32| *x += 2, add] {
        let mut n = 0;
        go(&mut n);
        println!("{n}");
    }
}
