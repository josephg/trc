// rustc: error: `let` bindings require top-level or-patterns in parentheses
fn main() { let 1 | 2 = 1 else { return }; }
