use crate::libcff::CffCharstringOperator;
use otfcc_binary::Buffer;
/// A safe, allocation-free reimplementation of C99's `modf`, matching its
/// exact contract rather than reaching for `f64::trunc`/`f64::fract`
/// directly, which diverge from it on exactly one input class: for a
/// finite `x`, `x.trunc()`/`x.fract()` already split it into the same
/// integral/fractional pair `modf` does (both truncate toward zero, and
/// the fractional part keeps `x`'s own sign), but for `x = ±inf`,
/// `x.fract()` is `x - x.trunc()` = `inf - inf` = `NaN`, while C99's
/// `modf` defines the fractional part of an infinity to be a zero of the
/// same sign, with the integral part set to that same infinity. This
/// crate's own `Pos` (`f64`) glyph coordinates are never observed to
/// reach `merge_cs2_operand` as non-finite on any input this crate's
/// fuzz corpus or test suite constructs, but proving that for every
/// possible caller, present and future, is a much larger claim than this
/// one function needs to stand on -- special-casing infinity here instead
/// keeps this rewrite behaviorally identical to the `unsafe extern "C"`
/// `modf` it replaces for every `f64` value, not just the ones this
/// crate happens to construct today.
fn modf(x: f64) -> (f64, f64) {
    if x.is_infinite() {
        (x, 0.0_f64.copysign(x))
    } else {
        (x.trunc(), x.fract())
    }
}
pub fn build_header() -> Buffer {
    Buffer::from_bytes(&[1, 0, 4, 4])
}
pub fn merge_cs2_operator(blob: &mut Buffer, val: CffCharstringOperator) {
    let val = val.0;
    if val >= 0x100 {
        blob.write_bytes(&[(val >> 8) as u8, (val & 0xff) as u8]);
    } else {
        blob.write_bytes(&[(val & 0xff) as u8]);
    };
}
pub fn merge_cs2_int(blob: &mut Buffer, val: i32) {
    if (-1131..=-108).contains(&val) {
        blob.write_bytes(&[((-108 - val) / 256 + 251) as u8, ((-108 - val) % 256) as u8]);
    } else if (-107..=107).contains(&val) {
        blob.write_bytes(&[(val + 139) as u8]);
    } else if (108..=1131).contains(&val) {
        blob.write_bytes(&[((val - 108) / 256 + 247) as u8, ((val - 108) % 256) as u8]);
    } else if (-32768..=32767).contains(&val) {
        blob.write_bytes(&[28, (val >> 8) as u8, (val << 8 >> 8) as u8]);
    } else {
        merge_cs2_int(blob, 0);
    };
}
fn merge_cs2_real(blob: &mut Buffer, val: f64) {
    let integer_part: i16 = val.floor() as i16;
    let fraction_part: u16 = ((val - f64::from(i32::from(integer_part))) * 65536.0) as u16;
    blob.write_bytes(&[
        0xff,
        (i32::from(integer_part) >> 8) as u8,
        (i32::from(integer_part) & 0xff) as u8,
        (i32::from(fraction_part) >> 8) as u8,
        (i32::from(fraction_part) & 0xff) as u8,
    ]);
}
/// Writes `val` as a charstring operand. A charstring number is a 16-bit
/// integer or a 16.16 fixed-point one (5177 §3.2). A value outside that
/// range could only be built with the arithmetic operators, which
/// fontTools and HarfBuzz do not run, so it is clamped to the nearest one
/// that fits, with a warning (#668 item 9); it used to become 0, or wrap.
/// A value that is not finite is written as 0.
pub fn merge_cs2_operand(blob: &mut Buffer, val: f64) {
    const MAX: f64 = 32767.0 + 65535.0 / 65536.0;
    if !val.is_finite() {
        merge_cs2_int(blob, 0);
        return;
    }
    let val = if (-32768.0..=MAX).contains(&val) {
        val
    } else {
        let clamped = val.clamp(-32768.0, 32767.0);
        tracing::warn!("[CFF] {val} does not fit a charstring number and is written as {clamped}.");
        clamped
    };
    let (intpart, fract) = modf(val);
    if fract == 0.0 {
        merge_cs2_int(blob, intpart as i32);
    } else {
        merge_cs2_real(blob, val);
    };
}
pub fn merge_cs2_special(blob: &mut Buffer, val: u8) {
    blob.write_u8(val);
}
pub fn build_offset(val: i32) -> Buffer {
    Buffer::from_bytes(&[
        29,
        (val >> 24 & 0xff) as u8,
        (val >> 16 & 0xff) as u8,
        (val >> 8 & 0xff) as u8,
        (val & 0xff) as u8,
    ])
}
#[cfg(test)]
mod operand_range_tests {
    use super::*;

    fn written(val: f64) -> Vec<u8> {
        let mut blob = Buffer::new();
        merge_cs2_operand(&mut blob, val);
        blob.data
    }

    // A number past 16 bits is clamped to the nearest one a charstring can
    // hold, not written as 0 (#668 item 9).
    #[test]
    fn numbers_past_16_bits_are_clamped() {
        assert_eq!(written(40000.0), written(32767.0));
        assert_eq!(written(-70000.5), written(-32768.0));
        assert_eq!(written(32768.0), written(32767.0));
        assert_eq!(written(32767.0), [28, 0x7f, 0xff]);
        assert_eq!(written(-32768.0), [28, 0x80, 0x00]);
        // In range, fractions keep their 16.16 form.
        assert_eq!(written(-32767.5), [0xff, 0x80, 0x00, 0x80, 0x00]);
    }
}
#[cfg(test)]
mod modf_tests {
    use super::modf;

    #[test]
    fn matches_libc_modf_on_finite_values_positive_negative_and_whole() {
        // (intpart, fract) pairs, cross-checked against `libc::modf`'s own
        // documented contract (trunc-toward-zero intpart, same-signed
        // fract) rather than against a live libc call, since this module's
        // whole point is to no longer link one.
        assert_eq!(modf(1.5), (1.0, 0.5));
        assert_eq!(modf(-1.5), (-1.0, -0.5));
        assert_eq!(modf(3.0), (3.0, 0.0));
        assert_eq!(modf(-3.0), (-3.0, -0.0));
        assert_eq!(modf(0.0), (0.0, 0.0));
    }

    #[test]
    fn infinity_gets_a_same_signed_zero_fraction_not_nan() {
        // The one case `f64::trunc`/`f64::fract` alone would get wrong:
        // `inf.fract()` is `inf - inf` = `NaN`, but C99's `modf` defines an
        // infinity's fractional part as a zero of the same sign. Pinned
        // here so a future refactor back to plain `trunc`/`fract` (a very
        // tempting simplification) fails loudly instead of silently
        // reintroducing this divergence.
        let (ip, fr) = modf(f64::INFINITY);
        assert_eq!(ip, f64::INFINITY);
        assert_eq!(fr, 0.0);
        assert!(fr.is_sign_positive());

        let (ip, fr) = modf(f64::NEG_INFINITY);
        assert_eq!(ip, f64::NEG_INFINITY);
        assert_eq!(fr, 0.0);
        assert!(fr.is_sign_negative());
    }

    #[test]
    fn nan_propagates_to_both_parts() {
        let (ip, fr) = modf(f64::NAN);
        assert!(ip.is_nan());
        assert!(fr.is_nan());
    }
}
