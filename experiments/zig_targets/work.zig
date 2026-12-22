const std = @import("std");
const builtin = @import("builtin");
fn fib(n: usize) usize { return if (n < 2) n else fib(n - 1) + fib(n - 2); }
pub fn main() !void {
    var a = std.heap.ArenaAllocator.init(std.heap.page_allocator);
    defer a.deinit();
    var list: std.ArrayList(usize) = .empty;
    var i: usize = 0;
    while (i < 25) : (i += 1) try list.append(a.allocator(), fib(i));
    var s: usize = 0;
    for (list.items) |x| s += x;
    std.debug.print("{s}-{s} usize={d} sum={d}\n", .{ @tagName(builtin.target.cpu.arch), @tagName(builtin.target.os.tag), @bitSizeOf(usize), s });
}
