//! Plinko's draw and its pays, here so that Fair games can play the very same
//! ones. The rest of the game is the app's (`games::plinko`).

/// Rows of igloo blocks: an even left or right at each.
pub const ROWS: usize = 12;
/// What each slot pays, in tenths of the chip.
pub const PAYS: [u64; ROWS + 1] = [1000, 100, 40, 20, 10, 4, 2, 4, 10, 20, 40, 100, 1000];

/// The path of chip number `drawn` from `seed`: a bit a row, the first row
/// lowest, 1 to the right. It lands in the slot with as many as there are ones.
pub fn path(seed: u64, drawn: u64) -> u16 {
    // splitmix64, as the card shoe is shuffled.
    let mut z = seed.wrapping_add(drawn.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> (64 - ROWS)) as u16
}
