//! Quantize: the notes a pitch may take, and the nearest of them to a frequency. Pure and
//! allocation-free: the bank calls it on the audio thread.

/// What a grid holds: equal steps a semitone apart, a quarter tone apart, a Root's harmonics, or
/// a scale (its notes, semitones above the Root, ascending).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchGrid {
    Semitone,
    QuarterTone,
    Harmonic,
    Scale(&'static [u8]),
}

const SCALES: &[(&str, &[u8])] = &[
    ("major", &[0, 2, 4, 5, 7, 9, 11]),
    ("minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("major_pentatonic", &[0, 2, 4, 7, 9]),
    ("minor_pentatonic", &[0, 3, 5, 7, 10]),
    ("whole_tone", &[0, 2, 4, 6, 8, 10]),
    ("chromatic", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    ("dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("phrygian", &[0, 1, 3, 5, 7, 8, 10]),
    ("lydian", &[0, 2, 4, 6, 7, 9, 11]),
    ("mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
    ("locrian", &[0, 1, 3, 5, 6, 8, 10]),
];

impl PitchGrid {
    /// The grid of a Quantize to option (an unknown one: Semitone).
    pub fn from_choice(quantize_to: &str) -> Self {
        match quantize_to {
            "quarter_tone" => Self::QuarterTone,
            "harmonic" => Self::Harmonic,
            other => SCALES
                .iter()
                .find(|(id, _)| *id == other)
                .map_or(Self::Semitone, |(_, d)| Self::Scale(d)),
        }
    }
}

const NOTES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Semitones above C of a Root option (C … B; an unknown one: A).
pub fn root_semitone(root: &str) -> u8 {
    NOTES.iter().position(|n| *n == root).map_or(9, |i| i as u8)
}

/// Rounds half up.
fn round_half_up(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// The frequency of `grid` nearest to `hz` (nearest in pitch, a tie going to the lower note).
/// `root`: semitones above C. Not a positive finite frequency: `hz` as it is.
pub fn quantize_hz(hz: f64, grid: PitchGrid, root: u8) -> f64 {
    if !hz.is_finite() || hz <= 0.0 {
        return hz;
    }
    let root = f64::from(root);
    match grid {
        PitchGrid::Semitone => 440.0 * 2f64.powf(round_half_up(12.0 * (hz / 440.0).log2()) / 12.0),
        PitchGrid::QuarterTone => {
            440.0 * 2f64.powf(round_half_up(24.0 * (hz / 440.0).log2()) / 24.0)
        }
        PitchGrid::Harmonic => {
            // The Root in octave 1 (MIDI 24 is C1): A gives 55 Hz.
            let f0 = 440.0 * 2f64.powf((24.0 + root - 69.0) / 12.0);
            if hz < f0 {
                return f0 / 2f64.powf(round_half_up((f0 / hz).log2()));
            }
            let n = hz / f0;
            let a = n.floor();
            // The nearer in pitch of harmonics a and a + 1: a when n / a ≤ (a + 1) / n.
            (if n * n <= a * (a + 1.0) { a } else { a + 1.0 }) * f0
        }
        PitchGrid::Scale(degrees) => {
            // The note (MIDI number) nearest to this one, in the octave below, this one or above.
            let m = 69.0 + 12.0 * (hz / 440.0).log2();
            let octave = ((m - root) / 12.0).floor();
            let mut best = m;
            let mut best_dist = f64::INFINITY;
            for o in [octave - 1.0, octave, octave + 1.0] {
                for &d in degrees {
                    let c = 12.0 * o + root + f64::from(d);
                    let dist = (c - m).abs();
                    if dist < best_dist {
                        best_dist = dist;
                        best = c;
                    }
                }
            }
            440.0 * 2f64.powf((best - 69.0) / 12.0)
        }
    }
}
