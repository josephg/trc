// rustc: error[E0277]: the trait bound `D: Clone` is not satisfied
struct D(u8); impl Copy for D {}
