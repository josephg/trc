//! Destructuring assignment: `(a, s.b[i], _) = e`. As rustc has it: the value is taken apart into fresh variables, as
//! by a `let`; then these are assigned one by one, each place being evaluated just before.

