// More associated types in scope than are looked at at once: the bounds of a far one are found when they are asked for (fearless_simd).
trait Base<S: All>: Copy { type Elem: Default; const LEN: usize; fn len(self) -> usize { Self::LEN } }
trait Int<S: All>: Base<S> { type Next: Int<S>; type Far: Int<S>; type Pair: Base<S, Elem = Self::Elem>; }
trait Elem: Default { type Far: Elem; type Native<S: All>: Int<S, Elem = Self, Far = <Self::Far as Elem>::Native<S>>; }
trait All: Copy {
    type A0: Int<Self, Elem = E0, Next = Self::A1, Far = Self::A23, Pair = Self::A0>;
    type A1: Int<Self, Elem = E1, Next = Self::A2, Far = Self::A24, Pair = Self::A1>;
    type A2: Int<Self, Elem = E2, Next = Self::A3, Far = Self::A25, Pair = Self::A2>;
    type A3: Int<Self, Elem = E3, Next = Self::A4, Far = Self::A26, Pair = Self::A3>;
    type A4: Int<Self, Elem = E4, Next = Self::A5, Far = Self::A27, Pair = Self::A4>;
    type A5: Int<Self, Elem = E5, Next = Self::A6, Far = Self::A28, Pair = Self::A5>;
    type A6: Int<Self, Elem = E6, Next = Self::A7, Far = Self::A29, Pair = Self::A6>;
    type A7: Int<Self, Elem = E7, Next = Self::A8, Far = Self::A30, Pair = Self::A7>;
    type A8: Int<Self, Elem = E8, Next = Self::A9, Far = Self::A31, Pair = Self::A8>;
    type A9: Int<Self, Elem = E9, Next = Self::A10, Far = Self::A32, Pair = Self::A9>;
    type A10: Int<Self, Elem = E10, Next = Self::A11, Far = Self::A33, Pair = Self::A10>;
    type A11: Int<Self, Elem = E11, Next = Self::A12, Far = Self::A34, Pair = Self::A11>;
    type A12: Int<Self, Elem = E12, Next = Self::A13, Far = Self::A35, Pair = Self::A12>;
    type A13: Int<Self, Elem = E13, Next = Self::A14, Far = Self::A36, Pair = Self::A13>;
    type A14: Int<Self, Elem = E14, Next = Self::A15, Far = Self::A37, Pair = Self::A14>;
    type A15: Int<Self, Elem = E15, Next = Self::A16, Far = Self::A38, Pair = Self::A15>;
    type A16: Int<Self, Elem = E16, Next = Self::A17, Far = Self::A39, Pair = Self::A16>;
    type A17: Int<Self, Elem = E17, Next = Self::A18, Far = Self::A40, Pair = Self::A17>;
    type A18: Int<Self, Elem = E18, Next = Self::A19, Far = Self::A41, Pair = Self::A18>;
    type A19: Int<Self, Elem = E19, Next = Self::A20, Far = Self::A42, Pair = Self::A19>;
    type A20: Int<Self, Elem = E20, Next = Self::A21, Far = Self::A43, Pair = Self::A20>;
    type A21: Int<Self, Elem = E21, Next = Self::A22, Far = Self::A44, Pair = Self::A21>;
    type A22: Int<Self, Elem = E22, Next = Self::A23, Far = Self::A45, Pair = Self::A22>;
    type A23: Int<Self, Elem = E23, Next = Self::A24, Far = Self::A46, Pair = Self::A23>;
    type A24: Int<Self, Elem = E24, Next = Self::A25, Far = Self::A47, Pair = Self::A24>;
    type A25: Int<Self, Elem = E25, Next = Self::A26, Far = Self::A0, Pair = Self::A25>;
    type A26: Int<Self, Elem = E26, Next = Self::A27, Far = Self::A1, Pair = Self::A26>;
    type A27: Int<Self, Elem = E27, Next = Self::A28, Far = Self::A2, Pair = Self::A27>;
    type A28: Int<Self, Elem = E28, Next = Self::A29, Far = Self::A3, Pair = Self::A28>;
    type A29: Int<Self, Elem = E29, Next = Self::A30, Far = Self::A4, Pair = Self::A29>;
    type A30: Int<Self, Elem = E30, Next = Self::A31, Far = Self::A5, Pair = Self::A30>;
    type A31: Int<Self, Elem = E31, Next = Self::A32, Far = Self::A6, Pair = Self::A31>;
    type A32: Int<Self, Elem = E32, Next = Self::A33, Far = Self::A7, Pair = Self::A32>;
    type A33: Int<Self, Elem = E33, Next = Self::A34, Far = Self::A8, Pair = Self::A33>;
    type A34: Int<Self, Elem = E34, Next = Self::A35, Far = Self::A9, Pair = Self::A34>;
    type A35: Int<Self, Elem = E35, Next = Self::A36, Far = Self::A10, Pair = Self::A35>;
    type A36: Int<Self, Elem = E36, Next = Self::A37, Far = Self::A11, Pair = Self::A36>;
    type A37: Int<Self, Elem = E37, Next = Self::A38, Far = Self::A12, Pair = Self::A37>;
    type A38: Int<Self, Elem = E38, Next = Self::A39, Far = Self::A13, Pair = Self::A38>;
    type A39: Int<Self, Elem = E39, Next = Self::A40, Far = Self::A14, Pair = Self::A39>;
    type A40: Int<Self, Elem = E40, Next = Self::A41, Far = Self::A15, Pair = Self::A40>;
    type A41: Int<Self, Elem = E41, Next = Self::A42, Far = Self::A16, Pair = Self::A41>;
    type A42: Int<Self, Elem = E42, Next = Self::A43, Far = Self::A17, Pair = Self::A42>;
    type A43: Int<Self, Elem = E43, Next = Self::A44, Far = Self::A18, Pair = Self::A43>;
    type A44: Int<Self, Elem = E44, Next = Self::A45, Far = Self::A19, Pair = Self::A44>;
    type A45: Int<Self, Elem = E45, Next = Self::A46, Far = Self::A20, Pair = Self::A45>;
    type A46: Int<Self, Elem = E46, Next = Self::A47, Far = Self::A21, Pair = Self::A46>;
    type A47: Int<Self, Elem = E47, Next = Self::A0, Far = Self::A22, Pair = Self::A47>;
}
macro_rules! elems { ($($e:ident $a:ident $f:ident,)*) => { $(
    #[derive(Default)] struct $e;
    impl Elem for $e { type Far = $f; type Native<S: All> = S::$a; }
)* } }
elems! { E0 A0 E23, E1 A1 E24, E2 A2 E25, E3 A3 E26, E4 A4 E27, E5 A5 E28, E6 A6 E29, E7 A7 E30, E8 A8 E31, E9 A9 E32, E10 A10 E33, E11 A11 E34, E12 A12 E35, E13 A13 E36, E14 A14 E37, E15 A15 E38, E16 A16 E39, E17 A17 E40, E18 A18 E41, E19 A19 E42, E20 A20 E43, E21 A21 E44, E22 A22 E45, E23 A23 E46, E24 A24 E47, E25 A25 E0, E26 A26 E1, E27 A27 E2, E28 A28 E3, E29 A29 E4, E30 A30 E5, E31 A31 E6, E32 A32 E7, E33 A33 E8, E34 A34 E9, E35 A35 E10, E36 A36 E11, E37 A37 E12, E38 A38 E13, E39 A39 E14, E40 A40 E15, E41 A41 E16, E42 A42 E17, E43 A43 E18, E44 A44 E19, E45 A45 E20, E46 A46 E21, E47 A47 E22, }
#[derive(Clone, Copy)] struct V<const N: usize>;
#[derive(Clone, Copy)] struct M;
macro_rules! values { ($($e:ident $a:ident $n:literal $m:literal $f:literal,)*) => {
    $( impl Base<M> for V<$n> { type Elem = $e; const LEN: usize = $n; } impl Int<M> for V<$n> { type Next = V<$m>; type Far = V<$f>; type Pair = Self; } )*
    impl All for M { $( type $a = V<$n>; )* }
} }
values! { E0 A0 0 1 23, E1 A1 1 2 24, E2 A2 2 3 25, E3 A3 3 4 26, E4 A4 4 5 27, E5 A5 5 6 28, E6 A6 6 7 29, E7 A7 7 8 30, E8 A8 8 9 31, E9 A9 9 10 32, E10 A10 10 11 33, E11 A11 11 12 34, E12 A12 12 13 35, E13 A13 13 14 36, E14 A14 14 15 37, E15 A15 15 16 38, E16 A16 16 17 39, E17 A17 17 18 40, E18 A18 18 19 41, E19 A19 19 20 42, E20 A20 20 21 43, E21 A21 21 22 44, E22 A22 22 23 45, E23 A23 23 24 46, E24 A24 24 25 47, E25 A25 25 26 0, E26 A26 26 27 1, E27 A27 27 28 2, E28 A28 28 29 3, E29 A29 29 30 4, E30 A30 30 31 5, E31 A31 31 32 6, E32 A32 32 33 7, E33 A33 33 34 8, E34 A34 34 35 9, E35 A35 35 36 10, E36 A36 36 37 11, E37 A37 37 38 12, E38 A38 38 39 13, E39 A39 39 40 14, E40 A40 40 41 15, E41 A41 41 42 16, E42 A42 42 43 17, E43 A43 43 44 18, E44 A44 44 45 19, E45 A45 45 46 20, E46 A46 46 47 21, E47 A47 47 0 22, }
fn len<S: All, T: Elem>() -> usize { T::Native::<S>::LEN }
fn far<S: All>(a: S::A47, b: S::A30) -> usize { a.len() + b.len() }
fn main() { println!("{} {} {}", len::<M, E3>(), len::<M, E44>(), far::<M>(V, V)); }
