//! Pure-Rust, zero-panic 256-bit unsigned integer (`uint256`) decimal formatting.
//!
//! Converts big-endian 32-byte Ethereum ABI `uint256` payloads into exact base-10
//! integer strings and fixed-precision decimal strings without floating point or
//! lossy truncation, including values larger than `u128::MAX`.

/// Chunk radix `10^19` (fits in `u64`, and `(rem << 64) | limb` never overflows `u128`
/// because `10^19 < 2^64`).
const DECIMAL_CHUNK_BASE: u128 = 10_000_000_000_000_000_000;
const DECIMAL_CHUNK_DIGITS: usize = 19;

/// Upper bound on supported fractional precision (covers all ERC-20 `uint8` decimals `0..=255`
/// while preventing unbounded allocations on 32-bit `wasm32` targets).
pub const MAX_SUPPORTED_DECIMALS: u32 = 256;

/// Formats a big-endian 32-byte unsigned integer (`uint256`) as a canonical base-10 string.
pub fn format_u256_be(bytes: &[u8; 32]) -> String {
    let mut limbs = [
        u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]),
        u64::from_be_bytes([
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]),
        u64::from_be_bytes([
            bytes[16], bytes[17], bytes[18], bytes[19], bytes[20], bytes[21], bytes[22], bytes[23],
        ]),
        u64::from_be_bytes([
            bytes[24], bytes[25], bytes[26], bytes[27], bytes[28], bytes[29], bytes[30], bytes[31],
        ]),
    ];

    if limbs == [0, 0, 0, 0] {
        return String::from("0");
    }

    // 2^256 - 1 has 78 decimal digits -> at most 5 chunks of 19 digits.
    let mut chunks = [0u64; 5];
    let mut chunk_count = 0usize;

    while limbs != [0, 0, 0, 0] {
        let mut rem: u128 = 0;
        for limb in &mut limbs {
            let value = (rem << 64) | u128::from(*limb);
            *limb = (value / DECIMAL_CHUNK_BASE) as u64;
            rem = value % DECIMAL_CHUNK_BASE;
        }
        if let Some(slot) = chunks.get_mut(chunk_count) {
            *slot = rem as u64;
            chunk_count += 1;
        } else {
            break;
        }
    }

    let mut out = String::with_capacity(chunk_count.saturating_mul(DECIMAL_CHUNK_DIGITS));
    for idx in (0..chunk_count).rev() {
        if let Some(&chunk) = chunks.get(idx) {
            use std::fmt::Write;
            if idx == chunk_count - 1 {
                let _ = write!(&mut out, "{chunk}");
            } else {
                let _ = write!(&mut out, "{chunk:0DECIMAL_CHUNK_DIGITS$}");
            }
        }
    }

    out
}

/// Formats an exact base-10 unsigned integer string into a fixed-scale decimal string
/// with `decimals` fractional digits.
///
/// Never panics on arbitrary inputs: if `raw` is empty, contains non-ASCII-digit bytes,
/// or `decimals` exceeds [`MAX_SUPPORTED_DECIMALS`], returns `raw.to_string()` unchanged.
///
/// Examples:
/// - `scale_decimal_str("0", 6)` -> `"0.000000"`
/// - `scale_decimal_str("1500000", 6)` -> `"1.500000"`
/// - `scale_decimal_str("1", 18)` -> `"0.000000000000000001"`
pub fn scale_decimal_str(raw: &str, decimals: u32) -> String {
    if raw.is_empty()
        || !raw.is_ascii()
        || !raw.bytes().all(|b| b.is_ascii_digit())
        || decimals == 0
        || decimals > MAX_SUPPORTED_DECIMALS
    {
        return raw.to_string();
    }

    let Ok(scale) = usize::try_from(decimals) else {
        return raw.to_string();
    };

    let len = raw.len();
    if len <= scale {
        let leading_zeros = scale - len;
        let Some(capacity) = 2usize
            .checked_add(leading_zeros)
            .and_then(|n| n.checked_add(len))
        else {
            return raw.to_string();
        };
        let mut out = String::with_capacity(capacity);
        out.push_str("0.");
        for _ in 0..leading_zeros {
            out.push('0');
        }
        out.push_str(raw);
        out
    } else {
        let split_at = len - scale;
        let (Some(int_part), Some(frac_part)) = (raw.get(..split_at), raw.get(split_at..)) else {
            return raw.to_string();
        };
        let capacity = len.checked_add(1).unwrap_or(len);
        let mut out = String::with_capacity(capacity);
        out.push_str(int_part);
        out.push('.');
        out.push_str(frac_part);
        out
    }
}

/// Formats a big-endian 32-byte `uint256` into `(amount_raw, amount_decimal)`.
pub fn format_u256_amount(bytes: &[u8; 32], decimals: u32) -> (String, String) {
    let raw = format_u256_be(bytes);
    let scaled = scale_decimal_str(&raw, decimals);
    (raw, scaled)
}
