// `pub const` in a block, with `<<` in its value, made by a macro.
macro_rules! unique { ($ty:ty, $($name:ident,)+) => { #[cfg(not(off))] pub const ALL: &[$ty] = &[$($name),+]; unique!(@one; $ty; 0; $($name,)+); };
 (@one; $_ty:ty; $_idx:expr;) => {}; (@one; $ty:ty; $shift:expr; $name:ident, $($tail:tt)*) => { pub const $name: $ty = 1 << $shift; const _: () = assert!($name != (1 << (<$ty>::BITS - 1))); unique!(@one; $ty; $shift + 1; $($tail)*); }; }
fn main() { unique! { u32, V0, V1, V2, } assert_eq!(V2, 4); assert_eq!(ALL, [V0, V1, V2]); println!("{}", V1); }
