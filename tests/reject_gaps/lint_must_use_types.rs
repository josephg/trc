#![deny(unused_must_use)]
#[must_use] trait Look {}
impl Look for u8 {}
trait Other {}
impl Other for u8 {}
fn a() -> impl Other + Look { 1u8 }
fn b() -> Box<dyn Look> { Box::new(1u8) }
fn c() -> Box<dyn Other> { Box::new(1u8) }
fn d() -> impl DoubleEndedIterator<Item = u8> { 0..3u8 }
async fn e() {}
fn f() -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> { Box::pin(e()) }
trait Has { type Out; }
impl Has for u8 { type Out = std::future::Ready<()>; }
fn g() -> impl Has<Out: std::future::Future> { 1u8 }
fn main() {
    a(); //~ ERROR unused implementer of `Look` that must be used
    b(); //~ ERROR unused boxed `Look` trait object that must be used
    c();
    g();
    d(); //~ ERROR unused implementer of `Iterator` that must be used
    e(); //~ ERROR unused implementer of `Future` that must be used
    f(); //~ ERROR unused pinned boxed `Future` trait object that must be used
    || 1; //~ ERROR unused closure that must be used
    (1, [|| 1; 2]); //~ ERROR unused array of closures in tuple element 1 that must be used
}
