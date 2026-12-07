//! Audio-range phase tracking and band-limited asymmetric ramp.
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Audio {
    pub(super) target: u32,
    pub(super) local_increment: u32,
    local_phase: u32,
    edges: u32,
    midpoint: u32,
    next: i32,
    rising: u32,
    pub(super) peak: u32,
    pub(super) shape: u32,
}
fn integrated(t: u32) -> i32 {
    let t = (t >> 1) as i32;
    let t2 = (t * t) >> 16;
    let t4 = (t2 * t2) >> 16;
    12288 - t + ((3 * t2) >> 1) - t4
}

impl Audio {
    pub(super) fn start(increment: u32) -> Self {
        Self {
            target: increment,
            local_increment: increment,
            ..Self::zeroed()
        }
    }

    pub(super) fn reset_divider(&mut self) {
        self.edges = 0;
    }

    pub(super) fn lock(
        &mut self,
        clock: bool,
        counter: &mut u32,
        ratio: (u32, u32),
        phase: u32,
    ) -> u32 {
        if clock {
            self.edges += 1;
            if self.edges >= ratio.1 {
                self.edges = 0;
                if *counter < super::generator::TIMEOUT && *counter != 0 {
                    self.target = (u64::from(ratio.0) * u64::from(u32::MAX / *counter))
                        .min(0x20000000) as u32;
                    self.local_phase = 0;
                }
                *counter = 0;
            }
        }
        let delta = self.target.wrapping_sub(self.local_increment) as i32;
        self.local_increment = self.local_increment.wrapping_add_signed(delta >> 8);
        self.local_phase = self.local_phase.wrapping_add(self.local_increment);
        let error = self.local_phase.wrapping_sub(phase) as i32;
        self.local_increment.wrapping_add_signed(error >> 13)
    }

    pub(super) fn render(&mut self, phase: u32, increment: u32) -> [i32; 2] {
        self.midpoint = (self.midpoint >> 5) * 31 + (self.peak >> 5);
        let minimum = increment.wrapping_mul(2);
        let maximum = !minimum;
        self.midpoint = if self.midpoint < minimum {
            minimum
        } else {
            self.midpoint.min(maximum)
        };
        self.midpoint = self.midpoint.clamp(0x10000, 0xffff0000);
        let up = u32::MAX / (self.midpoint >> 16);
        let down = u32::MAX / (!self.midpoint >> 16);
        let mut sample = self.next;
        self.next = 0;
        let reset = phase < increment;
        if reset || (self.rising != 0) != (phase < self.midpoint) {
            self.rising = u32::from(reset || phase < self.midpoint);
            let distance = if reset {
                phase
            } else {
                phase.wrapping_sub(self.midpoint)
            };
            let t = (distance / (increment >> 16).max(1)).min(65535);
            let step = (up.wrapping_add(down).wrapping_mul(increment >> 18) >> 14) as i32;
            let sign = if reset { 1 } else { -1 };
            sample += sign * (integrated(65535 - t).wrapping_mul(step) >> 16);
            self.next += sign * (integrated(t).wrapping_mul(step) >> 16);
        }
        self.next += if self.rising != 0 {
            ((phase >> 16).wrapping_mul(up) >> 16) as i32
        } else {
            65535 - ((phase.wrapping_sub(self.midpoint) >> 16).wrapping_mul(down) >> 16) as i32
        };
        let sample = sample.clamp(0, 65535) as u16;
        let shape = self.shape as u16;
        let row = usize::from(shape >> 14);
        let mix = shape << 2;
        [
            super::generator::shape(row, (sample >> 1) + 32768, mix) as u16 as i32,
            super::generator::shape(row, sample, mix),
        ]
    }
}
