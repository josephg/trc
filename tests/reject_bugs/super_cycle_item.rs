trait Is { type T; } impl<U> Is for U { type T = U; } trait Super: Super { type U: Is<T = Self::V>; } fn main() {}
