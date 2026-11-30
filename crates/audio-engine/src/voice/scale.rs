//! Keys, scales and "which note should this be?".

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScaleMode {
    Major,
    #[default]
    Minor,
    Chromatic,
}

const MAJOR: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];

pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// A key like "A menor": root 0..12 (C = 0) plus a mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Key {
    pub root: u8,
    pub mode: ScaleMode,
}

impl Key {
    pub fn contains(&self, midi: i32) -> bool {
        let pc = (midi - self.root as i32).rem_euclid(12) as u8;
        match self.mode {
            ScaleMode::Major => MAJOR.contains(&pc),
            ScaleMode::Minor => MINOR.contains(&pc),
            ScaleMode::Chromatic => true,
        }
    }

    /// The nearest note of this key to a (fractional) MIDI pitch.
    pub fn snap(&self, midi: f32) -> f32 {
        let base = midi.round() as i32;
        let mut best = base;
        let mut best_dist = f32::MAX;
        for candidate in base - 2..=base + 2 {
            if self.contains(candidate) {
                let dist = (candidate as f32 - midi).abs();
                if dist < best_dist {
                    best_dist = dist;
                    best = candidate;
                }
            }
        }
        best as f32
    }
}

/// "A3" style name for a MIDI note.
pub fn note_name(midi: f32) -> String {
    let m = midi.round() as i32;
    format!(
        "{}{}",
        NOTE_NAMES[m.rem_euclid(12) as usize],
        m.div_euclid(12) - 1
    )
}

// Krumhansl–Kessler key profiles.
const MAJOR_PROFILE: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR_PROFILE: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

/// Guesses the key from how long each pitch class was sung ("Detectar pela música").
/// Returns `None` until there is enough to go on.
pub fn detect_key(histogram: &[f32; 12]) -> Option<Key> {
    let total: f32 = histogram.iter().sum();
    if total < 1.0 {
        return None;
    }
    let mut best = (f32::MIN, Key::default());
    for root in 0..12u8 {
        for (mode, profile) in [
            (ScaleMode::Major, &MAJOR_PROFILE),
            (ScaleMode::Minor, &MINOR_PROFILE),
        ] {
            let rotated: Vec<f32> = (0..12)
                .map(|i| profile[(i + 12 - root as usize) % 12])
                .collect();
            let r = correlation(histogram, &rotated);
            if r > best.0 {
                best = (r, Key { root, mode });
            }
        }
    }
    Some(best.1)
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len() as f32;
    let ma = a.iter().sum::<f32>() / n;
    let mb = b.iter().sum::<f32>() / n;
    let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        num += (x - ma) * (y - mb);
        da += (x - ma).powi(2);
        db += (y - mb).powi(2);
    }
    if da == 0.0 || db == 0.0 {
        0.0
    } else {
        num / (da * db).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_to_the_key() {
        let a_minor = Key {
            root: 9,
            mode: ScaleMode::Minor,
        };
        assert_eq!(a_minor.snap(69.2), 69.0); // A4
        assert_eq!(a_minor.snap(70.4), 71.0); // A#4 is not in A minor -> B4
        assert_eq!(a_minor.snap(66.3), 67.0); // F#4 is not in A minor -> G4 (closer than F4)
        assert_eq!(a_minor.snap(65.8), 65.0); // ... unless it leans toward F4
        let c_major = Key {
            root: 0,
            mode: ScaleMode::Major,
        };
        assert_eq!(
            c_major.snap(61.0),
            60.0,
            "C# ties: picks the lower of C/D at equal distance"
        );
        let chromatic = Key {
            root: 0,
            mode: ScaleMode::Chromatic,
        };
        assert_eq!(chromatic.snap(61.4), 61.0);
    }

    #[test]
    fn names_notes() {
        assert_eq!(note_name(69.0), "A4");
        assert_eq!(note_name(57.2), "A3");
        assert_eq!(note_name(60.0), "C4");
    }

    #[test]
    fn detects_keys_from_sung_notes() {
        // A minor scale sung with the tonic and fifth held longest.
        let mut h = [0f32; 12];
        for (pc, weight) in [
            (9, 5.0),
            (11, 1.5),
            (0, 3.0),
            (2, 1.5),
            (4, 4.0),
            (5, 1.2),
            (7, 2.0),
        ] {
            h[pc] = weight;
        }
        assert_eq!(
            detect_key(&h),
            Some(Key {
                root: 9,
                mode: ScaleMode::Minor
            })
        );

        let mut h = [0f32; 12];
        for (pc, weight) in [
            (7, 5.0),
            (9, 1.5),
            (11, 3.5),
            (0, 1.5),
            (2, 4.0),
            (4, 1.5),
            (6, 1.2),
        ] {
            h[pc] = weight;
        }
        assert_eq!(
            detect_key(&h),
            Some(Key {
                root: 7,
                mode: ScaleMode::Major
            })
        );
        assert_eq!(detect_key(&[0.0; 12]), None);
    }
}
