struct S; const C: S = S; struct D(S); fn main() { let _a = [(1, C); 3]; }
