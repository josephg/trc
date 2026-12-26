use std::{any::Any as StdAny, rc::Rc, sync::Arc};
pub struct Wrong<O> {
    pub object: O,
}
pub trait Any: StdAny {
    fn as_any(&self) -> &dyn StdAny;
    fn into_any(self: Box<Self>) -> Box<dyn StdAny>;
    fn name(&self) -> &'static str;
}
impl<T> Any for T
where
    T: StdAny,
{
    fn as_any(&self) -> &dyn StdAny {
        self
    }
    fn into_any(self: Box<Self>) -> Box<dyn StdAny> {
        self
    }
    fn name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}
pub fn mismatch<T: Any + ?Sized, O: Any + ?Sized>(o: &O) -> &'static str {
    o.name()
}
pub trait Downcast<T>: Any
where
    T: Any,
{
    fn is_type(&self) -> bool {
        self.type_id() == std::any::TypeId::of::<T>()
    }
    fn downcast_ref(&self) -> Result<&T, &'static str> {
        if self.is_type() {
            Ok(self.as_any().downcast_ref().unwrap())
        } else {
            Err(mismatch::<T, Self>(self))
        }
    }
    fn downcast(self: Box<Self>) -> Result<Box<T>, Wrong<Box<Self>>> {
        if self.is_type() {
            Ok(self.into_any().downcast().unwrap())
        } else {
            let _m = mismatch::<T, Self>(&*self);
            Err(Wrong { object: self })
        }
    }
}
macro_rules! methods { (@items) => {
        pub fn is<_T>(&self) -> bool where _T: $crate::Any, Self: $crate::Downcast<_T> { $crate::Downcast::<_T>::is_type(self) }
        pub fn downcast_ref<_T>(&self) -> ::std::result::Result<&_T, &'static str> where _T: $crate::Any, Self: $crate::Downcast<_T> { $crate::Downcast::<_T>::downcast_ref(self) }
        pub fn downcast<_T>(self: Box<Self>) -> ::std::result::Result<Box<_T>, $crate::Wrong<Box<Self>>> where _T: $crate::Any, Self: $crate::Downcast<_T> { $crate::Downcast::<_T>::downcast(self) }
    };
    ($base:ty) => { impl $base { $crate::methods!(@items); } }; }
macro_rules! downcast {
    ($base:ty) => {
        impl<_T> $crate::Downcast<_T> for $base where _T: $crate::Any {}
        methods!($base);
    };
}
pub(crate) use methods;
pub trait AnyExpectations: Any + Send + Sync {}
downcast!(dyn AnyExpectations);
struct E(u32);
impl AnyExpectations for E {}
fn main() {
    let b: Box<dyn AnyExpectations> = Box::new(E(4));
    println!("{} {}", b.is::<E>(), b.downcast_ref::<E>().map_or(0, |e| e.0));
    println!("{}", b.downcast::<E>().map_or(0, |e| e.0));
    let _: (Option<Rc<u8>>, Option<Arc<u8>>) = (None, None);
}
