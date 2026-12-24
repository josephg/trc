// Attributes reach also in what macros make of what macros have made.
#![deny(unused_variables, non_snake_case)]
struct Row<A, B, C>(A, B, C);
macro_rules! getters {
    (@at [$($before:ident)*] [$now:ident $($after:ident)*]) => {
        impl Row<u8, u8, u8> {
            #[allow(non_snake_case)]
            fn $now(&self) -> u8 {
                #[allow(unused_variables)]
                #[allow(non_snake_case)]
                let ($($before,)* $now, ..) = (self.0, self.1, self.2);
                $now
            }
        }
        getters!(@at [$($before)* $now] [$($after)*]);
    };
    (@at [$($before:ident)*] []) => {};
    ($($name:ident)*) => { getters!(@at [] [$($name)*]); };
}
getters! { First Second Third }
fn main() { let r = Row(1, 2, 3); println!("{} {} {}", r.First(), r.Second(), r.Third()); }
