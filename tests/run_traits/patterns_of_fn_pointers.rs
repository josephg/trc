// The type of a pattern may differ from that of the value in the lifetimes of a `for`.
struct Inv<'a>(&'a mut &'a ());
enum Foo<T> { Bar, Var(T) }
type Sup = Foo<for<'a> fn(Inv<'a>, Inv<'a>)>;
fn foo(x: Foo<for<'a, 'b> fn(Inv<'a>, Inv<'b>)>) { match x { Sup::Bar => println!("bar"), Sup::Var(_f) => println!("var") } }
fn nested(x: Foo<Foo<for<'a, 'b> fn(Inv<'a>, Inv<'b>)>>) { match x { Foo::Bar => {} Foo::Var(Sup::Bar) => println!("nb"), Foo::Var(Sup::Var(_)) => println!("nv") } }
fn f(_: Inv, _: Inv) {}
fn main() { foo(Foo::Bar); foo(Foo::Var(f)); nested(Foo::Var(Foo::Var(f))); nested(Foo::Var(Foo::Bar)); }
