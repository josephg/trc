//~ error: `Rc<i32>` cannot be sent
trait C { fn m(&self) -> impl Clone + Send; } struct W<T>(T); impl<S: C + Send> C for W<S> { fn m(&self) -> impl Clone { std::rc::Rc::new(1) } } fn main() {}
