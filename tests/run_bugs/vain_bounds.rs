// Bounds that never hold are allowed where they name a lifetime or a parameter: nobody can call such a fn.
#![allow(dead_code, trivial_bounds)]
trait Foo { type Bar; fn foo(&self); }
fn a<'a>(s: &'a mut ()) where &'a mut (): Clone { let _ = <&mut () as Clone>::clone(&s); }
fn b<'a>(s: &'a mut ()) where &'a mut (): Foo { s.foo(); let _x: <&'a mut () as Foo>::Bar; }
fn c<'a, T: 'a>() where &'a T: Copy, W<'a>: Foo, <W<'a> as Foo>::Bar: Make<T> { <W<'a> as Foo>::Bar::make(); }
struct W<'a>(&'a i32);
trait Make<T> { fn make() -> Self; }

trait Broken { type Assoc; fn broken(&self) where Self::Assoc: Foo; fn fine(&self) -> i32 { 7 } }
impl<T> Broken for T { type Assoc = (); fn broken(&self) where Self::Assoc: Foo { let _x: <Self::Assoc as Foo>::Bar; } }

// In a vtable such a fn has no slot that anyone can use.
struct X;
trait Ords<T> { fn foo(&self) where (T, Option<T>): Ord {} fn bar(&self, x: &Option<T>) -> bool where Option<T>: Ord { *x < *x } fn baz(&self) -> i32 { 3 } }
impl Ords<X> for () {}
impl Ords<i32> for u8 { fn baz(&self) -> i32 { *self as i32 } }

// `Self: Sized` for what never is.
trait Widget<E> { fn boxed<'w>(self) -> Box<dyn WidgetDyn<E> + 'w> where Self: Sized + 'w; fn id(&self) -> i32 { 5 } }
trait WidgetDyn<E> { fn n(&self) -> i32 { 1 } }
impl<T, E> WidgetDyn<E> for T where T: Widget<E> {}
impl<E> Widget<E> for dyn WidgetDyn<E> + '_ { fn boxed<'w>(self) -> Box<dyn WidgetDyn<E> + 'w> where Self: Sized + 'w { Box::new(self) } }
trait Test { type My; fn func() -> Option<Self> where Self: Sized; }
impl<T> dyn Test<My = T> where Self: Sized { fn other() -> Option<Self> { match Self::func() { Some(me) => Some(me), None => None } } }
trait Stuff { fn stuff() -> Self; }
impl<T> Stuff for dyn Test<My = T> where Self: Sized { fn stuff() -> Self { todo!() } }
struct S;
impl Widget<u8> for S { fn boxed<'w>(self) -> Box<dyn WidgetDyn<u8> + 'w> where Self: 'w { Box::new(self) } }

fn main() {
    let m: &dyn Broken<Assoc = ()> = &(); println!("{}", m.fine());
    let o = &() as &dyn Ords<X>; println!("{}", o.baz());
    let o = &9u8 as &dyn Ords<i32>; o.foo(); println!("{} {}", o.baz(), o.bar(&Some(1)));
    let b = S.boxed(); println!("{} {}", b.n(), b.id());
}
