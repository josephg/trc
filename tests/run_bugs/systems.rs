// Closures as systems (bevy_ecs). Which impl is meant follows only from all bounds of one together, some of them of
// impls below it: the type of a result that is used at once, and which of two traits has the method `run_if`.
use std::marker::PhantomData;
trait Input: Sized {
    type Param<'i>: Input;
}
impl Input for () {
    type Param<'i> = ();
}
struct On<'w>(&'w u8);
impl Input for On<'_> {
    type Param<'i> = On<'i>;
}
trait FromInput<I: Input>: Input {}
impl<I: Input> FromInput<I> for I {}

trait Param {
    type Item<'w>: Param;
}
struct Res<'w>(&'w u8);
impl Param for Res<'_> {
    type Item<'w> = Res<'w>;
}

trait ParamFunction<Marker>: 'static {
    type In: Input;
    type Out;
    fn kind(&self) -> &'static str;
}
struct HasInput;
macro_rules! functions {
    ($name:literal $($p:ident)*) => {
        impl<Out: 'static, F: 'static, $($p: Param),*> ParamFunction<fn($($p,)*) -> Out> for F
        where
            for<'a> &'a mut F: FnMut($($p),*) -> Out + FnMut($($p::Item<'_>),*) -> Out,
        {
            type In = ();
            type Out = Out;
            fn kind(&self) -> &'static str {
                concat!($name, " parameters")
            }
        }
        impl<In: Input + 'static, Out: 'static, F: 'static, $($p: Param),*>
            ParamFunction<(HasInput, fn(In, $($p,)*) -> Out)> for F
        where
            for<'a> &'a mut F: FnMut(In, $($p),*) -> Out + FnMut(In::Param<'_>, $($p::Item<'_>),*) -> Out,
        {
            type In = In;
            type Out = Out;
            fn kind(&self) -> &'static str {
                concat!($name, " parameters and input")
            }
        }
    };
}
functions!("no");
functions!("1" A);
functions!("2" A B);

trait System {
    type In: Input;
    type Out;
    fn run(&mut self) -> Result<Self::Out, &'static str>;
}
struct FunctionSystem<M, In, Out, F> {
    f: F,
    of: PhantomData<(M, In, Out)>,
}
impl<M, In: Input, Out, F: ParamFunction<M, In: FromInput<In>, Out: Into<Out>>> System
    for FunctionSystem<M, In, Out, F>
{
    type In = In;
    type Out = Out;
    fn run(&mut self) -> Result<Out, &'static str> {
        Err(self.f.kind())
    }
}
trait IntoSystem<In: Input, Out, M>: Sized {
    type System: System<In = In, Out = Out>;
    fn into_system(self) -> Self::System;
}
impl<S: System> IntoSystem<S::In, S::Out, ()> for S {
    type System = S;
    fn into_system(self) -> S {
        self
    }
}
struct IsFunction;
trait Same<T>: Into<T> {}
impl<T> Same<T> for T {}
impl<M, In: Input, Out, F> IntoSystem<In, Out, (IsFunction, M)> for F
where
    F: ParamFunction<M, In: FromInput<In>, Out: Same<Out>>,
{
    type System = FunctionSystem<M, In, Out, F>;
    fn into_system(self) -> Self::System {
        FunctionSystem { f: self, of: PhantomData }
    }
}

trait Observer<M>: IntoSystem<On<'static>, (), M> {
    fn run_if(self, condition: bool) -> String {
        format!("observer {condition}: {}", self.into_system().run().unwrap_err())
    }
}
impl<M, F: IntoSystem<On<'static>, (), M>> Observer<M> for F {}
trait Scheduled<M>: IntoSystem<(), (), M> {
    fn run_if(self, condition: bool) -> String {
        format!("scheduled {condition}: {}", self.into_system().run().unwrap_err())
    }
}
impl<M, F: IntoSystem<(), (), M>> Scheduled<M> for F {}

fn main() {
    let mut reader = IntoSystem::into_system(|x: Res| -> Option<u8> { Some(*x.0) });
    match reader.run() {
        Ok(x) => println!("{}", x.is_some()),
        Err(kind) => println!("{kind}"),
    }
    println!("{}", (|_: On, _: Res| ()).run_if(true));
    println!("{}", (|_: Res, _: Res| ()).run_if(false));
}
