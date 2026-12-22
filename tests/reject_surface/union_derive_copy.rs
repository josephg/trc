use core::mem::ManuallyDrop; struct D; #[derive(Clone, Copy)] union U { a: ManuallyDrop<D> } fn main() {}
