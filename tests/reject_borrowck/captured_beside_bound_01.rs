// E0502
struct H<I>(I); fn range<'a, K>(tx: &'a str, _k: K) -> impl Iterator<Item = u8> + 'a { tx.bytes() } fn keep<'a, K: Copy + 'a>(tx: &'a str, k: K) -> impl Iterator<Item = K> + 'a { tx.bytes().map(move |_| k) } fn plain<'a, K>(tx: &'a str, _k: K) -> impl Iterator<Item = u8> + use<'a, K> { tx.bytes() } fn held<'a, K>(tx: &'a str, _k: K) -> H<impl Iterator<Item = u8> + 'a> { H(tx.bytes()) } fn stat<K: Copy>(k: K) -> impl Iterator<Item = u8> + 'static { std::iter::empty() }
fn b() { let mut lo = vec![0u8]; let mut it = keep("ab", &lo); let x = it.next(); lo.clear(); drop(x); } //~ ERROR
fn main() {}
