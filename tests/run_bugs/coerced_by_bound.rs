// The first argument has one impl of the bound, and that says what the second one is: it is made that.
trait Takes<B> {
    fn len(&self, b: B) -> usize;
}
impl<'b> Takes<&'b Vec<u8>> for u8 {
    fn len(&self, b: &'b Vec<u8>) -> usize {
        b.len()
    }
}
impl<'b> Takes<&'b mut Vec<u8>> for u16 {
    fn len(&self, b: &'b mut Vec<u8>) -> usize {
        b.push(0);
        b.len()
    }
}
impl Takes<Box<dyn Fn(usize) -> usize>> for i8 {
    fn len(&self, b: Box<dyn Fn(usize) -> usize>) -> usize {
        b(1)
    }
}
impl Takes<&'static [u8]> for i16 {
    fn len(&self, b: &'static [u8]) -> usize {
        b.len()
    }
}
impl Takes<&'static str> for i32 {
    fn len(&self, b: &'static str) -> usize {
        b.len()
    }
}
impl Takes<fn(usize) -> usize> for i64 {
    fn len(&self, b: fn(usize) -> usize) -> usize {
        b(5)
    }
}
fn call<I: Takes<B>, B>(i: I, b: B) -> usize {
    i.len(b)
}
struct Tuple<I: Takes<B>, B>(I, B);
struct Named<I: Takes<B>, B> {
    i: I,
    b: B,
}
struct By;
impl By {
    fn call<I: Takes<B>, B>(&self, i: I, b: B) -> usize {
        i.len(b)
    }
}
fn bounded<I: for<'a> Takes<&'a str>>(i: I, s: &String) -> usize {
    call(i, s)
}
impl<'a> Takes<&'a str> for By {
    fn len(&self, b: &'a str) -> usize {
        b.len()
    }
}
fn six(n: usize) -> usize {
    n + 6
}

fn main() {
    let v = &mut vec![1, 2];
    println!("{} {}", call(1u8, v), call({ 1u16 }, v));
    v.push(3);
    println!("{} {}", call(1u8, &mut *v), By.call(1u16, v));
    let t = Tuple(1u8, v);
    println!("{}", t.0.len(t.1));
    let (i, b) = (1u8, &mut *v);
    let n = Named { i, b };
    println!("{}", n.i.len(n.b));
    let (i, b) = (1u16, v);
    let n = Named { i, b };
    println!("{}", n.i.len(n.b));
    b.push(4);
    let add = Box::new(|x| x + 40);
    println!("{} {} {}", call(1i8, add), call(1i16, &[1, 2, 3]), call(1i16, b"four"));
    println!("{} {}", call(1i64, six), call(1i64, |x| x * 2));
    println!("{}", bounded(By, &"seven..".to_string()));
}
