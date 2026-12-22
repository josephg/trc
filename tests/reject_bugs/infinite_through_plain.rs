struct F<T>(G, T); struct G(Option<F<u8>>); fn main() {}
