extern fn puts([*:0]const u8) c_int;
extern fn malloc(usize) ?*anyopaque;
extern fn free(?*anyopaque) void;
pub export fn main() c_int {
    const p = malloc(100);
    if (p == null) return 1;
    free(p);
    _ = puts("hello from libc");
    return 0;
}
