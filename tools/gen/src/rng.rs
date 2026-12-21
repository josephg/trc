//! Small deterministic RNG (xorshift-multiply) and sampling helpers.

#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
        r.next();
        r
    }
    /// An independent stream derived from a seed and an index.
    pub fn stream(seed: u64, i: u64) -> Rng {
        Rng::new(seed.wrapping_mul(0xd134_2543_de82_ef95).wrapping_add(i.wrapping_mul(0xa24b_aed4_963e_e407)))
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// Uniform in 0..n; 0 if n is 0.
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
    /// Uniform in lo..=hi.
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as usize) as i64
    }
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn pct(&mut self, p: usize) -> bool {
        self.below(100) < p
    }
    pub fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len())]
    }
    /// Index into weights; weights need not be normalised.
    pub fn weighted(&mut self, w: &[f64]) -> usize {
        let mut x = self.f() * w.iter().sum::<f64>();
        for (i, &v) in w.iter().enumerate() {
            if x < v {
                return i;
            }
            x -= v;
        }
        w.iter().rposition(|&v| v > 0.0).unwrap_or(0)
    }
    /// Approximately Zipf (s = 1) distributed index in 0..n.
    pub fn zipf(&mut self, n: usize) -> usize {
        (((n as f64 + 1.0).powf(self.f())) as usize).clamp(1, n.max(1)) - 1
    }
    /// Inverse-CDF sample, log-linear between the given (probability, value) points.
    pub fn quantile(&mut self, q: &[(f64, f64)]) -> f64 {
        let u = self.f();
        for w in q.windows(2) {
            let ((p0, v0), (p1, v1)) = (w[0], w[1]);
            if u <= p1 {
                return (v0.ln() + (v1.ln() - v0.ln()) * (u - p0) / (p1 - p0)).exp();
            }
        }
        q[q.len() - 1].1
    }
}
