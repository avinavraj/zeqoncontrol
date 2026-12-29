use std::f32::consts::PI;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;
use std::time::Duration;

const SAMPLE_RATE: f32 = 24_000.0;
const FFT_SIZE: usize = 512;
const BAND_COUNT: usize = 14;

/// 14 logarithmically spaced spectrum bin edges (Hz) covering 30 Hz .. 11.5 kHz.
const BAND_EDGES_HZ: [f32; BAND_COUNT + 1] = [
    30.0, 50.0, 80.0, 125.0, 200.0, 315.0, 500.0, 800.0, 1250.0, 2000.0, 3150.0, 5000.0, 7500.0,
    9800.0, 11800.0,
];

/// Lightweight real-time audio spectrum capture using `parec @DEFAULT_MONITOR@`
/// + a pure-Rust 512-point Hann-windowed radix-2 FFT. Zero extra crates, zero unsafe.
pub struct LiveSpectrum {
    bands: Arc<Mutex<[f32; BAND_COUNT]>>,
    running: Arc<AtomicBool>,
    enabled: Arc<AtomicBool>,
}

impl LiveSpectrum {
    pub fn start(initial_enabled: bool) -> Self {
        let bands = Arc::new(Mutex::new([0.0_f32; BAND_COUNT]));
        let running = Arc::new(AtomicBool::new(true));
        let enabled = Arc::new(AtomicBool::new(initial_enabled));

        let bands_t = Arc::clone(&bands);
        let running_t = Arc::clone(&running);
        let enabled_t = Arc::clone(&enabled);

        thread::spawn(move || {
            let window: Vec<f32> = (0..FFT_SIZE)
                .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos())
                .collect();
            let mut re = [0.0_f32; FFT_SIZE];
            let mut im = [0.0_f32; FFT_SIZE];
            let mut raw = [0u8; FFT_SIZE * 2];

            while running_t.load(Ordering::Relaxed) {
                if !enabled_t.load(Ordering::Relaxed) {
                    if let Ok(mut b) = bands_t.lock() {
                        *b = [0.0; BAND_COUNT];
                    }
                    thread::sleep(Duration::from_millis(120));
                    continue;
                }

                let mut child: Child = match Command::new("parec")
                    .args([
                        "--device=@DEFAULT_MONITOR@",
                        "--format=s16le",
                        "--rate=24000",
                        "--channels=1",
                        "--latency-msec=30",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    Ok(c) => c,
                    Err(_) => {
                        thread::sleep(Duration::from_millis(800));
                        continue;
                    }
                };

                if let Some(mut stdout) = child.stdout.take() {
                    while running_t.load(Ordering::Relaxed) && enabled_t.load(Ordering::Relaxed) {
                        if stdout.read_exact(&mut raw).is_err() {
                            break;
                        }
                        for i in 0..FFT_SIZE {
                            let s = i16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]) as f32 / 32768.0;
                            re[i] = s * window[i];
                            im[i] = 0.0;
                        }
                        fft_in_place(&mut re, &mut im);
                        let computed = bins_to_bands(&re, &im);
                        if let Ok(mut b) = bands_t.lock() {
                            *b = computed;
                        }
                    }
                }

                let _ = child.kill();
                let _ = child.wait();
                if let Ok(mut b) = bands_t.lock() {
                    *b = [0.0; BAND_COUNT];
                }
                if running_t.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(350));
                }
            }
        });

        Self {
            bands,
            running,
            enabled,
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn latest(&self) -> [f32; BAND_COUNT] {
        self.bands.lock().map(|b| *b).unwrap_or([0.0; BAND_COUNT])
    }
}

impl Drop for LiveSpectrum {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

fn bins_to_bands(re: &[f32; FFT_SIZE], im: &[f32; FFT_SIZE]) -> [f32; BAND_COUNT] {
    let hz_per_bin = SAMPLE_RATE / FFT_SIZE as f32;
    let nyquist_bins = FFT_SIZE / 2;
    let mut out = [0.0_f32; BAND_COUNT];

    for b in 0..BAND_COUNT {
        let lo = (BAND_EDGES_HZ[b] / hz_per_bin).floor().max(1.0) as usize;
        let hi = (BAND_EDGES_HZ[b + 1] / hz_per_bin)
            .ceil()
            .min(nyquist_bins as f32) as usize;
        let hi = hi.max(lo + 1).min(nyquist_bins);

        let mut peak = 0.0_f32;
        let mut sum_sq = 0.0_f32;
        let count = (hi - lo) as f32;
        for k in lo..hi {
            let mag = (re[k] * re[k] + im[k] * im[k]).sqrt() / (FFT_SIZE as f32 * 0.25);
            if mag > peak {
                peak = mag;
            }
            sum_sq += mag * mag;
        }
        let rms = (sum_sq / count).sqrt();
        let energy = peak * 0.55 + rms * 0.45;
        // Convert amplitude to perceptual dB scale (-54 dB .. 0 dB) with gentle high-band tilt
        let tilt = 1.0 + (b as f32 / BAND_COUNT as f32) * 0.45;
        let db = 20.0 * (energy * tilt + 1e-6).log10();
        out[b] = ((db + 54.0) / 50.0).clamp(0.0, 1.0);
    }
    out
}

/// Iterative in-place radix-2 Cooley-Tukey FFT (`FFT_SIZE` must be a power of 2).
fn fft_in_place(re: &mut [f32; FFT_SIZE], im: &mut [f32; FFT_SIZE]) {
    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..FFT_SIZE {
        let mut bit = FFT_SIZE >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2usize;
    while len <= FFT_SIZE {
        let half = len / 2;
        let ang = -2.0 * PI / len as f32;
        let wlen_r = ang.cos();
        let wlen_i = ang.sin();
        let mut start = 0usize;
        while start < FFT_SIZE {
            let mut wr = 1.0_f32;
            let mut wi = 0.0_f32;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let vr = re[v_idx] * wr - im[v_idx] * wi;
                let vi = re[v_idx] * wi + im[v_idx] * wr;
                re[v_idx] = re[u_idx] - vr;
                im[v_idx] = im[u_idx] - vi;
                re[u_idx] += vr;
                im[u_idx] += vi;
                let next_wr = wr * wlen_r - wi * wlen_i;
                wi = wr * wlen_i + wi * wlen_r;
                wr = next_wr;
            }
            start += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_detects_1khz_sine_peak() {
        let mut re = [0.0_f32; FFT_SIZE];
        let mut im = [0.0_f32; FFT_SIZE];
        for i in 0..FFT_SIZE {
            re[i] = (2.0 * PI * 1000.0 * i as f32 / SAMPLE_RATE).sin();
        }
        fft_in_place(&mut re, &mut im);
        let bands = bins_to_bands(&re, &im);
        // 1 kHz falls inside band index 7 (800..1250 Hz)
        assert!(bands[7] > 0.7, "expected strong 1kHz band, got {}", bands[7]);
        assert!(bands[7] > bands[0], "1kHz band should exceed 30Hz band");
    }
}
