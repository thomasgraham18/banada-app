//! Polar Pulse: a one-button music run over the ice at night. `level` reads
//! the Nights, `world` moves the buddy, `synth` plays the tunes.

pub mod level;
pub mod synth;
pub mod tune;
#[cfg(test)]
mod tests;
pub mod world;
