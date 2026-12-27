// `u8` is `Takes<B>` for every `B`, so nothing says what `B` is: the `&mut` moves into the call.
trait Takes<B> {}
impl<T> Takes<T> for u8 {}
fn call<I: Takes<B>, B>(_: I, _: B) {}
fn f(s: &mut u8) {
    call(1u8, s);
    *s = 1; //~ ERROR use of moved value: `s`
}

fn main() {}
