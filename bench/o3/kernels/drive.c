/* Runs each kernel for a fixed amount of work and prints cycles per kernel as `NAME CYCLES RESULT`. */
#define _GNU_SOURCE
#include <linux/perf_event.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/syscall.h>
#include <unistd.h>
typedef unsigned char u8; typedef unsigned int u32; typedef unsigned long u64; typedef long i64;
i64 k_dot(const int *, const int *, u64); i64 k_filter(const int *, u64); i64 k_mod3(const int *, u64); void k_axpy(double *, const double *, double, u64);
double k_sum(const double *, u64); u64 k_fib(int); u32 k_ack(u32, u32); int k_life(const u8 *, u8 *, u64, u64); u64 k_sieve(u8 *, u64); void k_insert(int *, u64);
u64 k_search(const u32 *, u64, u32); u32 k_hash(const u8 *, u64); u32 k_words(const u8 *, u64); void k_sha(u32 *, const u32 *, const u32 *);
struct body { double x[3], v[3], m; }; void k_nbody(struct body *, double (*)(double), double); i64 k_vm(const u8 *, i64);
void __c_mset1(void *p, int v, u64 n) { memset(p, v, n); } /* nvc calls its own memset */
static int fd;
static u64 now(void) { u64 x; if (read(fd, &x, 8) != 8) exit(3); return x; }
static u32 rnd = 12345; static u32 r(void) { rnd ^= rnd << 13; rnd ^= rnd >> 17; rnd ^= rnd << 5; return rnd; }
#define N 4096
#define T(name, times, ...) { u64 best = -1, res = 0; for (int q = 0; q < 5; q++) { u64 t_ = now(); for (int z = 0; z < times; z++) { __VA_ARGS__; } t_ = now() - t_; if (t_ < best) best = t_; } \
    printf("%s %lu %lx\n", name, best, res); }
int main(void) {
    struct perf_event_attr a = {.type = PERF_TYPE_HARDWARE, .size = sizeof a, .config = PERF_COUNT_HW_CPU_CYCLES, .exclude_kernel = 1, .exclude_hv = 1};
    if ((fd = syscall(SYS_perf_event_open, &a, 0, -1, -1, 0)) < 0) return 2;
    static int x[N], y[N], w[N]; static double c[N], d[N]; static u8 g[N], h[N], t[N], s[65536]; static u32 o[N];
    for (int i = 0; i < N; i++) { x[i] = r() % 2000 - 1000; y[i] = r() % 100; d[i] = r() % 100; g[i] = r() % 3 == 0; t[i] = r() % 6 ? 'a' : ' '; o[i] = i * 3; }
    T("dot", 100, res += k_dot(x, y, N)) T("filter", 50, res += k_filter(x, N)) T("mod3", 50, res += k_mod3(x, N))
    T("axpy", 100, k_axpy(c, d, 1.0, N)) T("sum", 100, res += (u64)k_sum(d, N)) T("fib", 1, res += k_fib(25)) T("ack", 1, res += k_ack(2, 300))
    T("life", 5, res += k_life(g, h, 64, 64)) T("sieve", 2, res += k_sieve(s, 65536))
    T("insert", 1, memcpy(w, x, sizeof w); k_insert(w, 1000); res += w[500]) T("search", 5000, res += k_search(o, N, r() % (3 * N)))
    T("hash", 20, res += k_hash(t, N)) T("words", 20, res += k_words(t, N))
    u32 st[8] = {1, 2, 3, 4, 5, 6, 7, 8}; T("sha", 200, k_sha(st, o, o + 64); res += st[0])
    struct body b[5]; for (int i = 0; i < 5; i++) for (int k = 0; k < 7; k++) ((double *)&b[i])[k] = 1 + i * 0.7 + k * (i + 1) * 0.3;
    T("nbody", 500, k_nbody(b, 0, 0.0001))
    static const u8 code[] = {0, 1, 3, 3, 1, 7, 2, 0, 3, 4, 5, 6}; T("vm", 2, res += k_vm(code, 5000))
}
