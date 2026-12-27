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
        for (int k = 0; k < 8; k++) n += a[(y + h + d[k][0]) % h * w + (x + w + d[k][1]) % w];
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
