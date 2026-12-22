// E0367
trait Q {} struct S<T>(T); impl<T: Q> !Send for S<T> {} fn main() {}
