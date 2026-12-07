//! Learn pitch classes and their relative frequencies from a gated note stream.
use super::scale::Scale;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Degree {
    average: f32,
    sum: f32,
    count: f32,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub(super) struct Recorder {
    degrees: [Degree; 16],
    len: u32,
    gate: u32,
    note: f32,
    smoothing: f32,
    pub(super) slot: u32,
}

impl Recorder {
    pub(super) fn start(&mut self, slot: usize, sample_rate: f32) {
        self.len = 0;
        self.gate = 0;
        self.slot = slot as u32;
        self.smoothing = 1.0 - 0.99_f32.powf(32000.0 / sample_rate);
    }

    pub(super) fn process(&mut self, pitch: f32, gate: bool) {
        if !pitch.is_finite() {
            return;
        }
        if gate {
            if self.gate == 0 {
                self.note = pitch;
            } else {
                self.note += self.smoothing * (pitch - self.note);
            }
        } else if self.gate != 0 {
            self.accept();
        }
        self.gate = u32::from(gate);
    }

    fn accept(&mut self) {
        let mut pitch = self.note.rem_euclid(1.0);
        let len = self.len as usize;
        let mut index = len;
        for (i, degree) in self.degrees[..len].iter().enumerate() {
            if (pitch - degree.average).abs() < 1.0 / 36.0 {
                index = i;
                break;
            }
            if (pitch - 1.0 - degree.average).abs() < 1.0 / 36.0 {
                pitch -= 1.0;
                index = i;
                break;
            }
        }
        if index == len {
            if len == self.degrees.len() {
                return;
            }
            self.degrees[len] = Degree::zeroed();
            self.len += 1;
        }
        let degree = &mut self.degrees[index];
        degree.sum += pitch;
        degree.count += 1.0;
        degree.average = degree.sum / degree.count;
    }

    pub(super) fn finish(&mut self) -> Option<Scale> {
        if self.gate != 0 {
            self.accept();
            self.gate = 0;
        }
        let len = self.len as usize;
        if len < 2 {
            return None;
        }
        let degrees = &mut self.degrees[..len];
        degrees.sort_unstable_by(|a, b| a.average.total_cmp(&b.average));
        let highest = degrees.iter().map(|d| d.count).fold(0.0, f32::max);
        let mut notes = [0.0; 16];
        let mut weights = [0; 16];
        for (i, degree) in degrees.iter().enumerate() {
            notes[i] = degree.average;
            weights[i] = if degree.count == highest {
                255
            } else {
                ((255.0 * degree.count / highest) as u8).max(1)
            };
        }
        Some(Scale::new(&notes[..len], &weights[..len]))
    }
}
