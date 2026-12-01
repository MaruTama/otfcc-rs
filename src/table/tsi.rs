//! The VTT (Visual TrueType) source tables `TSI0`–`TSI3`: the hinting
//! sources VTT keeps beside the compiled instructions, carried through
//! dump and build as text.

use crate::font::sfnt::Packet;
use crate::logger::ByteStr;
use crate::support::handle::{
    GlyphHandle, Handle, handle_empty, handle_from_index, handle_from_name,
};
use crate::support::primitives::GlyphId;
use otfcc_binary::Buffer;
use otfcc_binary::{FontReader, ReadError};
use otfcc_json::BuiltValue;
use otfcc_json::JsonType;
use otfcc_json::ParsedValue;

/// What a TSI entry holds: the source of one glyph's program, or of one of
/// the font-wide programs. In the index, the font-wide entries take reserved
/// glyph ids (`prep` 0xFFFA, `cvt` 0xFFFB, reserved 0xFFFC, `fpgm` 0xFFFD).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum TsiEntryType {
    Glyph = 0,
    Fpgm = 1,
    Prep = 2,
    Cvt = 3,
    ReservedFffc = 4,
}
// The glyph ids the index uses for records that are not a glyph's.
const PREP_GID: GlyphId = 0xfffa;
const CVT_GID: GlyphId = 0xfffb;
const RESERVED_GID: GlyphId = 0xfffc;
const FPGM_GID: GlyphId = 0xfffd;
/// The record that separates the glyph entries from the font-wide ones.
const MARKER_GID: GlyphId = 0xfffe;
/// The text offset the marker record carries; it points at no text.
const MARKER_TEXT_OFFSET: u32 = 0xabfc1f34;
impl TsiEntryType {
    /// The glyph id that stands for this entry in the index, or `None` for a
    /// glyph's own entry.
    fn reserved_gid(self) -> Option<GlyphId> {
        match self {
            TsiEntryType::Glyph => None,
            TsiEntryType::Prep => Some(PREP_GID),
            TsiEntryType::Cvt => Some(CVT_GID),
            TsiEntryType::ReservedFffc => Some(RESERVED_GID),
            TsiEntryType::Fpgm => Some(FPGM_GID),
        }
    }
    /// The font-wide entry an index glyph id stands for, if any. The reserved
    /// 0xFFFC entry is not read back.
    fn from_reserved_gid(gid: u16) -> Option<Self> {
        match gid {
            PREP_GID => Some(TsiEntryType::Prep),
            CVT_GID => Some(TsiEntryType::Cvt),
            FPGM_GID => Some(TsiEntryType::Fpgm),
            _ => None,
        }
    }
    /// The key of a font-wide entry in the JSON `extra` object, or `None`
    /// for a glyph's own entry, which goes under `glyphs`.
    fn json_key(self) -> Option<&'static [u8]> {
        match self {
            TsiEntryType::Glyph => None,
            TsiEntryType::Cvt => Some(b"cvt"),
            TsiEntryType::Fpgm => Some(b"fpgm"),
            TsiEntryType::Prep => Some(b"prep"),
            TsiEntryType::ReservedFffc => Some(b"reserved"),
        }
    }
    /// The font-wide entry a JSON `extra` key names. `reserved` is not read
    /// back.
    fn from_json_key(key: &[u8]) -> Option<Self> {
        match key {
            b"cvt" => Some(TsiEntryType::Cvt),
            b"fpgm" => Some(TsiEntryType::Fpgm),
            b"prep" => Some(TsiEntryType::Prep),
            _ => None,
        }
    }
}
/// One entry of a TSI table pair: its kind, the glyph it belongs to (empty
/// for the font-wide entries) and its source text.
#[derive(Clone, Debug)]
pub struct TsiEntry {
    pub kind: TsiEntryType,
    pub glyph: GlyphHandle,
    pub content: Vec<u8>,
}
/// A VTT (Visual TrueType) source table pair: `TSI0`/`TSI1` hold the
/// glyph program sources, `TSI2`/`TSI3` the VTT Talk sources. The first
/// table of a pair is the index, the second the text it points into.
pub type TsiTable = Vec<TsiEntry>;
/// A copy of one entry, for `consolidate/tsi.rs`.
pub(crate) fn tsi_entry_dup(e: &TsiEntry) -> TsiEntry {
    TsiEntry {
        kind: e.kind,
        glyph: e.glyph.clone(),
        content: e.content.clone(),
    }
}
/// The two tables `build_tsi` writes: the index (`TSI0`/`TSI2`) and the
/// text (`TSI1`/`TSI3`). Both are `None` when there is no table to write.
#[derive(Debug)]
pub struct TsiBuildTarget {
    pub index_part: Option<Buffer>,
    pub text_part: Option<Buffer>,
}
/// Whether an index record is read as an entry: in `TSI0` anything but the
/// marker and the reserved record, in `TSI2` only glyph entries (every id
/// below the first reserved one).
#[inline]
fn is_valid_gid(gid: u16, tag_index: u32) -> bool {
    if tag_index == crate::tag::TAG_TSI0 {
        gid != MARKER_GID && gid != RESERVED_GID
    } else {
        gid < PREP_GID
    }
}
// One 8-byte record: gid(u16) + text_length(u16, widened) + text_offset(u32).
// `FontReader::at` + the three field reads only succeed together when the
// full 8 bytes are present, so a trailing partial record (an index length
// that isn't a multiple of 8) is ignored.
#[derive(Debug)]
struct TsiIndexEntry {
    gid: u16,
    text_length: u32,
    text_offset: u32,
}
fn read_tsi_index_entry(index_data: &[u8], idx: u32) -> Result<TsiIndexEntry, ReadError> {
    let mut r = FontReader::new(index_data).at((idx as usize).wrapping_mul(8))?;
    Ok(TsiIndexEntry {
        gid: r.u16()?,
        text_length: u32::from(r.u16()?),
        text_offset: r.u32()?,
    })
}

/// Reads the TSI pair whose index table is `tag_index` and text table is
/// `tag_text`, or `None` if either is missing. Index entries that point
/// outside the text table, have zero length or use a reserved glyph id are
/// skipped. A length of 0x8000 or more means "longer than fits": the text
/// then runs to the next entry's offset, or to the end of the table.
pub fn read_tsi(packet: &Packet, tag_index: u32, tag_text: u32) -> Option<TsiTable> {
    let index_part = packet.pieces.iter().find(|p| p.tag == tag_index)?;
    let text_part = packet.pieces.iter().find(|p| p.tag == tag_text)?;
    let text_len = text_part.data.len() as u32;
    let mut tsi: TsiTable = Vec::new();
    let mut j: u32 = 0;
    while let Ok(entry) = read_tsi_index_entry(&index_part.data, j) {
        if is_valid_gid(entry.gid, tag_index)
            && entry.text_offset < text_len
            && entry.text_length != 0
        {
            let mut predicted_text_length: u32 = text_len.wrapping_sub(entry.text_offset);
            let mut k: u32 = j.wrapping_add(1);
            while let Ok(entry_k) = read_tsi_index_entry(&index_part.data, k) {
                if entry_k.gid != MARKER_GID
                    && entry_k.text_offset < text_len
                    && entry_k.text_offset > entry.text_offset
                {
                    predicted_text_length = entry_k.text_offset.wrapping_sub(entry.text_offset);
                    break;
                } else {
                    k = k.wrapping_add(1);
                }
            }
            let text_length = if entry.text_length >= 0x8000 {
                predicted_text_length
            } else {
                entry.text_length
            };
            // `text_offset < text_len` alone does not imply that
            // `text_offset + text_length <= text_len`. `at` + `peek_bytes`
            // check that the full span fits `text_part`; a declared length
            // that doesn't fit drops this index entry ("corrupted piece,
            // skip it").
            let content = match FontReader::new(&text_part.data)
                .at(entry.text_offset as usize)
                .and_then(|r| r.peek_bytes(text_length as usize))
            {
                Ok(bytes) => bytes.to_vec(),
                Err(_) => {
                    j = j.wrapping_add(1);
                    continue;
                }
            };
            let (kind, glyph) = match TsiEntryType::from_reserved_gid(entry.gid) {
                Some(kind) => (kind, Handle::default()),
                None => (
                    TsiEntryType::Glyph,
                    handle_from_index(entry.gid as GlyphId) as GlyphHandle,
                ),
            };
            tsi.push(TsiEntry {
                kind,
                glyph,
                content,
            });
        }
        j = j.wrapping_add(1);
    }
    Some(tsi)
}
/// Writes `tsi` into `root` under `tag` as `{ "glyphs": { name: text },
/// "extra": { "cvt" | "fpgm" | "prep": text } }` (nothing if `None`).
pub fn dump_tsi(tsi: Option<&TsiTable>, root: &mut BuiltValue, tag: &[u8]) {
    let tsi = match tsi {
        Some(t) => t,
        None => return,
    };
    let stage = crate::logger::stage(ByteStr(tag));
    let entries: &Vec<TsiEntry> = tsi;
    {
        let mut _tsi = BuiltValue::new_object(2);
        let mut _glyphs = BuiltValue::new_object(entries.len());
        for entry in entries.iter() {
            if entry.kind == TsiEntryType::Glyph {
                _glyphs.push_field_bytes_key(
                    &entry.glyph.name,
                    BuiltValue::Str(entry.content.clone()),
                );
            }
        }
        let mut _extra = BuiltValue::new_object(entries.len());
        for entry in entries.iter() {
            if let Some(key) = entry.kind.json_key() {
                _extra.push_field(key, BuiltValue::Str(entry.content.clone()));
            }
        }
        _tsi.push_field(b"glyphs", _glyphs);
        _tsi.push_field(b"extra", _extra);
        root.push_field(tag, _tsi);
        stage.finish();
    }
}
/// Reads the JSON object `tag` written by `dump_tsi`, or `None` if `root`
/// has none. Values that are not strings, and `extra` keys other than
/// `cvt`, `fpgm` and `prep`, are skipped.
pub fn parse_tsi(root: &ParsedValue, tag: &[u8]) -> Option<TsiTable> {
    let _tsi = root.get_typed(tag, JsonType::Object)?;
    let mut tsi: TsiTable = Vec::new();
    let stage = crate::logger::stage(ByteStr(tag));
    if let Some(fields) = _tsi
        .get_typed(b"glyphs", JsonType::Object)
        .and_then(ParsedValue::as_object)
    {
        for (key, _content) in fields {
            let Some(bytes) = _content.as_str_bytes() else {
                continue;
            };
            tsi.push(TsiEntry {
                kind: TsiEntryType::Glyph,
                glyph: handle_from_name(Some(key[..key.len() - 1].to_vec())) as GlyphHandle,
                content: bytes.to_vec(),
            });
        }
    }
    if let Some(fields) = _tsi
        .get_typed(b"extra", JsonType::Object)
        .and_then(ParsedValue::as_object)
    {
        for (key, _content_0) in fields {
            let Some(bytes) = _content_0.as_str_bytes() else {
                continue;
            };
            let Some(kind) = TsiEntryType::from_json_key(&key[..key.len() - 1]) else {
                continue;
            };
            tsi.push(TsiEntry {
                kind,
                glyph: handle_empty() as GlyphHandle,
                content: bytes.to_vec(),
            });
        }
    }
    stage.finish();
    Some(tsi)
}
/// `build_tsi` creates both buffers before it calls `push_tsi_entries`.
const BOTH_PARTS: &str = "build_tsi creates both buffers before pushing entries";
// The glyph id an index record is written with. `entry` is only needed for
// `Glyph`, and `push_tsi_entries` only passes `None` from its `min_n`
// padding loop, which never runs for `Glyph` (`min_n` is 0 there; see
// `build_tsi`'s call sites).
fn propergid(entry: Option<&TsiEntry>, kind: TsiEntryType) -> GlyphId {
    kind.reserved_gid().unwrap_or_else(|| {
        entry
            .expect("a Glyph entry is always passed with its entry")
            .glyph
            .index
    })
}
fn push_tsi_entries(
    target: &mut TsiBuildTarget,
    tsi: &TsiTable,
    kind: TsiEntryType,
    min_n: GlyphId,
) {
    let mut items_pushed: GlyphId = 0 as GlyphId;
    for entry in tsi.iter() {
        if entry.kind != kind {
            continue;
        }
        let length_sofar = target.text_part.as_ref().expect(BOTH_PARTS).pos();
        target
            .text_part
            .as_mut()
            .expect(BOTH_PARTS)
            .write_bytes(&entry.content);
        let length_after = target.text_part.as_ref().expect(BOTH_PARTS).pos();
        let index_part = target.index_part.as_mut().expect(BOTH_PARTS);
        index_part.write_u16be(propergid(Some(entry), kind) as u16);
        if length_after.wrapping_sub(length_sofar) < 0x8000 {
            index_part.write_u16be(length_after.wrapping_sub(length_sofar) as u16);
        } else {
            index_part.write_u16be(0x8000);
        }
        index_part.write_u32be(length_sofar as u32);
        items_pushed = (i32::from(items_pushed) + 1) as GlyphId;
    }
    for _ in items_pushed..min_n {
        let text_pos = target.text_part.as_ref().expect(BOTH_PARTS).pos();
        let index_part = target.index_part.as_mut().expect(BOTH_PARTS);
        index_part.write_u16be(propergid(None, kind) as u16);
        index_part.write_u16be(0);
        index_part.write_u32be(text_pos as u32);
    }
}
/// Writes the index and text tables. The glyph entries come first, then the
/// 0xFFFE marker record, then `prep`, `cvt`, the reserved entry and `fpgm`;
/// each of those four is written at least once, as an empty record if the
/// table has no such entry.
pub fn build_tsi(tsi: Option<&TsiTable>) -> TsiBuildTarget {
    let Some(tsi) = tsi else {
        return TsiBuildTarget {
            index_part: None,
            text_part: None,
        };
    };
    let mut target = TsiBuildTarget {
        index_part: Some(Buffer::new()),
        text_part: Some(Buffer::new()),
    };
    push_tsi_entries(&mut target, tsi, TsiEntryType::Glyph, 0 as GlyphId);
    let index_part = target.index_part.as_mut().expect(BOTH_PARTS);
    index_part.write_u16be(MARKER_GID);
    index_part.write_u16be(0);
    index_part.write_u32be(MARKER_TEXT_OFFSET);
    push_tsi_entries(&mut target, tsi, TsiEntryType::Prep, 1 as GlyphId);
    push_tsi_entries(&mut target, tsi, TsiEntryType::Cvt, 1 as GlyphId);
    push_tsi_entries(&mut target, tsi, TsiEntryType::ReservedFffc, 1 as GlyphId);
    push_tsi_entries(&mut target, tsi, TsiEntryType::Fpgm, 1 as GlyphId);
    target
}

#[cfg(test)]
mod read_tsi_tests {
    use super::*;
    use crate::font::sfnt::PacketPiece;

    // No committed payload has a TSI0/TSI1 (or TSI2/TSI3) pair (checked by
    // hand against every tests/payload/*.ttf), so this module is the only
    // coverage of the reader.

    fn index_record(gid: u16, text_length: u16, text_offset: u32) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&gid.to_be_bytes());
        b.extend_from_slice(&text_length.to_be_bytes());
        b.extend_from_slice(&text_offset.to_be_bytes());
        b
    }

    fn packet(index_data: Vec<u8>, text_data: Vec<u8>) -> Packet {
        Packet {
            sfnt_version: 0,
            num_tables: 2,
            search_range: 0,
            entry_selector: 0,
            range_shift: 0,
            pieces: vec![
                PacketPiece {
                    tag: crate::tag::TAG_TSI0,
                    check_sum: 0,
                    offset: 0,
                    length: index_data.len() as u32,
                    data: index_data,
                },
                PacketPiece {
                    tag: crate::tag::TAG_TSI1,
                    check_sum: 0,
                    offset: 0,
                    length: text_data.len() as u32,
                    data: text_data,
                },
            ],
        }
    }

    fn read(index_data: Vec<u8>, text_data: Vec<u8>) -> TsiTable {
        let p = packet(index_data, text_data);
        read_tsi(&p, crate::tag::TAG_TSI0, crate::tag::TAG_TSI1).unwrap()
    }

    #[test]
    fn declared_length_resolves_content_directly() {
        let index = index_record(9, 3, 0);
        let tsi = read(index, b"ABC".to_vec());
        assert_eq!(tsi.len(), 1);
        assert_eq!(tsi[0].kind, TsiEntryType::Glyph);
        assert_eq!(tsi[0].glyph.index, 9);
        assert_eq!(tsi[0].content, b"ABC");
    }

    #[test]
    fn sentinel_length_is_predicted_from_the_next_entrys_offset() {
        // Entry 0: gid 1, text_length = 0x8000 ("compute it"), offset 0.
        // Entry 1: gid 2, text_length 1, offset 5.
        // Entry 0's predicted length must come from entry 1's offset (5),
        // not from "rest of the buffer" (10).
        let mut index = index_record(1, 0x8000, 0);
        index.extend(index_record(2, 1, 5));
        let tsi = read(index, b"0123456789".to_vec());
        assert_eq!(tsi.len(), 2);
        assert_eq!(tsi[0].content, b"01234");
        assert_eq!(tsi[1].content, b"5");
    }

    #[test]
    fn sentinel_length_falls_back_to_the_rest_of_the_buffer_with_no_next_entry() {
        let index = index_record(1, 0x8000, 2);
        let tsi = read(index, b"ABCDEF".to_vec());
        assert_eq!(tsi[0].content, b"CDEF"); // offset 2 to the end
    }

    #[test]
    fn trailing_partial_index_record_is_dropped_not_read_oob() {
        // One full 8-byte record, then 3 stray bytes -- not a full second
        // record. Reading the partial record would run 5 bytes past the
        // (8+3)-byte index buffer.
        let mut index = index_record(9, 2, 0);
        index.extend_from_slice(&[0xAA, 0xBB, 0xCC]);
        let tsi = read(index, b"AB".to_vec());
        assert_eq!(tsi.len(), 1);
        assert_eq!(tsi[0].content, b"AB");
    }

    #[test]
    fn declared_length_longer_than_the_text_part_is_dropped_not_read_oob() {
        // A declared (non-sentinel) text_length that runs past text_part's
        // real length: text_offset(0) < text_len(2), but 0 + 100 > 2.
        let index = index_record(9, 100, 0);
        let tsi = read(index, b"AB".to_vec());
        assert!(tsi.is_empty());
    }

    #[test]
    fn text_offset_past_the_text_part_is_skipped() {
        // An out-of-range text_offset (`text_offset >= text_part.length`).
        let index = index_record(9, 1, 5);
        let tsi = read(index, b"AB".to_vec());
        assert!(tsi.is_empty());
    }

    #[test]
    fn zero_length_entry_is_skipped() {
        let index = index_record(9, 0, 0);
        let tsi = read(index, b"AB".to_vec());
        assert!(tsi.is_empty());
    }

    #[test]
    fn special_gids_map_to_their_reserved_entry_types() {
        for (gid, expected) in [
            (65530u16, TsiEntryType::Prep),
            (65531u16, TsiEntryType::Cvt),
            (65533u16, TsiEntryType::Fpgm),
        ] {
            let index = index_record(gid, 1, 0);
            let tsi = read(index, b"X".to_vec());
            assert_eq!(tsi[0].kind, expected, "gid {gid}");
        }
    }

    #[test]
    fn empty_index_table_produces_no_entries() {
        let tsi = read(Vec::new(), Vec::new());
        assert!(tsi.is_empty());
    }
}
