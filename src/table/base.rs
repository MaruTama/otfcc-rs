use crate::font::sfnt::Packet;
use crate::support::primitives::{Pos, TableId};
use otfcc_binary::Buffer;
use otfcc_binary::bk::block::{BkBlock, BkCell, BkCellType, bk_int, bk_new_block, bk_ptr, bk_push};
use otfcc_binary::bk::graph::bk_build_block;
use otfcc_binary::{FontReader, ReadError};
use otfcc_json::BuiltValue;
use otfcc_json::JsonType;
use otfcc_json::ParsedValue;

/// A baseline coordinate: the baseline named by `tag` (such as `ideo` or
/// `romn`) sits at `coordinate`.
#[derive(Copy, Clone, Debug)]
pub struct BaseValue {
    pub tag: u32,
    pub coordinate: Pos,
}
/// How far glyphs reach below and above the baseline. Either end may be
/// absent, which leaves that end to the font's own metrics.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extent {
    pub min: Option<Pos>,
    pub max: Option<Pos>,
}
/// A MinMax table: the extent of a script or of one of its languages, and
/// the extents that replace it while a feature is on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MinMax {
    pub extent: Extent,
    pub features: Vec<(u32, Extent)>,
}
/// The baselines and extents of one script: the script `tag`, its default
/// baseline, the coordinate of each baseline it defines, its extent, and
/// the extent of each language that has its own.
#[derive(Debug, Default)]
pub struct BaseScriptEntry {
    pub tag: u32,
    pub default_baseline_tag: u32,
    pub base_values: Vec<BaseValue>,
    pub default_min_max: Option<MinMax>,
    pub languages: Vec<(u32, MinMax)>,
}
/// One direction's baseline data: one entry per script.
#[derive(Debug)]
pub struct BaseAxis {
    pub entries: Vec<BaseScriptEntry>,
}
/// The `BASE` table: baseline data for the horizontal and the vertical axis,
/// either of which may be absent.
#[derive(Debug)]
pub struct BaseTable {
    pub horizontal: Option<Box<BaseAxis>>,
    pub vertical: Option<Box<BaseAxis>>,
}
/// The distinct baseline tags used by an axis, collected when building it.
#[derive(Debug)]
pub struct BaseTagList {
    pub items: Vec<u32>,
}
/// The most baseline, MinMax, language and feature records read from one
/// `BASE` table. Offsets may point at one table many times over, so the
/// counts in a small table can multiply without bound; no real table comes
/// near this.
const MAX_RECORDS: usize = 65536;

/// The records that may still be read: `None` once the table has asked for
/// more than `MAX_RECORDS`.
struct RecordBudget {
    left: Option<usize>,
}
impl RecordBudget {
    fn new() -> Self {
        RecordBudget {
            left: Some(MAX_RECORDS),
        }
    }
    /// Takes `n` records; `false`, with a warning the first time, once the
    /// table has asked for more than there are.
    fn take(&mut self, n: usize) -> bool {
        let Some(left) = self.left else {
            return false;
        };
        self.left = left.checked_sub(n);
        if self.left.is_none() {
            tracing::warn!(
                "[BASE] The table has more than {MAX_RECORDS} baseline and extent records. The rest are dropped."
            );
        }
        self.left.is_some()
    }
}
fn read_base_value(data: &[u8], offset: usize) -> i16 {
    FontReader::new(data)
        .at(offset)
        .and_then(|mut r| {
            r.skip(2)?;
            r.i16()
        })
        .unwrap_or(0)
}
/// Reads a BaseScript at `offset` into `(default_baseline_tag,
/// base_values)`; `(0, empty)` if any check fails.
///
/// `offset`, and every offset derived from it, is a `usize`: two `u16`
/// offsets added together can pass 65535, and narrowing the sum back to
/// `u16` would wrap it to the wrong place.
fn read_base_script(
    data: &[u8],
    offset: usize,
    base_tag_list: &[u32],
    n_base_tags: u16,
    budget: &mut RecordBudget,
) -> (u32, Vec<BaseValue>) {
    let Ok(mut r) = FontReader::new(data).at(offset) else {
        return (0, Vec::new());
    };
    let Ok(base_values_rel) = r.u16() else {
        return (0, Vec::new());
    };
    if base_values_rel == 0 {
        return (0, Vec::new());
    }
    let base_values_offset = offset + base_values_rel as usize;
    let Ok(mut r2) = FontReader::new(data).at(base_values_offset) else {
        return (0, Vec::new());
    };
    let Ok(default_index_raw) = r2.u16() else {
        return (0, Vec::new());
    };
    // An axis without a BaseTagList has no tag for a baseline to be of.
    if n_base_tags == 0 {
        return (0, Vec::new());
    }
    let default_index = (default_index_raw % n_base_tags) as usize;
    let default_baseline_tag: u32 = base_tag_list[default_index];
    let Ok(base_values_count) = r2.u16() else {
        return (0, Vec::new());
    };
    if base_values_count != n_base_tags {
        return (0, Vec::new());
    }
    if r2.require_room(base_values_count as usize, 2).is_err() {
        return (0, Vec::new());
    }
    if !budget.take(base_values_count as usize) {
        return (0, Vec::new());
    }
    let mut base_values: Vec<BaseValue> = Vec::with_capacity(base_values_count as usize);
    for j in 0..base_values_count {
        let tag = base_tag_list[j as usize];
        let val_offset = r2
            .u16()
            .expect("require_room above covered one u16 per base value");
        let coordinate = if val_offset != 0 {
            Pos::from(read_base_value(
                data,
                base_values_offset + val_offset as usize,
            ))
        } else {
            0.0
        };
        base_values.push(BaseValue { tag, coordinate });
    }
    (default_baseline_tag, base_values)
}
/// Reads the coordinate of the BaseCoord `rel` bytes into the table at
/// `table`; `None` when the offset is NULL or the table does not reach that far.
fn read_base_coord(data: &[u8], table: usize, rel: u16) -> Option<Pos> {
    if rel == 0 {
        return None;
    }
    let mut r = FontReader::new(data).at(table + rel as usize).ok()?;
    r.skip(2).ok()?;
    r.i16().ok().map(Pos::from)
}
/// Reads the MinMax table at `offset`; `None` when it is cut short.
fn read_min_max(data: &[u8], offset: usize, budget: &mut RecordBudget) -> Option<MinMax> {
    let mut r = FontReader::new(data).at(offset).ok()?;
    let min_rel = r.u16().ok()?;
    let max_rel = r.u16().ok()?;
    let n_features = r.u16().ok()? as usize;
    r.require_room(n_features, 8).ok()?;
    let mut min_max = MinMax {
        extent: Extent {
            min: read_base_coord(data, offset, min_rel),
            max: read_base_coord(data, offset, max_rel),
        },
        features: Vec::new(),
    };
    if !budget.take(1 + n_features) {
        return Some(min_max);
    }
    for _ in 0..n_features {
        const COVERED: &str = "require_room above covered an 8-byte record per feature";
        let tag = r.u32().expect(COVERED);
        let min_rel = r.u16().expect(COVERED);
        let max_rel = r.u16().expect(COVERED);
        min_max.features.push((
            tag,
            Extent {
                min: read_base_coord(data, offset, min_rel),
                max: read_base_coord(data, offset, max_rel),
            },
        ));
    }
    Some(min_max)
}
/// Reads what a BaseScript at `offset` holds besides its baselines: the
/// script's own MinMax and the MinMax of each language.
fn read_script_extents(
    data: &[u8],
    offset: usize,
    budget: &mut RecordBudget,
) -> (Option<MinMax>, Vec<(u32, MinMax)>) {
    let mut languages = Vec::new();
    let Ok(mut r) = FontReader::new(data).at(offset) else {
        return (None, languages);
    };
    // The first field is the BaseValues offset, which `read_base_script`
    // reads.
    let (Ok(()), Ok(default_rel), Ok(n_languages)) = (r.skip(2), r.u16(), r.u16()) else {
        return (None, languages);
    };
    let default_min_max = (default_rel != 0)
        .then(|| read_min_max(data, offset + default_rel as usize, budget))
        .flatten();
    if r.require_room(n_languages as usize, 6).is_err() || !budget.take(n_languages as usize) {
        return (default_min_max, languages);
    }
    for _ in 0..n_languages {
        const COVERED: &str = "require_room above covered a 6-byte record per language";
        let tag = r.u32().expect(COVERED);
        let rel = r.u16().expect(COVERED);
        if rel == 0 {
            continue;
        }
        if let Some(min_max) = read_min_max(data, offset + rel as usize, budget) {
            languages.push((tag, min_max));
        }
    }
    (default_min_max, languages)
}
/// Reads a BaseAxis; `None` if any of the format checks fail. Offsets stay
/// `usize` for the same reason as in `read_base_script`.
///
/// An axis need not name any baseline: its BaseTagList offset may be NULL,
/// and its scripts then carry extents only.
fn read_axis(data: &[u8], offset: usize, budget: &mut RecordBudget) -> Option<Box<BaseAxis>> {
    let mut r = FontReader::new(data).at(offset).ok()?;
    let base_tag_list_rel = r.u16().ok()?;
    let base_script_list_rel = r.u16().ok()?;
    if base_script_list_rel == 0 {
        return None;
    }
    let mut base_tag_list: Vec<u32> = Vec::new();
    if base_tag_list_rel != 0 {
        let mut tl = FontReader::new(data)
            .at(offset + base_tag_list_rel as usize)
            .ok()?;
        let n_base_tags = tl.u16().ok()?;
        tl.require_room(n_base_tags as usize, 4).ok()?;
        for _ in 0..n_base_tags {
            base_tag_list.push(
                tl.u32()
                    .expect("require_room above covered one u32 per base tag"),
            );
        }
    }
    let n_base_tags = base_tag_list.len() as u16;
    let base_script_list_offset = offset + base_script_list_rel as usize;
    let mut sl = FontReader::new(data).at(base_script_list_offset).ok()?;
    let n_base_scripts = sl.u16().ok()?;
    sl.require_room(n_base_scripts as usize, 6).ok()?;
    let mut entries: Vec<BaseScriptEntry> = Vec::with_capacity(n_base_scripts as usize);
    for _ in 0..n_base_scripts {
        let tag = sl
            .u32()
            .expect("require_room above covered a 6-byte record per script");
        let base_script_rel = sl
            .u16()
            .expect("require_room above covered a 6-byte record per script");
        if base_script_rel != 0 {
            let script_offset = base_script_list_offset + base_script_rel as usize;
            let (default_baseline_tag, base_values) =
                read_base_script(data, script_offset, &base_tag_list, n_base_tags, budget);
            let (default_min_max, languages) = read_script_extents(data, script_offset, budget);
            entries.push(BaseScriptEntry {
                tag,
                default_baseline_tag,
                base_values,
                default_min_max,
                languages,
            });
        } else {
            entries.push(BaseScriptEntry {
                tag,
                ..Default::default()
            });
        }
    }
    Some(Box::new(BaseAxis { entries }))
}
/// `decode_base`'s own (horizontal, vertical) axis pair -- named once so the
/// return type isn't spelled out twice (its own signature and every match
/// arm's destructuring stay tuple-shaped either way, so no call site needs
/// updating).
type BaseAxisPair = (Option<Box<BaseAxis>>, Option<Box<BaseAxis>>);
fn decode_base(data: &[u8]) -> Result<BaseAxisPair, ReadError> {
    let mut r = FontReader::new(data);
    r.skip(4)?; // majorVersion(2) + minorVersion(2), unused
    let offset_h = r.u16()?;
    let offset_v = r.u16()?;
    let mut budget = RecordBudget::new();
    let horizontal = (offset_h != 0)
        .then(|| read_axis(data, offset_h as usize, &mut budget))
        .flatten();
    let vertical = (offset_v != 0)
        .then(|| read_axis(data, offset_v as usize, &mut budget))
        .flatten();
    Ok((horizontal, vertical))
}
/// Reads the `BASE` table from `packet`, or `None` if it is missing or
/// malformed.
pub fn read_base(packet: &Packet) -> Option<Box<BaseTable>> {
    let table = packet
        .pieces
        .iter()
        .find(|p| p.tag == crate::tag::TAG_BASE)?;
    let (horizontal, vertical) = match decode_base(&table.data) {
        Ok(parsed) => parsed,
        Err(_) => {
            tracing::warn!("Table 'BASE' Corrupted");
            return None;
        }
    };
    Some(Box::new(BaseTable {
        horizontal,
        vertical,
    }))
}
/// Adds `"min"` and `"max"` to `object`, each only when the extent has it.
fn push_extent(object: &mut BuiltValue, extent: &Extent) {
    if let Some(min) = extent.min {
        object.push_field(b"min", BuiltValue::position(min));
    }
    if let Some(max) = extent.max {
        object.push_field(b"max", BuiltValue::position(max));
    }
}
fn min_max_to_json(min_max: &MinMax) -> BuiltValue {
    let mut object = BuiltValue::new_object(3);
    push_extent(&mut object, &min_max.extent);
    if !min_max.features.is_empty() {
        let mut features = BuiltValue::new_object(min_max.features.len());
        for (tag, extent) in &min_max.features {
            let mut feature = BuiltValue::new_object(2);
            push_extent(&mut feature, extent);
            features.push_tag(*tag, feature);
        }
        object.push_field(b"features", features);
    }
    object
}
fn axis_to_json(axis: &BaseAxis) -> BuiltValue {
    let mut _axis = BuiltValue::new_object(axis.entries.len());
    for entry in axis.entries.iter() {
        if entry.tag != 0 {
            let mut _entry = BuiltValue::new_object(3);
            if entry.default_baseline_tag != 0 {
                let tag_bytes: [u8; 4] = [
                    ((entry.default_baseline_tag & 0xff000000u32) >> 24) as u8,
                    ((entry.default_baseline_tag & 0xff0000u32) >> 16) as u8,
                    ((entry.default_baseline_tag & 0xff00u32) >> 8) as u8,
                    (entry.default_baseline_tag & 0xffu32) as u8,
                ];
                _entry.push_field(b"defaultBaseline", BuiltValue::Str(tag_bytes.to_vec()));
            }
            let mut _values = BuiltValue::new_object(entry.base_values.len());
            for bv in entry.base_values.iter() {
                if bv.tag != 0 {
                    _values.push_tag(bv.tag, BuiltValue::position(bv.coordinate));
                }
            }
            _entry.push_field(b"baselines", _values);
            if let Some(min_max) = &entry.default_min_max {
                _entry.push_field(b"minMax", min_max_to_json(min_max));
            }
            if !entry.languages.is_empty() {
                let mut languages = BuiltValue::new_object(entry.languages.len());
                for (tag, min_max) in &entry.languages {
                    languages.push_tag(*tag, min_max_to_json(min_max));
                }
                _entry.push_field(b"languages", languages);
            }
            _axis.push_tag(entry.tag, _entry);
        }
    }
    _axis
}
/// Writes `base` into `root` as the JSON `BASE` object (nothing if `None`).
pub fn dump_base(base: Option<&BaseTable>, root: &mut BuiltValue) {
    let Some(base) = base else { return };
    let stage = crate::logger::stage("BASE");
    {
        let mut _base = BuiltValue::new_object(2);
        if let Some(horizontal) = base.horizontal.as_deref() {
            _base.push_field(b"horizontal", axis_to_json(horizontal));
        }
        if let Some(vertical) = base.vertical.as_deref() {
            _base.push_field(b"vertical", axis_to_json(vertical));
        }
        root.push_field(b"BASE", _base);
        stage.finish();
    }
}
/// Returns `(default_baseline_tag, base_values)`, the JSON-side twin of
/// `read_base_script`.
fn base_script_from_json(sr: Option<&ParsedValue>) -> (u32, Vec<BaseValue>) {
    let default_baseline_tag = str2tag(sr.and_then(|v| v.get_bytes(b"defaultBaseline")));
    let Some(basevalues) = sr.and_then(|v| v.get_typed(b"baselines", JsonType::Object)) else {
        return (default_baseline_tag, Vec::new());
    };
    let fields = basevalues
        .as_object()
        .expect("get_typed returned an Object");
    let mut base_values: Vec<BaseValue> = Vec::with_capacity(fields.len());
    for (key, val) in fields {
        base_values.push(BaseValue {
            tag: str2tag(Some(&key[..key.len() - 1])),
            coordinate: val.as_num().unwrap_or(0.0) as Pos,
        });
    }
    (default_baseline_tag, base_values)
}
fn extent_from_json(object: &ParsedValue) -> Extent {
    let end = |key: &[u8]| object.get(key).and_then(|v| v.as_num()).map(|n| n as Pos);
    Extent {
        min: end(b"min"),
        max: end(b"max"),
    }
}
/// Reads an object keyed by tag whose values are objects, such as
/// `"features"` or `"languages"`, sorted by tag as the table lists them.
fn tagged_objects<T>(
    object: Option<&ParsedValue>,
    parse: impl Fn(&ParsedValue) -> T,
) -> Vec<(u32, T)> {
    let mut items: Vec<(u32, T)> = Vec::new();
    if let Some(fields) = object.and_then(|v| v.as_object()) {
        for (key, val) in fields {
            if val.as_object().is_some() {
                items.push((str2tag(Some(&key[..key.len() - 1])), parse(val)));
            }
        }
    }
    items.sort_by_key(|item| item.0);
    items
}
/// Reads a `"minMax"` object, or the same shape under a language tag.
fn min_max_from_json(object: &ParsedValue) -> MinMax {
    MinMax {
        extent: extent_from_json(object),
        features: tagged_objects(
            object.get_typed(b"features", JsonType::Object),
            extent_from_json,
        ),
    }
}
/// `entries` gets only the object-typed values, then is sorted by tag
/// (stably).
fn axis_from_json(axis: Option<&ParsedValue>) -> Option<Box<BaseAxis>> {
    let axis = axis?;
    let mut entries: Vec<BaseScriptEntry> = Vec::new();
    if let Some(fields) = axis.as_object() {
        for (key, val) in fields {
            if val.as_object().is_some() {
                let tag = str2tag(Some(&key[..key.len() - 1]));
                let (default_baseline_tag, base_values) = base_script_from_json(Some(val));
                let default_min_max = val
                    .get_typed(b"minMax", JsonType::Object)
                    .map(min_max_from_json);
                let languages = tagged_objects(
                    val.get_typed(b"languages", JsonType::Object),
                    min_max_from_json,
                );
                entries.push(BaseScriptEntry {
                    tag,
                    default_baseline_tag,
                    base_values,
                    default_min_max,
                    languages,
                });
            }
        }
    }
    entries.sort_by_key(|e| e.tag);
    Some(Box::new(BaseAxis { entries }))
}
/// Reads a `BASE` table from the JSON `root`, or `None` if it has none.
pub fn parse_base(root: &ParsedValue) -> Option<Box<BaseTable>> {
    let mut base: Option<Box<BaseTable>> = None;
    let table = root.get_typed(b"BASE", JsonType::Object);
    if let Some(table) = table {
        let stage = crate::logger::stage("BASE");
        {
            let horizontal = axis_from_json(table.get_typed(b"horizontal", JsonType::Object));
            let vertical = axis_from_json(table.get_typed(b"vertical", JsonType::Object));
            base = Some(Box::new(BaseTable {
                horizontal,
                vertical,
            }));
            stage.finish();
        }
    }
    base
}
/// An offset to a format 1 BaseCoord, or NULL for an end the extent lacks.
fn base_coord_to_bk(end: Option<Pos>) -> BkCell {
    bk_ptr(
        BkCellType::P16,
        end.map(|coordinate| {
            bk_new_block(vec![
                bk_int(BkCellType::B16, 1),
                bk_int(BkCellType::B16, i32::from(coordinate as i16) as u32),
            ])
        }),
    )
}
fn min_max_to_bk(min_max: &MinMax) -> BkBlock {
    let mut block = bk_new_block(vec![
        base_coord_to_bk(min_max.extent.min),
        base_coord_to_bk(min_max.extent.max),
        bk_int(BkCellType::B16, min_max.features.len() as u32),
    ]);
    for (tag, extent) in &min_max.features {
        bk_push(
            &mut block,
            vec![
                bk_int(BkCellType::B32, *tag),
                base_coord_to_bk(extent.min),
                base_coord_to_bk(extent.max),
            ],
        );
    }
    block
}
/// Lays out one axis as a block graph node, ready to be linked into the table.
pub fn axis_to_bk(axis: &BaseAxis) -> BkBlock {
    let mut taglist: BaseTagList = BaseTagList { items: Vec::new() };
    for entry in axis.entries.iter() {
        if entry.default_baseline_tag != 0 && !taglist.items.contains(&entry.default_baseline_tag) {
            taglist.items.push(entry.default_baseline_tag);
        }
        for bv in entry.base_values.iter() {
            if !taglist.items.contains(&bv.tag) {
                taglist.items.push(bv.tag);
            }
        }
    }
    taglist.items.sort();
    let mut base_tag_list: BkBlock = bk_new_block(vec![bk_int(
        BkCellType::B16,
        (taglist.items.len() as i32) as u32,
    )]);
    for &tag in taglist.items.iter() {
        bk_push(&mut base_tag_list, vec![bk_int(BkCellType::B32, tag)]);
    }
    let mut base_script_list: BkBlock = bk_new_block(vec![bk_int(
        BkCellType::B16,
        (axis.entries.len() as i32) as u32,
    )]);
    for entry_0 in axis.entries.iter() {
        let mut base_values: BkBlock = bk_new_block(Vec::new());
        // A default baseline tag missing from `taglist` (not expected, since
        // every default tag was added above) falls back to index 0.
        let default_index = taglist
            .items
            .iter()
            .position(|&t| t == entry_0.default_baseline_tag)
            .unwrap_or(0) as TableId;
        bk_push(
            &mut base_values,
            vec![bk_int(BkCellType::B16, u32::from(default_index))],
        );
        bk_push(
            &mut base_values,
            vec![bk_int(BkCellType::B16, (taglist.items.len() as i32) as u32)],
        );
        for &tag in taglist.items.iter() {
            let found_index = entry_0.base_values.iter().position(|bv| bv.tag == tag);
            if let Some(found_index) = found_index {
                bk_push(
                    &mut base_values,
                    vec![bk_ptr(
                        BkCellType::P16,
                        Some(bk_new_block(vec![
                            bk_int(BkCellType::B16, 1),
                            bk_int(
                                BkCellType::B16,
                                i32::from(entry_0.base_values[found_index].coordinate as i16)
                                    as u32,
                            ),
                        ])),
                    )],
                );
            } else {
                bk_push(
                    &mut base_values,
                    vec![bk_ptr(
                        BkCellType::P16,
                        Some(bk_new_block(vec![
                            bk_int(BkCellType::B16, 1),
                            bk_int(BkCellType::B16, 0),
                        ])),
                    )],
                );
            }
        }
        // A script with no baseline data has a NULL BaseValues offset,
        // rather than a table setting every baseline to 0.
        let has_values = entry_0.default_baseline_tag != 0 || !entry_0.base_values.is_empty();
        let mut script_record: BkBlock = bk_new_block(vec![
            bk_ptr(BkCellType::P16, has_values.then_some(base_values)),
            bk_ptr(
                BkCellType::P16,
                entry_0.default_min_max.as_ref().map(min_max_to_bk),
            ),
            bk_int(BkCellType::B16, entry_0.languages.len() as u32),
        ]);
        for (tag, min_max) in &entry_0.languages {
            bk_push(
                &mut script_record,
                vec![
                    bk_int(BkCellType::B32, *tag),
                    bk_ptr(BkCellType::P16, Some(min_max_to_bk(min_max))),
                ],
            );
        }
        bk_push(
            &mut base_script_list,
            vec![
                bk_int(BkCellType::B32, entry_0.tag),
                bk_ptr(BkCellType::P16, Some(script_record)),
            ],
        );
    }
    // An axis that names no baseline has a NULL BaseTagList offset.
    bk_new_block(vec![
        bk_ptr(
            BkCellType::P16,
            (!taglist.items.is_empty()).then_some(base_tag_list),
        ),
        bk_ptr(BkCellType::P16, Some(base_script_list)),
    ])
}
/// Builds the binary `BASE` table, or `None` if `base` is `None`.
pub fn build_base(base: Option<&BaseTable>) -> Option<Buffer> {
    let base = base?;
    let horizontal_bk = base.horizontal.as_deref().map(axis_to_bk);
    let vertical_bk = base.vertical.as_deref().map(axis_to_bk);
    let root: BkBlock = bk_new_block(vec![
        bk_int(BkCellType::B32, 0x10000),
        bk_ptr(BkCellType::P16, horizontal_bk),
        bk_ptr(BkCellType::P16, vertical_bk),
    ]);
    Some(bk_build_block(root))
}
#[inline]
fn str2tag(tags: Option<&[u8]>) -> u32 {
    let Some(tags) = tags else {
        return 0;
    };
    let mut tag: u32 = 0;
    let mut len: u8 = 0;
    for &b in tags.iter().take(4) {
        tag = tag << 8 | u32::from(b);
        len = len.wrapping_add(1);
    }
    for _ in len..4_u8 {
        tag = tag << 8 | ' ' as i32 as u32;
    }
    tag
}

#[cfg(test)]
mod parse_base_tests {
    use super::*;

    const HANG: u32 = 0x68616e67; // "hang"

    // header(8) + axis(4) + tag list(6, one tag) + script list(8, one
    // record) + script table(2) + base values(6, one coord) + coord(4)
    fn well_formed_base_table() -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&0u16.to_be_bytes()); // majorVersion
        b.extend_from_slice(&1u16.to_be_bytes()); // minorVersion
        b.extend_from_slice(&8u16.to_be_bytes()); // HorizAxisOffset
        b.extend_from_slice(&0u16.to_be_bytes()); // VertAxisOffset (none)
        // Axis table @8
        b.extend_from_slice(&4u16.to_be_bytes()); // BaseTagListOffset (rel to 8)
        b.extend_from_slice(&10u16.to_be_bytes()); // BaseScriptListOffset (rel to 8)
        // BaseTagList @12
        b.extend_from_slice(&1u16.to_be_bytes()); // BaseTagCount
        b.extend_from_slice(&HANG.to_be_bytes());
        // BaseScriptList @18
        b.extend_from_slice(&1u16.to_be_bytes()); // BaseScriptCount
        b.extend_from_slice(&HANG.to_be_bytes()); // BaseScriptTag
        b.extend_from_slice(&8u16.to_be_bytes()); // BaseScriptOffset (rel to 18)
        // BaseScript table @26
        b.extend_from_slice(&2u16.to_be_bytes()); // BaseValuesOffset (rel to 26)
        // BaseValues table @28
        b.extend_from_slice(&0u16.to_be_bytes()); // DefaultIndex
        b.extend_from_slice(&1u16.to_be_bytes()); // BaseCoordCount
        b.extend_from_slice(&6u16.to_be_bytes()); // BaseCoordOffset[0] (rel to 28)
        // BaseCoord @34
        b.extend_from_slice(&1u16.to_be_bytes()); // format (unread, format-agnostic)
        b.extend_from_slice(&500i16.to_be_bytes()); // Coordinate
        b
    }

    #[test]
    fn well_formed_table_reads_the_horizontal_axis() {
        let data = well_formed_base_table();
        let (horizontal, vertical) = decode_base(&data).unwrap();
        assert!(vertical.is_none());
        let axis = horizontal.unwrap();
        assert_eq!(axis.entries.len(), 1);
        assert_eq!(axis.entries[0].tag, HANG);
        assert_eq!(axis.entries[0].default_baseline_tag, HANG);
        assert_eq!(axis.entries[0].base_values.len(), 1);
        assert_eq!(axis.entries[0].base_values[0].tag, HANG);
        assert_eq!(axis.entries[0].base_values[0].coordinate, 500.0);
    }

    #[test]
    fn truncated_header_errs_instead_of_reading_oob() {
        assert!(decode_base(&well_formed_base_table()[..6]).is_err());
    }

    #[test]
    fn zero_axis_offset_is_absent_not_an_error() {
        let mut data = well_formed_base_table();
        data[4..6].copy_from_slice(&0u16.to_be_bytes()); // HorizAxisOffset = 0
        let (horizontal, vertical) = decode_base(&data).unwrap();
        assert!(horizontal.is_none());
        assert!(vertical.is_none());
    }

    // An axis may name no baseline and still list scripts, for their
    // extents.
    #[test]
    fn an_axis_without_base_tags_keeps_its_scripts() {
        for null_offset in [false, true] {
            let mut data = well_formed_base_table();
            if null_offset {
                data[8..10].copy_from_slice(&0u16.to_be_bytes()); // BaseTagListOffset
            } else {
                data[12..14].copy_from_slice(&0u16.to_be_bytes()); // BaseTagCount
            }
            let (horizontal, _) = decode_base(&data).unwrap();
            let entries = horizontal.unwrap().entries;
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].tag, HANG);
            assert!(entries[0].base_values.is_empty());
        }
    }

    // Offsets may point at one table many times over: here 300 scripts
    // share one BaseScript, whose 300 languages share one MinMax, which
    // asks for 180,000 records from a table of under 4 KB.
    #[test]
    #[cfg_attr(miri, ignore = "reads 65,536 records")]
    fn records_reached_many_times_over_are_read_up_to_the_budget() {
        const N: u16 = 300;
        let mut b = Vec::new();
        b.extend_from_slice(&[0, 1, 0, 0]); // version 1.0
        b.extend_from_slice(&8u16.to_be_bytes()); // HorizAxisOffset
        b.extend_from_slice(&0u16.to_be_bytes()); // VertAxisOffset
        // Axis @8
        b.extend_from_slice(&0u16.to_be_bytes()); // BaseTagListOffset: NULL
        b.extend_from_slice(&4u16.to_be_bytes()); // BaseScriptListOffset
        // BaseScriptList @12: every record points at the one BaseScript
        let script_rel = 2 + 6 * N;
        b.extend_from_slice(&N.to_be_bytes());
        for _ in 0..N {
            b.extend_from_slice(b"latn");
            b.extend_from_slice(&script_rel.to_be_bytes());
        }
        // BaseScript: every language points at the one MinMax
        let min_max_rel = 6 + 6 * N;
        b.extend_from_slice(&0u16.to_be_bytes()); // BaseValuesOffset: NULL
        b.extend_from_slice(&0u16.to_be_bytes()); // DefaultMinMaxOffset: NULL
        b.extend_from_slice(&N.to_be_bytes());
        for _ in 0..N {
            b.extend_from_slice(b"TRK ");
            b.extend_from_slice(&min_max_rel.to_be_bytes());
        }
        // MinMax: a max only
        b.extend_from_slice(&0u16.to_be_bytes()); // MinCoordOffset: NULL
        b.extend_from_slice(&6u16.to_be_bytes()); // MaxCoordOffset
        b.extend_from_slice(&0u16.to_be_bytes()); // FeatMinMaxCount
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&950i16.to_be_bytes());

        let (horizontal, _) = decode_base(&b).unwrap();
        let entries = horizontal.unwrap().entries;
        assert_eq!(entries.len(), usize::from(N));
        assert_eq!(entries[0].languages.len(), usize::from(N));
        assert_eq!(entries[0].languages[0].1.extent.max, Some(950.0));
        assert!(entries[usize::from(N) - 1].languages.is_empty());
        let read: usize = entries.iter().map(|e| e.languages.len()).sum();
        assert!(read <= MAX_RECORDS, "{read}");
    }

    // Offsets may overlap: a table filled with one 16-bit value X has X
    // scripts, each reading X baselines (#764). The baselines read are
    // bounded like the extent records.
    #[test]
    #[cfg_attr(miri, ignore = "reads 65,536 records")]
    fn baselines_reached_many_times_over_are_read_up_to_the_budget() {
        const X: u16 = 0x400;
        let mut b = Vec::new();
        b.extend_from_slice(&[0, 1, 0, 0]); // version 1.0
        b.extend_from_slice(&8u16.to_be_bytes()); // HorizAxisOffset
        b.extend_from_slice(&0u16.to_be_bytes()); // VertAxisOffset
        for _ in 0..(8 * usize::from(X) + 64) / 2 {
            b.extend_from_slice(&X.to_be_bytes());
        }
        let (horizontal, _) = decode_base(&b).unwrap();
        let entries = horizontal.unwrap().entries;
        assert_eq!(entries.len(), usize::from(X));
        assert_eq!(entries[0].base_values.len(), usize::from(X));
        let read: usize = entries.iter().map(|e| e.base_values.len()).sum();
        assert!(read <= MAX_RECORDS, "{read}");
    }

    // 10,000 scripts share one BaseScript of 8 baselines and nothing else,
    // so the baselines alone spend the budget: the first 8,192 scripts get
    // theirs, and every script keeps its record.
    #[test]
    #[cfg_attr(miri, ignore = "reads 65,536 records")]
    fn baselines_alone_spend_the_budget() {
        const SCRIPTS: u16 = 10_000;
        const TAGS: u16 = 8;
        let mut b = Vec::new();
        b.extend_from_slice(&[0, 1, 0, 0]); // version 1.0
        b.extend_from_slice(&8u16.to_be_bytes()); // HorizAxisOffset
        b.extend_from_slice(&0u16.to_be_bytes()); // VertAxisOffset
        // Axis @8
        b.extend_from_slice(&4u16.to_be_bytes()); // BaseTagListOffset
        b.extend_from_slice(&(4 + 2 + 4 * TAGS).to_be_bytes()); // BaseScriptListOffset
        b.extend_from_slice(&TAGS.to_be_bytes());
        for i in 0..TAGS {
            b.extend_from_slice(&[b'b', b'a', b's', b'0' + i as u8]);
        }
        // BaseScriptList: every record points at the one BaseScript
        let script_rel = 2 + 6 * SCRIPTS;
        b.extend_from_slice(&SCRIPTS.to_be_bytes());
        for _ in 0..SCRIPTS {
            b.extend_from_slice(b"latn");
            b.extend_from_slice(&script_rel.to_be_bytes());
        }
        // BaseScript: BaseValues follows it; no MinMax, no language
        b.extend_from_slice(&6u16.to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes());
        // BaseValues: every coordinate offset points at the one BaseCoord
        b.extend_from_slice(&0u16.to_be_bytes()); // DefaultIndex
        b.extend_from_slice(&TAGS.to_be_bytes());
        for _ in 0..TAGS {
            b.extend_from_slice(&(4 + 2 * TAGS).to_be_bytes());
        }
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&(-120i16).to_be_bytes());

        let (horizontal, _) = decode_base(&b).unwrap();
        let entries = horizontal.unwrap().entries;
        assert_eq!(entries.len(), usize::from(SCRIPTS));
        let full = MAX_RECORDS / usize::from(TAGS);
        assert_eq!(entries[full - 1].base_values.len(), usize::from(TAGS));
        assert_eq!(entries[full - 1].base_values[7].coordinate, -120.0);
        assert!(entries[full].base_values.is_empty());
        assert!(entries[usize::from(SCRIPTS) - 1].base_values.is_empty());
    }

    // A table written by hand from the specification's layout, so that the
    // reader is not only checked against this crate's own writer.
    #[test]
    fn min_max_tables_are_read() {
        let mut b = Vec::new();
        b.extend_from_slice(&[0, 1, 0, 0]); // version 1.0
        b.extend_from_slice(&8u16.to_be_bytes()); // HorizAxisOffset
        b.extend_from_slice(&0u16.to_be_bytes()); // VertAxisOffset
        // Axis @8
        b.extend_from_slice(&0u16.to_be_bytes()); // BaseTagListOffset: NULL
        b.extend_from_slice(&4u16.to_be_bytes()); // BaseScriptListOffset
        // BaseScriptList @12
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(b"latn");
        b.extend_from_slice(&8u16.to_be_bytes()); // BaseScriptOffset -> 20
        // BaseScript @20
        b.extend_from_slice(&0u16.to_be_bytes()); // BaseValuesOffset: NULL
        b.extend_from_slice(&12u16.to_be_bytes()); // DefaultMinMaxOffset -> 32
        b.extend_from_slice(&1u16.to_be_bytes()); // BaseLangSysCount
        b.extend_from_slice(b"TRK ");
        b.extend_from_slice(&34u16.to_be_bytes()); // MinMaxOffset -> 54
        // MinMax @32: min -250, max 900, one feature with a max only
        b.extend_from_slice(&14u16.to_be_bytes()); // MinCoordOffset -> 46
        b.extend_from_slice(&18u16.to_be_bytes()); // MaxCoordOffset -> 50
        b.extend_from_slice(&1u16.to_be_bytes()); // FeatMinMaxCount
        b.extend_from_slice(b"smcp");
        b.extend_from_slice(&0u16.to_be_bytes()); // MinCoordOffset: NULL
        b.extend_from_slice(&18u16.to_be_bytes()); // MaxCoordOffset -> 50
        // BaseCoord @46, @50
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&(-250i16).to_be_bytes());
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&900i16.to_be_bytes());
        // MinMax @54: a max only
        b.extend_from_slice(&0u16.to_be_bytes()); // MinCoordOffset: NULL
        b.extend_from_slice(&6u16.to_be_bytes()); // MaxCoordOffset -> 60
        b.extend_from_slice(&0u16.to_be_bytes()); // FeatMinMaxCount
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&950i16.to_be_bytes());

        let (horizontal, _) = decode_base(&b).unwrap();
        let entries = horizontal.unwrap().entries;
        let tag = |t: &[u8; 4]| u32::from_be_bytes(*t);
        assert_eq!(
            entries[0].default_min_max,
            Some(MinMax {
                extent: Extent {
                    min: Some(-250.0),
                    max: Some(900.0),
                },
                features: vec![(
                    tag(b"smcp"),
                    Extent {
                        min: None,
                        max: Some(900.0),
                    }
                )],
            })
        );
        assert_eq!(
            entries[0].languages,
            vec![(
                tag(b"TRK "),
                MinMax {
                    extent: Extent {
                        min: None,
                        max: Some(950.0),
                    },
                    features: Vec::new(),
                }
            )]
        );
    }

    #[test]
    fn base_coord_count_mismatched_with_tag_count_is_rejected() {
        // BaseCoordCount (absolute offset 30) is 1 in the fixture, but
        // n_base_tags here is 2 -- must be rejected, not read with the
        // wrong count.
        let base_tag_list = vec![HANG, HANG];
        let data = well_formed_base_table();
        let (tag, values) =
            read_base_script(&data, 26, &base_tag_list, 2, &mut RecordBudget::new());
        assert_eq!(tag, 0);
        assert!(values.is_empty());
    }

    #[test]
    fn base_script_offset_sum_near_u16_boundary_does_not_wrap() {
        // `base_values_offset + offset` must not be truncated to u16. With
        // `offset` = 60000 and a BaseValuesOffset field of 10000, the true
        // combined offset is 70000, which a u16 would wrap down to
        // 70000 - 65536 = 4464. A well-formed BaseValues structure placed
        // only at the true offset (70000, left as zeros at the wrapped
        // address) must be read from there, not from the wrapped address.
        let base_tag_list = vec![HANG];
        let mut data = vec![0u8; 70010];
        data[60000..60002].copy_from_slice(&10000u16.to_be_bytes());
        data[70000..70002].copy_from_slice(&0u16.to_be_bytes()); // DefaultIndex
        data[70002..70004].copy_from_slice(&1u16.to_be_bytes()); // BaseCoordCount
        data[70004..70006].copy_from_slice(&6u16.to_be_bytes()); // BaseCoordOffset[0]
        data[70006..70008].copy_from_slice(&1u16.to_be_bytes()); // format
        data[70008..70010].copy_from_slice(&500i16.to_be_bytes()); // Coordinate
        let (default_baseline_tag, base_values) =
            read_base_script(&data, 60000, &base_tag_list, 1, &mut RecordBudget::new());
        assert_eq!(default_baseline_tag, HANG);
        assert_eq!(base_values.len(), 1);
        assert_eq!(base_values[0].coordinate, 500.0);
    }

    #[test]
    fn axis_tag_list_offset_sum_near_u16_boundary_does_not_wrap() {
        // Same wraparound shape as the BaseScript test above, but for
        // `read_axis`'s own `BaseTagListOffset`/`BaseScriptListOffset`
        // fields.
        let mut data = vec![0u8; 70020];
        data[60000..60002].copy_from_slice(&10000u16.to_be_bytes()); // BaseTagListOffset (rel)
        data[60002..60004].copy_from_slice(&10010u16.to_be_bytes()); // BaseScriptListOffset (rel)
        // BaseTagList @70000
        data[70000..70002].copy_from_slice(&1u16.to_be_bytes());
        data[70002..70006].copy_from_slice(&HANG.to_be_bytes());
        // BaseScriptList @70010
        data[70010..70012].copy_from_slice(&1u16.to_be_bytes());
        data[70012..70016].copy_from_slice(&HANG.to_be_bytes());
        data[70016..70018].copy_from_slice(&0u16.to_be_bytes()); // BaseScriptOffset = 0 (absent)
        let axis = read_axis(&data, 60000, &mut RecordBudget::new()).unwrap();
        assert_eq!(axis.entries.len(), 1);
        assert_eq!(axis.entries[0].tag, HANG);
        assert_eq!(axis.entries[0].default_baseline_tag, 0);
        assert!(axis.entries[0].base_values.is_empty());
    }

    // A script without baseline data used to be written with a BaseValues
    // table setting every baseline to 0; its offset is NULL now, and it reads
    // back with no data while the other script keeps its values.
    #[test]
    fn a_script_without_baselines_gets_a_null_base_values_offset() {
        let tag = |t: &[u8; 4]| u32::from_be_bytes(*t);
        let axis = BaseAxis {
            entries: vec![
                BaseScriptEntry {
                    tag: tag(b"hani"),
                    default_baseline_tag: tag(b"ideo"),
                    base_values: vec![BaseValue {
                        tag: tag(b"ideo"),
                        coordinate: -120.0,
                    }],
                    ..Default::default()
                },
                BaseScriptEntry {
                    tag: tag(b"latn"),
                    ..Default::default()
                },
            ],
        };
        let base = BaseTable {
            horizontal: Some(Box::new(axis)),
            vertical: None,
        };
        let data = build_base(Some(&base)).unwrap().data;
        let (horizontal, _) = decode_base(&data).unwrap();
        let entries = horizontal.unwrap().entries;
        assert_eq!(entries[0].base_values[0].coordinate, -120.0);
        assert!(entries[1].base_values.is_empty());
        // The record of `latn`: its BaseScript's first field, the BaseValues
        // offset, is NULL.
        let axis_at = usize::from(u16::from_be_bytes([data[4], data[5]]));
        let list_at =
            axis_at + usize::from(u16::from_be_bytes([data[axis_at + 2], data[axis_at + 3]]));
        let record = list_at + 2 + 6;
        let script_at =
            list_at + usize::from(u16::from_be_bytes([data[record + 4], data[record + 5]]));
        assert_eq!(&data[script_at..script_at + 2], &[0, 0]);
    }
}
