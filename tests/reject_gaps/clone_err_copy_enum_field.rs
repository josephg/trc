// rustc: error[E0204]: the trait `Copy` cannot be implemented for this type
struct N; enum D { A, B(u8, N) } impl Copy for D {} impl Clone for D { fn clone(&self) -> D { loop {} } }
