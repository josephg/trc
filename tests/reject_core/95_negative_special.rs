// E0366
struct S<T>(T); impl !Send for S<i32> {} fn main() {}
