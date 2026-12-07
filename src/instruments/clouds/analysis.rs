//! The forward ShyFFT rotation order preserves Clouds' recursive 16-bit phase updates.
use super::spectral::N;

/// Writes real bins in the first half and positive-sign imaginary bins in the second.
pub(super) fn forward(time: &mut [f32; N], bins: &mut [f32; N]) {
    for (i, out) in bins.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let j = (4 * i).reverse_bits() >> (usize::BITS - N.trailing_zeros());
        let [x, y, z, w] = [
            time[j],
            time[j + N / 2],
            time[j + N / 4],
            time[j + 3 * N / 4],
        ];
        let a = x + y;
        let b = z + w;
        out.copy_from_slice(&[a + b, x - y, a - b, z - w]);
    }
    for (s, d) in bins
        .as_chunks::<8>()
        .0
        .iter()
        .zip(time.as_chunks_mut::<8>().0)
    {
        let a = (s[5] - s[7]) * std::f32::consts::FRAC_1_SQRT_2;
        let b = (s[5] + s[7]) * std::f32::consts::FRAC_1_SQRT_2;
        d.copy_from_slice(&[
            s[0] + s[4],
            s[1] + a,
            s[2],
            s[1] - a,
            s[0] - s[4],
            b + s[3],
            s[6],
            b - s[3],
        ]);
    }
    for pass in 3..N.trailing_zeros() {
        let n = 1 << pass;
        let (src, dst) = if pass % 2 == 1 {
            (&time[..], &mut bins[..])
        } else {
            (&bins[..], &mut time[..])
        };
        let (sin, cos) = (std::f32::consts::PI / n as f32).sin_cos();
        for (s, d) in src.chunks_exact(2 * n).zip(dst.chunks_exact_mut(2 * n)) {
            d[0] = s[0] + s[n];
            d[n] = s[0] - s[n];
            d[n / 2] = s[n / 2];
            d[3 * n / 2] = s[3 * n / 2];
            let (mut sn, mut cs) = (sin, cos);
            for j in 1..n / 2 {
                let vi = s[3 * n / 2 + j];
                let re = s[n + j] * cs - vi * sn;
                let im = s[n + j] * sn + vi * cs;
                d[j] = s[j] + re;
                d[n - j] = s[j] - re;
                d[n + j] = im + s[n / 2 + j];
                d[2 * n - j] = im - s[n / 2 + j];
                (cs, sn) = (cs * cos - sn * sin, cs * sin + sn * cos);
            }
        }
    }
}
