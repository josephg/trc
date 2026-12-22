// Auto trait of a type that grows without end; its name would be as long as 2^256.
// rustc: -Zcrate-attr=recursion_limit="14"
struct R<T: 'static>(Option<&'static R<(T, T)>>, T); fn s<T: Send>() {} fn main() { s::<R<i32>>(); }