//! Compile-time lookup tables for 13-bit rank masks.

/// Mask for the A-2-3-4-5 wheel straight (Ace = bit 12, 2..=5 = bits 0..=3).
const WHEEL_MASK: u16 = (1 << 12) | 0b1111;

/// For any 13-bit rank mask `m`, returns `high_rank_index + 1` of the highest
/// 5-card straight contained in `m`, or `0` if `m` contains no straight.
///
/// Examples:
/// - `T-J-Q-K-A` (`0b1_1111_0000_0000`) -> `13` (`Rank::Ace as u8 + 1`)
/// - `2-3-4-5-6` (`0b0_0000_0001_1111`) -> `5` (`Rank::Six as u8 + 1`)
/// - `A-2-3-4-5` (`0b1_0000_0000_1111`) -> `4` (`Rank::Five as u8 + 1`)
pub(crate) static STRAIGHT_HIGH: [u8; 8192] = build_straight_table();

/// For any 13-bit rank mask `m` with at least 5 bits set, returns the top 5
/// rank indices packed into 20 bits (4 bits per rank, most significant first).
/// Returns `0` for masks with fewer than 5 bits set.
pub(crate) static TOP5_PACKED: [u32; 8192] = build_top5_table();

const fn build_straight_table() -> [u8; 8192] {
    let mut table = [0u8; 8192];
    let mut mask: usize = 0;
    while mask < 8192 {
        let m = mask as u16;
        // Check from Broadway (high = 12, bits 8..=12) down to 6-high (high = 4, bits 0..=4).
        let mut high: u8 = 12;
        let mut found: u8 = 0;
        loop {
            let pattern = 0b1_1111u16 << (high - 4);
            if (m & pattern) == pattern {
                found = high + 1;
                break;
            }
            if high == 4 {
                break;
            }
            high -= 1;
        }
        // Check wheel (A-2-3-4-5) if no higher straight was found.
        if found == 0 && (m & WHEEL_MASK) == WHEEL_MASK {
            // Five is rank index 3, so high_rank + 1 = 4.
            found = 4;
        }
        table[mask] = found;
        mask += 1;
    }
    table
}

const fn build_top5_table() -> [u32; 8192] {
    let mut table = [0u32; 8192];
    let mut mask: usize = 0;
    while mask < 8192 {
        let m = mask as u16;
        if m.count_ones() >= 5 {
            let mut packed: u32 = 0;
            let mut picked: u32 = 0;
            let mut bit: u8 = 12;
            loop {
                if (m & (1u16 << bit)) != 0 {
                    packed = (packed << 4) | (bit as u32);
                    picked += 1;
                    if picked == 5 {
                        break;
                    }
                }
                if bit == 0 {
                    break;
                }
                bit -= 1;
            }
            table[mask] = packed;
        }
        mask += 1;
    }
    table
}
