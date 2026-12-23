//! Matching generators and channels. Fewer generators than channels (fanning): generator k gets
//! every channel c with c mod count = k; as many or more (folding): generator k gets channel
//! k mod N (generators sharing a channel are mixed there).

/// Most channels a cable can carry.
pub const MAX_CHANNELS: usize = 16;

/// Whether unit `k` (0-based) of `count` works on channel `ch` of `n`.
#[inline]
pub fn unit_owns_channel(k: usize, count: usize, ch: usize, n: usize) -> bool {
    if count == 0 || n == 0 {
        return false;
    }
    if count < n {
        ch % count == k
    } else {
        k % n == ch
    }
}

/// How much unit `k` of `count` works on channel `ch` of `n`: 1 on its own channels, `spread`
/// (0…1) on the others.
#[inline]
pub fn unit_channel_weight(k: usize, count: usize, ch: usize, spread: f64, n: usize) -> f64 {
    if unit_owns_channel(k, count, ch, n) {
        return 1.0;
    }
    spread.clamp(0.0, 1.0)
}
