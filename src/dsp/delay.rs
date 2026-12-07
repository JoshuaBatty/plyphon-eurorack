//! Reads and writes for power-of-two circular delay lines and a one-pole DC blocker.

pub(crate) fn write(line: &mut [f32], head: &mut u32, sample: f32) {
    line[*head as usize] = sample;
    *head = head.wrapping_sub(1) & (line.len() as u32 - 1);
}

pub(crate) fn at(line: &[f32], head: u32, offset: i32) -> f32 {
    line[head.wrapping_add_signed(offset) as usize & (line.len() - 1)]
}

pub(crate) fn read(line: &[f32], head: u32, delay: f32) -> f32 {
    let offset = delay.floor() as i32;
    let a = at(line, head, offset);
    a + (delay - offset as f32) * (at(line, head, offset + 1) - a)
}

pub(crate) fn hermite(line: &[f32], head: u32, delay: f32) -> f32 {
    let n = delay.floor() as i32;
    let f = delay - n as f32;
    crate::dsp::hermite([-1, 0, 1, 2].map(|i| at(line, head, n + i)), f)
}

pub(crate) fn dc_block(x: f32, state: &mut [f32; 2], pole: f32) -> f32 {
    let y = state[1] * pole + x - state[0];
    *state = [x, y];
    y
}
