struct H<I>(I); fn range<'a, K>(tx: &'a str, _k: K) -> impl Iterator<Item = u8> + 'a { tx.bytes() } fn keep<'a, K: Copy + 'a>(tx: &'a str, k: K) -> impl Iterator<Item = K> + 'a { tx.bytes().map(move |_| k) } fn plain<'a, K>(tx: &'a str, _k: K) -> impl Iterator<Item = u8> + use<'a, K> { tx.bytes() } fn held<'a, K>(tx: &'a str, _k: K) -> H<impl Iterator<Item = u8> + 'a> { H(tx.bytes()) } fn stat<K: Copy>(k: K) -> impl Iterator<Item = u8> + 'static { std::iter::empty() }
fn a() { let mut lo = vec![0u8]; let mut it = range("ab", &lo); lo.clear(); it.next(); }
fn f() { let mut lo = vec![0u8]; let mut it = held("ab", &lo); lo.clear(); it.0.next(); }
fn g() { let mut lo = vec![0u8]; let mut it = Some(range("ab", &lo)); lo.clear(); it.as_mut().unwrap().next(); }
fn h() { let mut lo = vec![0u8]; let mut it = stat(&lo); lo.clear(); it.next(); }
fn i() { let mut lo = vec![0u8]; let mut it = range("ab", &lo); it.next(); lo.clear(); }
fn main() {}
