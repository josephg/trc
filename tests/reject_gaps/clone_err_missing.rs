// rustc: error[E0046]: not all trait items implemented, missing: `clone`
struct D; impl Clone for D { }
