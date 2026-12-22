// rustc: error[E0277]: the trait bound `W<N>: Copy` is not satisfied
#[derive(Clone)] struct N; #[derive(Clone)] struct W<T>(T); impl<T: Copy> Copy for W<T> {} fn cp<T: Copy>(x: T) -> (T, T) { (x, x) } fn main() { cp(W(N)); }
