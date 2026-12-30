use std::error::Error;
trait Tv: Clone + Send + Sync + 'static { type Value: Send + Sync + Clone + 'static; fn go(&self, s: &str) -> String; }
impl<F, T, E> Tv for F where F: Fn(&str) -> Result<T, E> + Clone + Send + Sync + 'static, E: Into<Box<dyn Error + Send + Sync + 'static>>, T: Send + Sync + Clone + 'static, { type Value = T; fn go(&self, s: &str) -> String { match (self)(s) { Ok(_) => "ok".into(), Err(e) => { let e: Box<dyn Error + Send + Sync> = e.into(); e.to_string() } } } }
struct Vp(Box<dyn Fn(&str) -> String>); impl<P> From<P> for Vp where P: Tv + Send + Sync + 'static, P::Value: Send + Sync + Clone + 'static { fn from(p: P) -> Self { Vp(Box::new(move |s| p.go(s))) } }
enum Re<T> { V(T), R } impl<T> From<Option<T>> for Re<T> { fn from(o: Option<T>) -> Self { match o { Some(v) => Re::V(v), None => Re::R } } }
trait IntoRe<T> { fn into_re(self) -> Re<T>; } impl<I> IntoRe<Vp> for I where I: Into<Vp> { fn into_re(self) -> Re<Vp> { Re::V(self.into()) } } impl IntoRe<Vp> for Option<Vp> { fn into_re(self) -> Re<Vp> { self.into() } }
struct Arg; impl Arg { fn value_parser(self, p: impl IntoRe<Vp>) -> String { match p.into_re() { Re::V(v) => (v.0)("a=1") + &(v.0)("b=x") + &(v.0)("b"), Re::R => String::new() } } }
fn kv<T, U>(s: &str) -> Result<(T, U), Box<dyn Error + Send + Sync + 'static>> where T: std::str::FromStr, T::Err: Error + Send + Sync + 'static, U: std::str::FromStr, U::Err: Error + Send + Sync + 'static, {
    let pos = s.find('=').ok_or_else(|| format!("no `=` in `{s}`"))?; Ok((s[..pos].parse()?, s[pos + 1..].parse()?)) }
fn main() { println!("{}", Arg.value_parser({ let r = kv::<String, i32>; r })); println!("{}", Arg.value_parser(kv::<String, i32>)); }
