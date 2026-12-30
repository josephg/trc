//! The operators of the miniature `core`.

pub mod drop {
    #[lang = "drop"]
    pub trait Drop {
        fn drop(&mut self);
    }
}
pub mod deref {
    use crate::marker::PointeeSized;
    #[lang = "deref"]
    pub trait Deref: PointeeSized {
        #[lang = "deref_target"]
        type Target: PointeeSized;
        fn deref(&self) -> &Self::Target;
    }
    #[lang = "deref_mut"]
    pub trait DerefMut: Deref + PointeeSized {
        fn deref_mut(&mut self) -> &mut Self::Target;
    }
    impl<T: PointeeSized> Deref for &T {
        type Target = T;
        fn deref(&self) -> &T {
            *self
        }
    }
    impl<T: PointeeSized> Deref for &mut T {
        type Target = T;
        fn deref(&self) -> &T {
            *self
        }
    }
    impl<T: PointeeSized> DerefMut for &mut T {
        fn deref_mut(&mut self) -> &mut T {
            *self
        }
    }
    #[lang = "receiver"]
    pub trait Receiver: PointeeSized {
        #[lang = "receiver_target"]
        type Target: PointeeSized;
    }
    impl<P: PointeeSized + Deref<Target = T>, T: PointeeSized> Receiver for P {
        type Target = T;
    }
}
pub mod index {
    use crate::marker::{PointeeSized, Sized};
    #[lang = "index"]
    pub trait Index<Idx: PointeeSized>: PointeeSized {
        type Output: PointeeSized;
        fn index(&self, index: Idx) -> &Self::Output
        where
            Idx: Sized;
    }
    impl<T, const N: usize> Index<usize> for [T; N] {
        type Output = T;
        fn index(&self, at: usize) -> &T {
            &self[at]
        }
    }
    #[lang = "index_mut"]
    pub trait IndexMut<Idx: PointeeSized>: Index<Idx> + PointeeSized {
        fn index_mut(&mut self, index: Idx) -> &mut Self::Output
        where
            Idx: Sized;
    }
}
pub mod function {
    use crate::marker::{Sized, Tuple};
    #[lang = "fn_once"]
    #[rustc_paren_sugar]
    #[fundamental]
    pub trait FnOnce<Args: Tuple> {
        #[lang = "fn_once_output"]
        type Output;
        extern "rust-call" fn call_once(self, args: Args) -> Self::Output
        where
            Self: Sized;
    }
    #[lang = "fn_mut"]
    #[rustc_paren_sugar]
    #[fundamental]
    pub trait FnMut<Args: Tuple>: FnOnce<Args> {
        extern "rust-call" fn call_mut(&mut self, args: Args) -> Self::Output;
    }
    #[lang = "fn"]
    #[rustc_paren_sugar]
    #[fundamental]
    pub trait Fn<Args: Tuple>: FnMut<Args> {
        extern "rust-call" fn call(&self, args: Args) -> Self::Output;
    }
}

macro_rules! operators {
    ($($lang:literal $tr:ident $f:ident, $lang_assign:literal $assign:ident $g:ident: $($ty:ty)*;)*) => { $(
        #[lang = $lang]
        pub trait $tr<Rhs = Self> { type Output; fn $f(self, rhs: Rhs) -> Self::Output; }
        #[lang = $lang_assign]
        pub trait $assign<Rhs = Self> { fn $g(&mut self, rhs: Rhs); }
        $(
            impl $tr for $ty { type Output = $ty; fn $f(self, rhs: $ty) -> $ty { self } }
            impl $assign for $ty { fn $g(&mut self, rhs: $ty) {} }
        )*
    )* };
}
pub mod arith {
    #[lang = "neg"]
    pub trait Neg {
        type Output;
        fn neg(self) -> Self::Output;
    }
    impl Neg for i32 {
        type Output = i32;
        fn neg(self) -> i32 {
            self
        }
    }
    operators! {
        "add" Add add, "add_assign" AddAssign add_assign: u8 i32 u32 u64 usize f64;
        "sub" Sub sub, "sub_assign" SubAssign sub_assign: u8 i32 u32 u64 usize f64;
        "mul" Mul mul, "mul_assign" MulAssign mul_assign: u8 i32 u32 u64 usize f64;
        "div" Div div, "div_assign" DivAssign div_assign: u8 i32 u32 u64 usize f64;
        "rem" Rem rem, "rem_assign" RemAssign rem_assign: u8 i32 u32 u64 usize f64;
    }
}
pub mod bit {
    #[lang = "not"]
    pub trait Not {
        type Output;
        fn not(self) -> Self::Output;
    }
    impl Not for bool {
        type Output = bool;
        fn not(self) -> bool {
            self
        }
    }
    operators! {
        "bitand" BitAnd bitand, "bitand_assign" BitAndAssign bitand_assign: bool i32 u32 usize;
        "bitor" BitOr bitor, "bitor_assign" BitOrAssign bitor_assign: bool i32 u32 usize;
        "bitxor" BitXor bitxor, "bitxor_assign" BitXorAssign bitxor_assign: bool i32 u32 usize;
        "shl" Shl shl, "shl_assign" ShlAssign shl_assign: i32 u32 usize;
        "shr" Shr shr, "shr_assign" ShrAssign shr_assign: i32 u32 usize;
    }
}
pub mod try_trait {
    use crate::ops::control_flow::ControlFlow;
    use crate::{convert::From, marker::Sized, option::Option, result::Result};
    #[lang = "Try"]
    pub trait Try: FromResidual<Self::Residual> {
        type Output;
        type Residual;
        #[lang = "from_output"]
        fn from_output(output: Self::Output) -> Self;
        #[lang = "branch"]
        fn branch(self) -> ControlFlow<Self::Residual, Self::Output>;
    }
    pub trait FromResidual<R>: Sized {
        #[lang = "from_residual"]
        fn from_residual(residual: R) -> Self;
    }
    pub trait Residual<O>: Sized {
        type TryType: Try<Output = O, Residual = Self>;
    }
    pub enum Never {}
    impl<T> Try for Option<T> {
        type Output = T;
        type Residual = Option<Never>;
        fn from_output(output: T) -> Self {
            Option::Some(output)
        }
        fn branch(self) -> ControlFlow<Option<Never>, T> {
            match self {
                Option::Some(x) => ControlFlow::Continue(x),
                Option::None => ControlFlow::Break(Option::None),
            }
        }
    }
    impl<T> FromResidual<Option<Never>> for Option<T> {
        fn from_residual(residual: Option<Never>) -> Self {
            Option::None
        }
    }
    impl<T> Residual<T> for Option<Never> {
        type TryType = Option<T>;
    }
    impl<T, E> Try for Result<T, E> {
        type Output = T;
        type Residual = Result<Never, E>;
        fn from_output(output: T) -> Self {
            Result::Ok(output)
        }
        fn branch(self) -> ControlFlow<Result<Never, E>, T> {
            match self {
                Result::Ok(x) => ControlFlow::Continue(x),
                Result::Err(e) => ControlFlow::Break(Result::Err(e)),
            }
        }
    }
    impl<T, E> Residual<T> for Result<Never, E> {
        type TryType = Result<T, E>;
    }
    impl<T, E, F: From<E>> FromResidual<Result<Never, E>> for Result<T, F> {
        fn from_residual(residual: Result<Never, E>) -> Self {
            match residual {
                Result::Err(e) => Result::Err(From::from(e)),
                Result::Ok(x) => match x {},
            }
        }
    }
}
pub mod control_flow {
    pub enum ControlFlow<B, C = ()> {
        #[lang = "Continue"]
        Continue(C),
        #[lang = "Break"]
        Break(B),
    }
}
pub mod unsize {
    use crate::marker::{PointeeSized, Unsize};
    #[lang = "coerce_unsized"]
    pub trait CoerceUnsized<T: PointeeSized> {}
    impl<'a, 'b: 'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<&'a U> for &'b T {}
    impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<&'a mut U> for &'a mut T {}
    #[lang = "dispatch_from_dyn"]
    pub trait DispatchFromDyn<T> {}
    impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> DispatchFromDyn<&'a U> for &'a T {}
    impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> DispatchFromDyn<&'a mut U> for &'a mut T {}
}
pub mod range {
    #[lang = "RangeFull"]
    pub struct RangeFull;
    #[lang = "Range"]
    pub struct Range<Idx> {
        pub start: Idx,
        pub end: Idx,
    }
    #[lang = "RangeFrom"]
    pub struct RangeFrom<Idx> {
        pub start: Idx,
    }
    #[lang = "RangeTo"]
    pub struct RangeTo<Idx> {
        pub end: Idx,
    }
    #[lang = "RangeInclusive"]
    pub struct RangeInclusive<Idx> {
        start: Idx,
        end: Idx,
        exhausted: bool,
    }
    impl<Idx> RangeInclusive<Idx> {
        #[lang = "range_inclusive_new"]
        pub fn new(start: Idx, end: Idx) -> Self {
            RangeInclusive { start, end, exhausted: false }
        }
    }
    #[lang = "RangeToInclusive"]
    pub struct RangeToInclusive<Idx> {
        pub end: Idx,
    }
}
pub mod async_function {
    use crate::future::future::Future;
    use crate::marker::Tuple;
    pub trait AsyncFn<Args: Tuple>: AsyncFnMut<Args> {
        fn async_call(&self, args: Args) -> Self::CallRefFuture<'_>;
    }
    pub trait AsyncFnMut<Args: Tuple>: AsyncFnOnce<Args> {
        type CallRefFuture<'a>: Future<Output = Self::Output>
        where
            Self: 'a;
        fn async_call_mut(&mut self, args: Args) -> Self::CallRefFuture<'_>;
    }
    pub trait AsyncFnOnce<Args: Tuple> {
        type CallOnceFuture: Future<Output = Self::Output>;
        type Output;
        fn async_call_once(self, args: Args) -> Self::CallOnceFuture;
    }
}
pub mod coroutine {
    pub enum CoroutineState<Y, R> {
        Yielded(Y),
        Complete(R),
    }
}
