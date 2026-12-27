/* The hot loops of our benchmark programs as C, to see what other compilers make of them: see other.py.
   Nothing here may call a library, or the assembly of another compiler could not be linked. */
typedef unsigned char u8; typedef unsigned int u32; typedef unsigned long u64; typedef long i64;

i64 k_dot(const int *a, const int *b, u64 n) { i64 s = 0; for (u64 i = 0; i < n; i++) s += (i64)a[i] * b[i]; return s; }
i64 k_filter(const int *a, u64 n) { i64 m = -1l << 63; for (u64 i = 0; i < n; i++) if (a[i] % 7 != 3 && a[i] > m) m = a[i]; return m; }
i64 k_mod3(const int *a, u64 n) { i64 s = 0; for (u64 i = 0; i < n; i++) if (i % 3 == 0 || a[i] % 2 != 0) s += (i64)a[i] ^ (i64)i; return s; }
void k_axpy(double *restrict c, const double *restrict b, double t, u64 n) { for (u64 i = 0; i < n; i++) c[i] += t * b[i]; }
double k_sum(const double *a, u64 n) { double s = 0; for (u64 i = 0; i < n; i++) s += a[i]; return s; }
u64 k_fib(int n) { return n < 2 ? n : k_fib(n - 1) + k_fib(n - 2); }
u32 k_ack(u32 m, u32 n) { return m == 0 ? n + 1 : n == 0 ? k_ack(m - 1, 1) : k_ack(m - 1, k_ack(m, n - 1)); }

int k_life(const u8 *a, u8 *restrict to, u64 w, u64 h) {
    static const int d[8][2] = {{-1, -1}, {-1, 0}, {-1, 1}, {0, -1}, {0, 1}, {1, -1}, {1, 0}, {1, 1}};
    int alive = 0;
    for (u64 y = 0; y < h; y++) for (u64 x = 0; x < w; x++) {
        int n = 0;
        for (int k = 0; k < 8; k++) { u64 v = y + d[k][0], u = x + d[k][1]; n += a[(v == h ? 0 : v > h ? h - 1 : v) * w + (u == w ? 0 : u > w ? w - 1 : u)]; }
        to[y * w + x] = n == 3 || (n == 2 && a[y * w + x]);
        alive += to[y * w + x];
    }
    return alive;
}
u64 k_sieve(u8 *a, u64 n) {
    u64 c = 0;
    for (u64 i = 0; i < n; i++) a[i] = 1;
    for (u64 i = 2; i < n; i++) if (a[i]) { c++; for (u64 j = i * i; j < n; j += i) a[j] = 0; }
    return c;
}
void k_insert(int *a, u64 n) { for (u64 i = 1; i < n; i++) { int x = a[i]; u64 j = i; while (j > 0 && a[j - 1] > x) { a[j] = a[j - 1]; j--; } a[j] = x; } }
u64 k_search(const u32 *a, u64 n, u32 x) { u64 lo = 0, hi = n; while (lo < hi) { u64 m = lo + (hi - lo) / 2; if (a[m] < x) lo = m + 1; else hi = m; } return lo; }
u32 k_hash(const u8 *p, u64 n) { u32 h = 2166136261u; for (u64 i = 0; i < n; i++) { h ^= p[i]; h *= 16777619u; } return h; }
u32 k_words(const u8 *p, u64 n) { u32 c = 0, in = 0; for (u64 i = 0; i < n; i++) { u32 s = p[i] == ' ' || p[i] == '\n' || p[i] == '\t'; if (!s && !in) c++; in = !s; } return c; }

#define R(x, n) ((x) >> (n) | (x) << (32 - (n)))
void k_sha(u32 *s, const u32 *m, const u32 *k) {
    u32 w[64];
    for (int i = 0; i < 16; i++) w[i] = m[i];
    for (int i = 16; i < 64; i++) w[i] = w[i - 16] + (R(w[i - 15], 7) ^ R(w[i - 15], 18) ^ w[i - 15] >> 3) + w[i - 7] + (R(w[i - 2], 17) ^ R(w[i - 2], 19) ^ w[i - 2] >> 10);
    u32 v[8];
    for (int i = 0; i < 8; i++) v[i] = s[i];
    for (int i = 0; i < 64; i++) {
        u32 t1 = v[7] + (R(v[4], 6) ^ R(v[4], 11) ^ R(v[4], 25)) + ((v[4] & v[5]) ^ (~v[4] & v[6])) + k[i] + w[i];
        u32 t2 = (R(v[0], 2) ^ R(v[0], 13) ^ R(v[0], 22)) + ((v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]));
        v[7] = v[6]; v[6] = v[5]; v[5] = v[4]; v[4] = v[3] + t1; v[3] = v[2]; v[2] = v[1]; v[1] = v[0]; v[0] = t1 + t2;
    }
    for (int i = 0; i < 8; i++) s[i] += v[i];
}
struct body { double x[3], v[3], m; };
void k_nbody(struct body *b, double (*inv)(double), double dt) {
    for (int i = 0; i < 5; i++) for (int j = i + 1; j < 5; j++) {
        double d[3], q = 0;
        for (int k = 0; k < 3; k++) { d[k] = b[i].x[k] - b[j].x[k]; q += d[k] * d[k]; }
        double g = dt / (q * (0.5 * (q + 1.0)));
        for (int k = 0; k < 3; k++) { b[i].v[k] -= d[k] * b[j].m * g; b[j].v[k] += d[k] * b[i].m * g; }
    }
    for (int i = 0; i < 5; i++) for (int k = 0; k < 3; k++) b[i].x[k] += dt * b[i].v[k];
}
i64 k_vm(const u8 *code, i64 n) {
    i64 st[16]; int sp = 0; i64 acc = 0, i = n;
    for (const u8 *p = code;; p++) switch (*p) {
        case 0: st[sp++] = i; break;
        case 1: st[sp++] = p[1]; p++; break;
        case 2: sp--; st[sp - 1] += st[sp]; break;
        case 3: sp--; st[sp - 1] *= st[sp]; break;
        case 4: acc ^= st[--sp]; break;
        case 5: if (--i > 0) p = code - 1; break;
        case 6: return acc;
        default: st[0] = 0;
    }
}

/* From here on: ordinary code of many kinds, each with its data given by the caller. */
void k_matmul(double *restrict c, const double *a, const double *b, u64 n) {
    for (u64 i = 0; i < n; i++) for (u64 j = 0; j < n; j++) { double s = 0; for (u64 k = 0; k < n; k++) s += a[i * n + k] * b[k * n + j]; c[i * n + j] = s; }
}
void k_blur(float *restrict to, const float *a, u64 w, u64 h) {
    for (u64 y = 1; y + 1 < h; y++) for (u64 x = 1; x + 1 < w; x++) to[y * w + x] = (a[y * w + x] * 4 + a[y * w + x - 1] + a[y * w + x + 1] + a[(y - 1) * w + x] + a[(y + 1) * w + x]) * 0.125f;
}
double k_spmv(const double *v, const u32 *col, const u32 *row, const double *x, double *restrict y, u64 n) {
    for (u64 i = 0; i < n; i++) { double s = 0; for (u32 k = row[i]; k < row[i + 1]; k++) s += v[k] * x[col[k]]; y[i] = s; }
    return y[n / 2];
}
u32 k_mandel(int n) {
    u32 total = 0;
    for (int py = 0; py < n; py++) for (int px = 0; px < n; px++) {
        double cr = 3.0 * px / n - 2.0, ci = 2.0 * py / n - 1.0, zr = 0, zi = 0; int i = 0;
        while (i < 100 && zr * zr + zi * zi <= 4.0) { double t = zr * zr - zi * zi + cr; zi = 2 * zr * zi + ci; zr = t; i++; }
        total += i;
    }
    return total;
}
void k_quick(int *a, i64 lo, i64 hi) {
    while (lo < hi) {
        int p = a[(lo + hi) / 2]; i64 i = lo, j = hi;
        while (i <= j) { while (a[i] < p) i++; while (a[j] > p) j--; if (i <= j) { int t = a[i]; a[i] = a[j]; a[j] = t; i++; j--; } }
        if (j - lo < hi - i) { k_quick(a, lo, j); lo = i; } else { k_quick(a, i, hi); hi = j; }
    }
}
void k_heap(int *a, u64 n) {
    for (u64 s = n / 2 + n; s > 1;) {
        s--; u64 i, end; int x;
        if (s >= n) { i = s - n; end = n; x = a[i]; } else { x = a[s]; a[s] = a[0]; i = 0; end = s; }
        for (u64 c; (c = 2 * i + 1) < end; i = c) { if (c + 1 < end && a[c + 1] > a[c]) c++; if (a[c] <= x) break; a[i] = a[c]; }
        a[i] = x;
    }
}
u32 k_crc(const u8 *p, u64 n, const u32 *t) { u32 c = ~0u; for (u64 i = 0; i < n; i++) c = t[(c ^ p[i]) & 255] ^ c >> 8; return ~c; }
u64 k_base64(u8 *restrict to, const u8 *p, u64 n, const u8 *abc) {
    u64 o = 0;
    for (u64 i = 0; i + 2 < n; i += 3) { u32 x = p[i] << 16 | p[i + 1] << 8 | p[i + 2]; to[o++] = abc[x >> 18]; to[o++] = abc[x >> 12 & 63]; to[o++] = abc[x >> 6 & 63]; to[o++] = abc[x & 63]; }
    return o;
}
u32 k_edit(const u8 *a, u64 n, const u8 *b, u64 m, u32 *restrict d) {
    for (u64 j = 0; j <= m; j++) d[j] = j;
    for (u64 i = 1; i <= n; i++) {
        u32 left = i, diag = d[0]; d[0] = i;
        for (u64 j = 1; j <= m; j++) { u32 up = d[j], x = diag + (a[i - 1] != b[j - 1]); if (up + 1 < x) x = up + 1; if (left + 1 < x) x = left + 1; diag = up; d[j] = left = x; }
    }
    return d[m];
}
struct node { struct node *l, *r; int key; };
u64 k_tree(struct node *pool, const int *keys, u64 n) {
    struct node *root = 0; u64 used = 0, depth = 0;
    for (u64 i = 0; i < n; i++) {
        struct node **p = &root;
        while (*p && (*p)->key != keys[i]) { p = keys[i] < (*p)->key ? &(*p)->l : &(*p)->r; depth++; }
        if (!*p) { struct node *x = &pool[used++]; x->l = x->r = 0; x->key = keys[i]; *p = x; }
    }
    return depth;
}
u64 k_table(u64 *keys, u32 *counts, u64 mask, const int *in, u64 n) {
    u64 probes = 0;
    for (u64 i = 0; i < n; i++) {
        u64 k = (u64)in[i] + 100000, h = k * 0x9e3779b97f4a7c15ul >> 32 & mask;
        while (keys[h] && keys[h] != k) { h = (h + 1) & mask; probes++; }
        keys[h] = k; counts[h]++;
    }
    return probes;
}
u64 k_queens(u32 all, u32 cols, u32 l, u32 r) { u64 n = 0; if (cols == all) return 1; for (u32 f = all & ~(cols | l | r); f; f &= f - 1) { u32 b = f & -f; n += k_queens(all, cols | b, (l | b) << 1, (r | b) >> 1); } return n; }
u64 k_powmod(u64 b, u64 e, u64 m) { u64 r = 1; for (b %= m; e; e >>= 1) { if (e & 1) r = r * b % m; b = b * b % m; } return r; }
u32 k_gcd(const u32 *a, u64 n) { u32 s = 0; for (u64 i = 0; i + 1 < n; i++) { u32 x = a[i], y = a[i + 1]; while (y) { u32 t = x % y; x = y; y = t; } s += x; } return s; }
i64 k_expr(const u8 **p) {
    i64 total = 0, term = 1; int op = '*'; int sign = 1;
    for (;;) {
        i64 v = 0;
        if (**p == '(') { ++*p; v = k_expr(p); ++*p; } else while (**p >= '0' && **p <= '9') v = v * 10 + *(*p)++ - '0';
        term = op == '*' ? term * v : v;
        int c = **p;
        if (c == '*') { op = c; ++*p; continue; }
        total += sign * term;
        if (c != '+' && c != '-') return total;
        sign = c == '+' ? 1 : -1; op = c; ++*p;
    }
}
u64 k_fannkuch(int n) {
    u8 p[16], q[16], c[16]; int r = n; u64 most = 0, sum = 0, sign = 0;
    for (int i = 0; i < n; i++) p[i] = i;
    for (;;) {
        for (; r != 1; r--) c[r - 1] = r;
        for (int i = 0; i < n; i++) q[i] = p[i];
        u64 flips = 0;
        for (int k; (k = q[0]) != 0; flips++) for (int i = 0, j = k; i < j; i++, j--) { u8 t = q[i]; q[i] = q[j]; q[j] = t; }
        if (flips > most) most = flips;
        sum += sign ? -flips : flips; sign ^= 1;
        for (;; r++) { if (r == n) return sum * 100 + most; u8 f = p[0]; for (int i = 0; i < r; i++) p[i] = p[i + 1]; p[r] = f; if (--c[r] > 0) break; }
    }
}
