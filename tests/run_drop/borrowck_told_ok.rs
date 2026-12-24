// What a bound tells of the type of a parameter is known before the argument is read: that is borrowed again.
struct R<I> { n: u32, i: I }
trait Src<B> {}
impl<'b> Src<&'b mut Vec<u8>> for u8 {}
impl<I> R<I> { fn ev<B>(&mut self, b: B) -> u32 where I: Src<B> { drop(b); self.n += 1; self.n } }
fn ev<I, B>(_i: I, _b: B) where I: Src<B> {}
fn f(r: &mut R<u8>, buf: &mut Vec<u8>) -> u32 { loop { buf.clear(); let n = r.ev(buf); if n > 3 { return n; } } }
fn main() {
    println!("{}", f(&mut R { n: 0, i: 0 }, &mut vec![]));
    let mut v = vec![1];
    let buf: &mut Vec<u8> = &mut v;
    ev(1u8, buf);
    buf.push(2);
    println!("{}", v.len());
}
