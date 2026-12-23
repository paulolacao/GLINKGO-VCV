//! Quantize: the notes each grid takes a pitch to.

use glinkgo_gen::pitch_grid::*;

fn hz_of(midi: f64) -> f64 {
    440.0 * 2f64.powf((midi - 69.0) / 12.0)
}

fn near(a: f64, b: f64) {
    assert!((a / b - 1.0).abs() < 1e-9, "{a} is not {b}");
}

#[test]
fn rounds_to_the_nearest_semitone_and_quarter_tone_of_a4() {
    near(
        quantize_hz(450.0, PitchGrid::from_choice("semitone"), 9),
        440.0,
    );
    near(
        quantize_hz(460.0, PitchGrid::from_choice("semitone"), 9),
        hz_of(70.0),
    );
    near(
        quantize_hz(450.0, PitchGrid::from_choice("quarter_tone"), 9),
        440.0 * 2f64.powf(1.0 / 24.0),
    );
    near(
        quantize_hz(50.0, PitchGrid::from_choice("nope"), 9),
        hz_of(31.0),
    );
}

#[test]
fn takes_the_nearest_harmonic_of_the_root_in_octave_1_and_its_octaves_below() {
    let a = root_semitone("A");
    let h = PitchGrid::from_choice("harmonic");
    near(quantize_hz(170.0, h, a), 165.0);
    near(quantize_hz(1000.0, h, a), 990.0);
    near(quantize_hz(50.0, h, a), 55.0);
    near(quantize_hz(30.0, h, a), 27.5);
    near(quantize_hz(100.0, h, root_semitone("C")), hz_of(24.0) * 3.0);
}

#[test]
fn takes_the_nearest_note_of_a_scale_on_the_root_a_tie_going_down() {
    let c = root_semitone("C");
    let major = PitchGrid::from_choice("major");
    near(quantize_hz(440.0, major, c), 440.0);
    // A♯ lies between A and B of C major: A.
    near(quantize_hz(hz_of(70.0), major, c), 440.0);
    // C♯5 between C5 and D5 of A minor pentatonic: C5.
    near(
        quantize_hz(
            hz_of(73.0),
            PitchGrid::from_choice("minor_pentatonic"),
            root_semitone("A"),
        ),
        hz_of(72.0),
    );
    // F♯ major's lowest notes, below the Root's octave.
    near(
        quantize_hz(hz_of(41.4), major, root_semitone("F#")),
        hz_of(41.0),
    );
    near(
        quantize_hz(hz_of(62.6), PitchGrid::from_choice("whole_tone"), c),
        hz_of(62.0),
    );
    near(
        quantize_hz(hz_of(66.2), PitchGrid::from_choice("locrian"), c),
        hz_of(66.0),
    );
}

#[test]
fn leaves_what_is_not_a_frequency_alone_an_unknown_root_is_a() {
    assert_eq!(quantize_hz(0.0, PitchGrid::from_choice("major"), 0), 0.0);
    assert_eq!(quantize_hz(-5.0, PitchGrid::Semitone, 0), -5.0);
    assert_eq!(root_semitone("H"), 9);
}
