//! Polar Pulse: a one-button music run over the ice at night. `level` reads
//! the Nights, `world` moves the buddy, `synth` plays the tunes, and
//! `recording` plays a recording instead when there is one.

pub mod level;
pub mod recording;
pub mod synth;
#[cfg(test)]
mod tests;
pub mod world;
