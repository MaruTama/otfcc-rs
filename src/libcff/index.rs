use crate::support::error::BuildError;
use crate::support::primitives::Arity;
use otfcc_binary::Buffer;
use otfcc_binary::FontReader;

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
#[repr(u32)]
pub enum CffIndexCountType {
    #[default]
    U16 = 0,
    U32 = 1,
}
/// An empty INDEX is the default, so `CffFile` can start with every field valid.
#[derive(Debug, Default)]
pub struct CffIndex {
    pub count_type: CffIndexCountType,
    pub count: Arity,
    pub off_size: u8,
    pub offset: Vec<u32>,
    pub data: Vec<u8>,
}
/// The INDEX's size in bytes: its count, and unless it is empty, its
/// offSize, offsets and data. An empty INDEX is only its count (5176 §5),
/// 2 bytes in CFF and 4 in CFF2.
pub(crate) fn get_index_length(i: &CffIndex) -> u32 {
    let count_len: u32 = match i.count_type {
        CffIndexCountType::U16 => 2,
        CffIndexCountType::U32 => 4,
    };
    if i.count != 0 {
        // Read from the font, so the arithmetic wraps rather than panics on
        // a corrupt offset.
        let data_len = i.offset[i.count as usize].wrapping_sub(1);
        let offsets_len = i.count.wrapping_add(1).wrapping_mul(u32::from(i.off_size));
        (count_len + 1)
            .wrapping_add(data_len)
            .wrapping_add(offsets_len)
    } else {
        count_len
    }
}
pub(crate) fn empty_index(i: &mut CffIndex) {
    i.offset = Vec::new();
    i.data = Vec::new();
    i.count_type = CffIndexCountType::U16;
    i.count = 0 as Arity;
    i.off_size = 0;
}
// Reads the INDEX at `pos`. Every read is checked against the
// table, so a malformed INDEX (one whose last offset is 0 would otherwise
// claim a data block of nearly 4 GB) yields an empty INDEX, like an INDEX
// with a count of 0.
pub(crate) fn parse_index(data: &[u8], pos: u32) -> CffIndex {
    read_index(data, pos).unwrap_or_default()
}
fn read_index(data: &[u8], pos: u32) -> Option<CffIndex> {
    let mut r = FontReader::new(data).at(pos as usize).ok()?;
    let count = Arity::from(r.u16().ok()?);
    let off_size = r.u8().ok()?;
    let mut index = CffIndex {
        count,
        off_size,
        ..Default::default()
    };
    if count == 0 {
        return Some(index);
    }
    if !(1..=4).contains(&off_size) {
        return None;
    }
    r.require_room(count as usize + 1, off_size as usize).ok()?;
    let mut offset: Vec<u32> = Vec::with_capacity(count as usize + 1);
    for _ in 0..=count {
        offset.push(match off_size {
            1 => u32::from(r.u8().ok()?),
            2 => u32::from(r.u16().ok()?),
            3 => r.u24().ok()?,
            _ => r.u32().ok()?,
        });
    }
    // CFF INDEX offsets are 1-based and required to be non-
    // decreasing (Adobe TN #5176 section 5) -- every reader of
    // `.offset[]` (`get_cff_sid`, `locate_subr`) assumes both, but
    // nothing enforced either here before this. A malformed INDEX
    // with `offset[i] > offset[i + 1]` for some `i` made a caller
    // computing `offset[i + 1].wrapping_sub(offset[i])` (subtracting
    // the *larger* value from the smaller) wrap around to a length
    // near `u32::MAX`, either requesting a multi-gigabyte
    // allocation or reading arbitrarily far past `data`'s real end
    // -- found by `cargo fuzz run otf_parse` as a heap-buffer-
    // overflow inside `get_cff_sid` (confirmed under a higher
    // memory limit than the plain OOM report alone showed).
    // `locate_subr` already guarded its own two-entry read this
    // way (`start < 1 || end < start`); validating the whole array
    // once here, at the one place it's actually parsed, covers
    // every current and future reader instead of relying on each
    // call site to remember its own copy of the same check.
    if offset.iter().any(|&v| v < 1) || offset.windows(2).any(|w| w[1] < w[0]) {
        return None;
    }
    let data_len = offset[count as usize].checked_sub(1)?;
    index.data = r.bytes(data_len as usize).ok()?.to_vec();
    index.offset = offset;
    Some(index)
}
// Builds an INDEX from `length` buffers taken from `items`.
pub(crate) fn new_index_by_callback(
    length: u32,
    mut items: impl Iterator<Item = Buffer>,
) -> CffIndex {
    let count = length as Arity;
    let mut offset: Vec<u32> = Vec::with_capacity(count as usize + 1);
    offset.push(1);
    let mut data: Vec<u8> = Vec::new();
    for _ in 0..length {
        let blob: Buffer = items.next().expect("iterator shorter than length");
        data.extend_from_slice(&blob.data);
        offset.push(data.len() as u32 + 1);
    }
    CffIndex {
        count_type: CffIndexCountType::U16,
        count,
        off_size: 4,
        offset,
        data,
    }
}
/// Writes an INDEX. CFF1 stores the count in a Card16, so more than 65535
/// entries cannot be written.
pub(crate) fn build_index(index: &CffIndex) -> Result<Buffer, BuildError> {
    let count = u16::try_from(index.count).map_err(|_| BuildError::TooManyEntries {
        what: "CFF INDEX",
        count: index.count as usize,
        max: usize::from(u16::MAX),
    })?;
    let mut blob = Buffer::new();
    if index.count == 0 {
        // An empty INDEX is its count alone (5176 §5), with no offSize.
        blob.write_bytes(&[0, 0]);
        return Ok(blob);
    }
    let offset = &index.offset;
    let last_offset: u32 = offset[index.count as usize];
    let off_size: usize = if last_offset < 0x100 {
        1
    } else if last_offset < 0x10000 {
        2
    } else if last_offset < 0x1000000 {
        3
    } else {
        4
    };
    blob.write_u16be(count);
    blob.write_u8(off_size as u8);
    for &offset_i in &offset[..=index.count as usize] {
        // Each offset big-endian, in its last `off_size` bytes.
        blob.write_bytes(&offset_i.to_be_bytes()[4 - off_size..]);
    }
    if !index.data.is_empty() {
        let n = offset[index.count as usize].wrapping_sub(1) as usize;
        blob.write_bytes(&index.data[..n]);
    }
    Ok(blob)
}

#[cfg(test)]
mod parse_index_tests {
    use super::*;

    #[test]
    fn reads_a_well_formed_one_entry_index() {
        // count=1, off_size=1, offset=[1,3] (data is 2 bytes), data=[0xAA,0xBB]
        let data = [0x00u8, 0x01, 0x01, 0x01, 0x03, 0xAA, 0xBB];
        let idx = parse_index(&data, 0);
        assert_eq!(idx.count, 1);
        assert_eq!(idx.off_size, 1);
        assert_eq!(idx.offset, vec![1, 3]);
        assert_eq!(idx.data, vec![0xAA, 0xBB]);
    }

    #[test]
    fn reads_an_empty_index() {
        let data = [0x00u8, 0x00, 0x00]; // count=0, off_size=0
        let idx = parse_index(&data, 0);
        assert_eq!(idx.count, 0);
        assert!(idx.offset.is_empty());
        assert!(idx.data.is_empty());
    }

    #[test]
    fn last_offset_of_zero_is_rejected_instead_of_a_4gb_memcpy() {
        // count=1, off_size=1, offset=[1,0] -- the last offset entry is 0,
        // which is invalid per spec (offsets are 1-based and
        // non-decreasing). `offset[count] - 1` must not wrap to 0xFFFFFFFF
        // and copy ~4GB.
        let data = [0x00u8, 0x01, 0x01, 0x01, 0x00];
        let idx = parse_index(&data, 0);
        assert_eq!(idx.count, 0);
        assert!(idx.offset.is_empty());
        assert!(idx.data.is_empty());
    }

    #[test]
    fn truncated_offset_array_is_rejected_instead_of_reading_oob() {
        // count=5, off_size=4, but the table ends right after off_size --
        // the offset array (and everything past it) is missing entirely.
        let data = [0x00u8, 0x05, 0x04];
        let idx = parse_index(&data, 0);
        assert_eq!(idx.count, 0);
        assert!(idx.offset.is_empty());
        assert!(idx.data.is_empty());
    }

    #[test]
    fn data_block_longer_than_the_table_is_rejected_instead_of_reading_oob() {
        // count=1, off_size=1, offset=[1,200] (implying a 199-byte data
        // block) but the table only has 2 more bytes after the offset
        // array -- previously unguarded even when the offsets themselves
        // are internally well-formed (not the wraparound case above).
        let data = [0x00u8, 0x01, 0x01, 0x01, 200u8, 0xAA, 0xBB];
        let idx = parse_index(&data, 0);
        assert_eq!(idx.count, 0);
        assert!(idx.offset.is_empty());
        assert!(idx.data.is_empty());
    }

    #[test]
    fn non_decreasing_offsets_are_required_not_just_the_last_one() {
        // count=2, off_size=1, offset=[1, 5, 3] -- entry 1 (5) is *larger*
        // than entry 2 (3), so the array isn't monotonic even though the
        // final entry (3) alone looks fine. A consumer computing
        // `offset[i + 1] - offset[i]` for the *first* entry's length
        // (5 - 1 = 4) would demand data this index never actually promised
        // -- and one going the other direction (`offset[2] - offset[1]` =
        // 3 - 5, unsigned) is exactly the `get_cff_sid` wraparound this
        // guard exists to close.
        let data = [0x00u8, 0x02, 0x01, 0x01, 0x05, 0x03, 0xAA, 0xBB, 0xCC];
        let idx = parse_index(&data, 0);
        assert_eq!(idx.count, 0);
        assert!(idx.offset.is_empty());
    }

    #[test]
    fn invalid_off_size_is_rejected_instead_of_producing_all_zero_offsets() {
        // off_size must be 1-4; an out-of-range value would otherwise read
        // as an all-zero offset array, whose last entry is 0 -- the same
        // wraparound as above.
        let data = [0x00u8, 0x01, 0x05, 0x00, 0x00];
        let idx = parse_index(&data, 0);
        assert_eq!(idx.count, 0);
    }

    #[test]
    #[cfg_attr(miri, ignore = "needs a genuine 65,536-entry INDEX")]
    fn building_an_index_of_65536_entries_is_an_error() {
        let too_many = new_index_by_callback(65536, (0..65536).map(|_| Buffer::new()));
        assert_eq!(
            build_index(&too_many).unwrap_err(),
            BuildError::TooManyEntries {
                what: "CFF INDEX",
                count: 65536,
                max: 65535
            }
        );
    }

    #[test]
    #[cfg_attr(miri, ignore = "needs a genuine 65,535-entry INDEX")]
    fn an_index_of_65535_entries_can_be_built() {
        let full = new_index_by_callback(65535, (0..65535).map(|_| Buffer::new()));
        let bytes = build_index(&full).unwrap();
        assert_eq!(&bytes.data[..2], &[0xFF, 0xFF]);
    }
}
