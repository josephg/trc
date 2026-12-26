trait Yo<'a>: 'static { type Out: 'a; }
trait Name { fn name(&self) -> String; }
impl Name for &str { fn name(&self) -> String { format!("str {self}") } }
struct Any;
impl<'a> Yo<'a> for Any { type Out = Box<dyn Name + 'a>; }
struct Sh<Y>(String, std::marker::PhantomData<Y>);
struct K(String);
impl K { fn mp<Y: for<'a> Yo<'a>>(&self, f: for<'a> fn(&'a str, &'a ()) -> <Y as Yo<'a>>::Out, show: for<'a> fn(<Y as Yo<'a>>::Out) -> String) -> Sh<Y> { loop {} } }
fn a(k: &K) -> Sh<Any> { k.mp(|s, _| Box::new(s), |x| x.name()) }
fn b(k: &K) -> Sh<Any> { k.mp(|s, _| { if s.len() > 9 { return Box::new("long"); } Box::new(s) }, |x| x.name()) }
fn c(k: &K) -> Sh<Any> { k.mp(|s, _| { if s.len() > 9 { return Box::new("long"); } loop {} }, |x| x.name()) }
fn d(k: &K) -> Sh<Any> { k.mp::<Any>(|s, _| Box::new(s), |x| x.name()) }
fn e(k: &K) -> Sh<Any> { k.mp(|s, _| { let b: Box<dyn Name + '_> = Box::new(s); b }, |x| x.name()) }
fn f(k: &K) -> Sh<Any> { k.mp(|s, _| Box::new("a"), |x| x.name()) }
fn main() {}
