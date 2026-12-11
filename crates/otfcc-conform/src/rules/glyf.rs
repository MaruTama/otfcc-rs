//! Rules of the `glyf` chapter.
use super::loca;
use crate::sfnt::{Sfnt, u16_at};
use crate::{Checked, Document, Outcome, Requirement, Rule, Source};
use otfcc_binary::{FontReader, ReadError};

const fn glyf(section: &'static str) -> Source {
    Source {
        document: Document::OpenType,
        chapter: "glyf",
        section,
    }
}

const ORGANIZATION: Source = glyf("Table organization");
const HEADERS: Source = glyf("Glyph headers");
const SIMPLE: Source = glyf("Simple glyph description");
const COMPOSITE: Source = glyf("Composite glyph description");

const OVERLAP_SIMPLE: u8 = 0x40;
const ARGS_ARE_XY_VALUES: u16 = 0x0002;
const OVERLAP_COMPOUND: u16 = 0x0400;

/// A glyph whose block the `glyf` table holds and is not empty.
struct Glyph {
    id: usize,
    contours: i16,
    /// xMin, yMin, xMax and yMax of the header.
    bounds: [i16; 4],
    /// `None` is a description that does not end inside the block.
    description: Option<Description>,
}

impl Glyph {
    /// How many bytes of instructions the glyph has.
    fn instructions(&self) -> usize {
        match &self.description {
            Some(Description::Simple(simple)) => simple.instructions,
            Some(Description::Composite(_, instructions)) => *instructions,
            None => 0,
        }
    }
}

enum Description {
    Simple(Simple),
    /// The flags and the glyph of each component, and how many bytes of
    /// instructions follow them.
    Composite(Vec<(u16, u16)>, usize),
}

struct Simple {
    ends: Vec<u16>,
    /// One flag for each point.
    flags: Vec<u8>,
    points: Vec<(i32, i32)>,
    /// How many bytes of instructions the glyph has.
    instructions: usize,
}

fn coordinates(
    r: &mut FontReader<'_>,
    flags: &[u8],
    short: u8,
    same: u8,
) -> Result<Vec<i32>, ReadError> {
    let mut at = 0;
    flags
        .iter()
        .map(|flag| {
            at += match (flag & short != 0, flag & same != 0) {
                (true, true) => i32::from(r.u8()?),
                (true, false) => -i32::from(r.u8()?),
                (false, true) => 0,
                (false, false) => i32::from(r.i16()?),
            };
            Ok(at)
        })
        .collect()
}

fn simple(r: &mut FontReader<'_>, contours: i16) -> Result<Simple, ReadError> {
    let ends = (0..contours)
        .map(|_| r.u16())
        .collect::<Result<Vec<_>, _>>()?;
    let Some(&last) = ends.last() else {
        return Ok(Simple {
            ends,
            flags: Vec::new(),
            points: Vec::new(),
            instructions: 0,
        });
    };
    let instructions = usize::from(r.u16()?);
    r.skip(instructions)?;
    let count = usize::from(last) + 1;
    let mut flags = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = r.u8()?;
        let repeat = if flag & 0x08 != 0 { r.u8()? } else { 0 };
        flags.resize(count.min(flags.len() + 1 + usize::from(repeat)), flag);
    }
    let x = coordinates(r, &flags, 0x02, 0x10)?;
    let y = coordinates(r, &flags, 0x04, 0x20)?;
    Ok(Simple {
        ends,
        flags,
        points: x.into_iter().zip(y).collect(),
        instructions,
    })
}

fn composite(r: &mut FontReader<'_>) -> Result<(Vec<(u16, u16)>, usize), ReadError> {
    let mut components = Vec::new();
    loop {
        let flags = r.u16()?;
        components.push((flags, r.u16()?));
        let arguments = if flags & 0x0001 != 0 { 4 } else { 2 };
        let transform = if flags & 0x0008 != 0 {
            2
        } else if flags & 0x0040 != 0 {
            4
        } else if flags & 0x0080 != 0 {
            8
        } else {
            0
        };
        r.skip(arguments + transform)?;
        if flags & 0x0020 == 0 {
            break;
        }
    }
    let mut instructions = 0;
    if components.iter().any(|(flags, _)| flags & 0x0100 != 0) {
        instructions = usize::from(r.u16()?);
        r.skip(instructions)?;
    }
    Ok((components, instructions))
}

fn glyph(id: usize, block: &[u8]) -> Glyph {
    let mut r = FontReader::new(block);
    let mut header =
        || -> Result<_, ReadError> { Ok((r.i16()?, [r.i16()?, r.i16()?, r.i16()?, r.i16()?])) };
    let Ok((contours, bounds)) = header() else {
        return Glyph {
            id,
            contours: 0,
            bounds: [0; 4],
            description: None,
        };
    };
    let description = if contours < 0 {
        composite(&mut r)
            .map(|(components, instructions)| Description::Composite(components, instructions))
    } else {
        simple(&mut r, contours).map(Description::Simple)
    };
    Glyph {
        id,
        contours,
        bounds,
        description: description.ok(),
    }
}

/// The glyphs the tables describe, other than the empty ones and those
/// whose block `loca` puts outside the table.
fn glyphs(font: &Sfnt<'_>) -> Result<Vec<Glyph>, Outcome> {
    let table = font.need(b"glyf", 0)?;
    let (offsets, _) = loca::offsets(font)?;
    if offsets.windows(2).any(|pair| pair[0] > pair[1]) {
        return Err(Outcome::Undecided(
            "the offsets of 'loca' are not in ascending order".to_owned(),
        ));
    }
    Ok(offsets
        .windows(2)
        .take(usize::from(font.num_glyphs()?))
        .enumerate()
        .filter(|(_, range)| range[0] < range[1])
        .filter_map(|(id, range)| Some(glyph(id, table.get(range[0] as usize..range[1] as usize)?)))
        .collect())
}

/// The bounding box in the header of each glyph that has contours.
pub(crate) fn boxes(font: &Sfnt<'_>) -> Result<Vec<(usize, [i16; 4])>, Outcome> {
    Ok(glyphs(font)?
        .iter()
        .filter(|glyph| glyph.contours != 0)
        .map(|glyph| (glyph.id, glyph.bounds))
        .collect())
}

/// What `check` finds in each simple glyph.
fn each_simple(font: &Sfnt<'_>, check: fn(&Glyph, &Simple) -> Option<String>) -> Checked {
    Ok(glyphs(font)?
        .iter()
        .filter_map(|glyph| match &glyph.description {
            Some(Description::Simple(simple)) => {
                Some(format!("glyph {}: {}", glyph.id, check(glyph, simple)?))
            }
            _ => None,
        })
        .collect())
}

/// What `check` finds in the components of each composite glyph.
fn each_composite(font: &Sfnt<'_>, check: fn(&[(u16, u16)]) -> Option<String>) -> Checked {
    Ok(glyphs(font)?
        .iter()
        .filter_map(|glyph| match &glyph.description {
            Some(Description::Composite(components, _)) => {
                Some(format!("glyph {}: {}", glyph.id, check(components)?))
            }
            _ => None,
        })
        .collect())
}

pub(crate) const REQUIRES_LOCA: Rule = Rule {
    id: "glyf/requires-loca",
    source: ORGANIZATION,
    requirement: Requirement::Must,
    summary: "A font with a 'glyf' table must have the 'loca' and 'maxp' tables.",
    quote: "the 'glyf' table must always be used in conjunction with the 'loca' and 'maxp' tables",
    check: |font| {
        font.need(b"glyf", 0)?;
        Ok([b"loca", b"maxp"]
            .into_iter()
            .filter(|tag| !font.has(tag))
            .map(|tag| format!("the font has no '{}' table", String::from_utf8_lossy(tag)))
            .collect())
    },
};

pub(crate) const DESCRIPTION_IN_BLOCK: Rule = Rule {
    id: "glyf/description-in-block",
    source: ORGANIZATION,
    requirement: Requirement::Defined,
    summary: "A glyph description ends inside the block that 'loca' gives the glyph.",
    quote: "The size of each glyph data block is inferred from the difference between two consecutive offsets in the 'loca' table",
    check: |font| {
        Ok(glyphs(font)?
            .iter()
            .filter(|glyph| glyph.description.is_none())
            .map(|glyph| format!("glyph {}", glyph.id))
            .collect())
    },
};

pub(crate) const COMPOSITE_CONTOURS: Rule = Rule {
    id: "glyf/composite-contours",
    source: HEADERS,
    requirement: Requirement::Should,
    summary: "The numberOfContours of a composite glyph should be -1.",
    quote: "the value -1 should be used for composite glyphs",
    check: |font| {
        Ok(glyphs(font)?
            .iter()
            .filter(|glyph| glyph.contours < -1)
            .map(|glyph| format!("glyph {}: numberOfContours is {}", glyph.id, glyph.contours))
            .collect())
    },
};

pub(crate) const BOUNDING_BOX: Rule = Rule {
    id: "glyf/bounding-box",
    source: HEADERS,
    requirement: Requirement::Defined,
    summary: "The bounding box in the header of a simple glyph is that of its points, on the curve and off it.",
    quote: "These values are obtained directly from the point coordinate data for the glyph, comparing all on-curve and off-curve points.",
    check: |font| {
        each_simple(font, |glyph, simple| {
            let xs = || simple.points.iter().map(|point| point.0);
            let ys = || simple.points.iter().map(|point| point.1);
            let points = [xs().min()?, ys().min()?, xs().max()?, ys().max()?];
            (points != glyph.bounds.map(i32::from)).then(|| {
                format!(
                    "the header has {:?}, and the points give {points:?}",
                    glyph.bounds
                )
            })
        })
    },
};

pub(crate) const END_POINTS_INCREASING: Rule = Rule {
    id: "glyf/end-points-increasing",
    source: SIMPLE,
    requirement: Requirement::Defined,
    summary: "The endPtsOfContours of a simple glyph are in increasing order.",
    quote: "Array of point indices for the last point of each contour, in increasing numeric order.",
    check: |font| {
        each_simple(font, |_, simple| {
            let pair = simple.ends.windows(2).find(|pair| pair[0] >= pair[1])?;
            Some(format!("end point {} comes before {}", pair[0], pair[1]))
        })
    },
};

pub(crate) const OVERLAP_SIMPLE_FIRST: Rule = Rule {
    id: "glyf/overlap-simple-first",
    source: SIMPLE,
    requirement: Requirement::Must,
    summary: "A simple glyph that uses the OVERLAP_SIMPLE flag must set it on the first flag.",
    quote: "When used, it must be set on the first flag byte for the glyph.",
    check: |font| {
        each_simple(font, |_, simple| {
            let first = simple.flags.first()?;
            let at = simple
                .flags
                .iter()
                .position(|flag| flag & OVERLAP_SIMPLE != 0)?;
            (first & OVERLAP_SIMPLE == 0)
                .then(|| format!("the flag is set on point {at} and not on the first"))
        })
    },
};

pub(crate) const SIMPLE_FLAGS_RESERVED: Rule = Rule {
    id: "glyf/simple-flags-reserved",
    source: SIMPLE,
    requirement: Requirement::Defined,
    summary: "Bit 7 of a simple glyph's flags is 0.",
    quote: "Bit 7 is reserved: set to zero.",
    check: |font| {
        each_simple(font, |_, simple| {
            let at = simple.flags.iter().position(|flag| flag & 0x80 != 0)?;
            Some(format!(
                "the flag of point {at} is 0x{:02X}",
                simple.flags[at]
            ))
        })
    },
};

/// The nesting depth of each glyph of `children`, the components of each
/// glyph: 0 for a glyph without components. `None` is a glyph on a cycle,
/// or one whose components lead to a cycle.
fn depths(children: &[Vec<usize>]) -> Vec<Option<u16>> {
    #[derive(Clone, Copy, PartialEq)]
    enum State {
        New,
        Open,
        Done(Option<u16>),
    }
    let mut states = vec![State::New; children.len()];
    for root in 0..children.len() {
        let mut stack = vec![(root, 0usize)];
        while let Some(&(glyph, next)) = stack.last() {
            states[glyph] = State::Open;
            let child = children[glyph].get(next).copied();
            match child.map(|child| (child, states.get(child).copied())) {
                Some((child, Some(State::New))) => stack.push((child, 0)),
                Some(_) => {
                    if let Some(top) = stack.last_mut() {
                        top.1 += 1;
                    }
                }
                None => {
                    let depth =
                        children[glyph].iter().try_fold(0u16, |deepest, &child| {
                            match states.get(child) {
                                Some(State::Done(depth)) => {
                                    Some(deepest.max((*depth)?.saturating_add(1)))
                                }
                                Some(_) => None,
                                None => Some(deepest.max(1)),
                            }
                        });
                    states[glyph] = State::Done(depth);
                    stack.pop();
                }
            }
        }
    }
    states
        .into_iter()
        .map(|state| match state {
            State::Done(depth) => depth,
            State::New | State::Open => None,
        })
        .collect()
}

/// The components of each glyph, by glyph ID.
fn children(glyphs: &[Glyph], count: u16) -> Vec<Vec<usize>> {
    let mut children = vec![Vec::new(); usize::from(count)];
    for glyph in glyphs {
        if let Some(Description::Composite(components, _)) = &glyph.description {
            children[glyph.id] = components
                .iter()
                .map(|&(_, component)| usize::from(component))
                .collect();
        }
    }
    children
}

/// The glyphs, and how deep each glyph ID nests components, when every
/// description is whole and no glyph is a component of itself.
fn nesting(font: &Sfnt<'_>) -> Result<(Vec<Glyph>, Vec<u16>), Outcome> {
    let glyphs = glyphs(font)?;
    if let Some(cut) = glyphs.iter().find(|glyph| glyph.description.is_none()) {
        return Err(Outcome::Undecided(format!(
            "the description of glyph {} does not end inside its block",
            cut.id
        )));
    }
    let depths = depths(&children(&glyphs, font.num_glyphs()?))
        .into_iter()
        .collect::<Option<Vec<u16>>>()
        .ok_or_else(|| Outcome::Undecided("the composite glyphs have a cycle".to_owned()))?;
    Ok((glyphs, depths))
}

/// The largest of what the glyphs hold, as 'maxp' counts it.
#[derive(Default)]
pub(crate) struct Profile {
    /// Of a glyph that is not composite.
    pub points: usize,
    pub contours: usize,
    /// Of a composite glyph, with the outlines of its components.
    pub composite_points: usize,
    pub composite_contours: usize,
    pub instructions: usize,
    /// The components one composite glyph names.
    pub component_elements: usize,
}

pub(crate) fn profile(font: &Sfnt<'_>) -> Result<Profile, Outcome> {
    let (glyphs, depths) = nesting(font)?;
    // The points and contours of each glyph ID. A glyph comes after its
    // components in order of depth.
    let mut outlines = vec![(0usize, 0usize); depths.len()];
    let mut ordered: Vec<&Glyph> = glyphs.iter().collect();
    ordered.sort_by_key(|glyph| depths[glyph.id]);
    let mut profile = Profile::default();
    for glyph in ordered {
        profile.instructions = profile.instructions.max(glyph.instructions());
        match &glyph.description {
            Some(Description::Simple(simple)) => {
                let outline = (simple.points.len(), simple.ends.len());
                profile.points = profile.points.max(outline.0);
                profile.contours = profile.contours.max(outline.1);
                outlines[glyph.id] = outline;
            }
            Some(Description::Composite(components, _)) => {
                let outline = components
                    .iter()
                    .filter_map(|&(_, component)| outlines.get(usize::from(component)))
                    .fold((0, 0), |sum, part| (sum.0 + part.0, sum.1 + part.1));
                profile.composite_points = profile.composite_points.max(outline.0);
                profile.composite_contours = profile.composite_contours.max(outline.1);
                profile.component_elements = profile.component_elements.max(components.len());
                outlines[glyph.id] = outline;
            }
            None => {}
        }
    }
    Ok(profile)
}

pub(crate) const COMPOSITE_ACYCLIC: Rule = Rule {
    id: "glyf/composite-acyclic",
    source: COMPOSITE,
    requirement: Requirement::Must,
    summary: "The components of a composite glyph must be glyphs of the font and must not lead back to the glyph.",
    quote: "This graph must be acyclic, with every path through the graph leading to a simple glyph as a leaf node.",
    check: |font| {
        let children = children(&glyphs(font)?, font.num_glyphs()?);
        let depths = depths(&children);
        let mut failures = Vec::new();
        for (glyph, components) in children.iter().enumerate() {
            if let Some(missing) = components.iter().find(|&&c| c >= children.len()) {
                failures.push(format!(
                    "glyph {glyph}: component {missing} in a font of {} glyphs",
                    children.len()
                ));
            } else if depths[glyph].is_none() {
                failures.push(format!("glyph {glyph} is on a cycle or leads to one"));
            }
        }
        Ok(failures)
    },
};

pub(crate) const MAX_COMPONENT_DEPTH: Rule = Rule {
    id: "glyf/max-component-depth",
    source: COMPOSITE,
    requirement: Requirement::Defined,
    summary: "maxComponentDepth of 'maxp' is the deepest nesting of the composite glyphs.",
    quote: "The maxComponentDepth field in the 'maxp' table is set to indicate the maximum nesting depth across all composite glyphs in a font.",
    check: |font| {
        let (_, depths) = nesting(font)?;
        let stated = u16_at(font.need(b"maxp", 32)?, 30);
        let deepest = depths.into_iter().max().unwrap_or(0);
        Ok(if stated == deepest {
            Vec::new()
        } else {
            vec![format!(
                "maxComponentDepth is {stated}, and the glyphs nest {deepest} deep"
            )]
        })
    },
};

pub(crate) const COMPOSITES_NOT_NESTED: Rule = Rule {
    id: "glyf/composites-not-nested",
    source: COMPOSITE,
    requirement: Requirement::Should,
    summary: "A component of a composite glyph should not be a composite glyph.",
    quote: "For fonts to be compatible with the widest range of implementations, nesting of composites should be avoided.",
    check: |font| {
        let depths = depths(&children(&glyphs(font)?, font.num_glyphs()?));
        Ok(depths
            .iter()
            .enumerate()
            .filter_map(|(glyph, depth)| Some((glyph, (*depth)?)))
            .filter(|(_, depth)| *depth > 1)
            .map(|(glyph, depth)| format!("glyph {glyph} nests {depth} deep"))
            .collect())
    },
};

pub(crate) const OVERLAP_COMPOUND_FIRST: Rule = Rule {
    id: "glyf/overlap-compound-first",
    source: COMPOSITE,
    requirement: Requirement::Must,
    summary: "A composite glyph that uses the OVERLAP_COMPOUND flag must set it on the first component.",
    quote: "When used, it must be set on the flag word for the first component.",
    check: |font| {
        each_composite(font, |components| {
            let (first, _) = components.first()?;
            let at = components
                .iter()
                .position(|(flags, _)| flags & OVERLAP_COMPOUND != 0)?;
            (first & OVERLAP_COMPOUND == 0)
                .then(|| format!("the flag is set on component {at} and not on the first"))
        })
    },
};

/// The first component whose flags `broken` finds fault with.
fn component_flags(components: &[(u16, u16)], broken: fn(u16) -> bool) -> Option<String> {
    let at = components.iter().position(|&(flags, _)| broken(flags))?;
    Some(format!(
        "the flags of component {at} are 0x{:04X}",
        components[at].0
    ))
}

pub(crate) const COMPOSITE_FLAGS_RESERVED: Rule = Rule {
    id: "glyf/composite-flags-reserved",
    source: COMPOSITE,
    requirement: Requirement::Defined,
    summary: "Bits 4, 13, 14 and 15 of a component's flags are 0.",
    quote: "Bits 4, 13, 14 and 15 are reserved: set to 0.",
    check: |font| {
        each_composite(font, |components| {
            component_flags(components, |flags| flags & 0xE010 != 0)
        })
    },
};

pub(crate) const FIRST_COMPONENT_OFFSET: Rule = Rule {
    id: "glyf/first-component-offset",
    source: COMPOSITE,
    requirement: Requirement::Must,
    summary: "The first component of a composite glyph must set the ARGS_ARE_XY_VALUES flag.",
    quote: "This flag must always be set for the first component of a composite glyph.",
    check: |font| {
        each_composite(font, |components| {
            let (flags, _) = components.first()?;
            (flags & ARGS_ARE_XY_VALUES == 0)
                .then(|| format!("the flags of the first component are 0x{flags:04X}"))
        })
    },
};

pub(crate) const TRANSFORM_FLAGS_EXCLUSIVE: Rule = Rule {
    id: "glyf/transform-flags-exclusive",
    source: COMPOSITE,
    requirement: Requirement::Must,
    summary: "A component may set only one of WE_HAVE_A_SCALE, WE_HAVE_AN_X_AND_Y_SCALE and WE_HAVE_A_TWO_BY_TWO.",
    quote: "The WE_HAVE_A_SCALE, WE_HAVE_AN_X_AND_Y_SCALE and WE_HAVE_A_TWO_BY_TWO flags are mutually exclusive: no more than one of these may be set.",
    check: |font| {
        each_composite(font, |components| {
            component_flags(components, |flags| (flags & 0x00C8).count_ones() > 1)
        })
    },
};

pub(crate) const COMPONENT_OFFSET_FLAGS: Rule = Rule {
    id: "glyf/component-offset-flags",
    source: COMPOSITE,
    requirement: Requirement::Must,
    summary: "A component must not set both SCALED_COMPONENT_OFFSET and UNSCALED_COMPONENT_OFFSET.",
    quote: "If a font has both flags set, this is invalid",
    check: |font| {
        each_composite(font, |components| {
            component_flags(components, |flags| flags & 0x1800 == 0x1800)
        })
    },
};
