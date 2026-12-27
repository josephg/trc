trait T { type A; } struct B; impl T for B where <B as T>::A: T { type A = (); } struct F { f: <B as T>::A } fn main() {}
// About 0.02 s. It took 1.4 to 5 s when the search for the reason came back to the same question 20,000 times.
