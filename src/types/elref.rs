use crate::constants::{
    EDGESPEC_SEP, ELREF_ID_PREFIX, ELREF_NEXT, ELREF_PREVIOUS, LAYOUT_UNION_END,
    LAYOUT_UNION_START, LOCSPEC_SEP, RELPOS_SEP, SCALARSPEC_SEP,
};
use crate::context::ElementMap;
use crate::elements::SvgElement;
use crate::errors::{Error, Result};
use crate::geometry::{BoundingBox, ElementLoc, Length};
use std::fmt::{self, Display};
use std::num::NonZeroU8;
use std::str::FromStr;

#[derive(Clone, Debug, PartialEq)]
pub enum ElRef {
    Id(String),
    LibraryId(String, String),
    // If zero then selfref which causes circular reference
    Prev(NonZeroU8),
    Next(NonZeroU8),
}

impl FromStr for ElRef {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let (elref, remain) = extract_elref(s)?;
        if remain.is_empty() {
            Ok(elref)
        } else {
            Err(Error::Parse(format!("invalid elref format '{s}'")))
        }
    }
}

impl Display for ElRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ElRef::Id(id) => write!(f, "{ELREF_ID_PREFIX}{id}"),
            ElRef::LibraryId(lib, id) => write!(f, "{ELREF_ID_PREFIX}{lib}:{id}"),
            ElRef::Prev(num) => write!(
                f,
                "{}",
                ELREF_PREVIOUS.to_string().repeat(num.get() as usize)
            ),
            ElRef::Next(num) => write!(f, "{}", ELREF_NEXT.to_string().repeat(num.get() as usize)),
        }
    }
}

pub fn extract_urlref(input: &str) -> Option<ElRef> {
    input
        .trim()
        .strip_prefix("url(#")
        .and_then(|s| s.strip_suffix(')'))
        .map(|id| ElRef::Id(id.to_string()))
}

/// Return the longest leading token starting with an elref prefix char.
///
/// Scans from the start of `s` and returns the maximal non-whitespace prefix
/// that could contain an `ElRef` together with any immediate `@...`, `~...`,
/// `|...`, or `:length` suffix.
pub fn extract_elref_token(s: &str) -> Option<&str> {
    let is_token_char = |c: char| {
        c.is_alphanumeric()
            || matches!(
                c,
                '_' | '-'
                    | EDGESPEC_SEP
                    | LOCSPEC_SEP
                    | SCALARSPEC_SEP
                    | RELPOS_SEP
                    | '.'
                    | '%'
                    | '/'
            )
    };

    if let Some(rest) = s.strip_prefix(ELREF_ID_PREFIX) {
        let token_end = rest
            .find(|c: char| c.is_whitespace() || !is_token_char(c))
            .unwrap_or(rest.len());
        Some(&s[..token_end + 1])
    } else if s.starts_with([ELREF_PREVIOUS, ELREF_NEXT]) {
        let elref_char = if s.starts_with(ELREF_PREVIOUS) {
            ELREF_PREVIOUS
        } else {
            ELREF_NEXT
        };
        let rest = s.trim_start_matches(elref_char);
        let prefix_len = s.len() - rest.len();
        let suffix_len = rest
            .find(|c: char| c.is_whitespace() || !is_token_char(c))
            .unwrap_or(rest.len());
        Some(&s[..prefix_len + suffix_len])
    } else {
        None
    }
}

/// return Elref and remaining string
pub fn extract_elref(s: &str) -> Result<(ElRef, &str)> {
    if let Some(candidate) = extract_elref_token(s) {
        let first_char_match = |c: char| c.is_alphabetic() || c == '_';
        let subseq_char_match = |c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == ':';
        let parse_id_elref = |value: &str| {
            let mut chars = value.chars();
            if let Some(first) = chars.next()
                && first_char_match(first)
                && chars.all(subseq_char_match)
            {
                if let Some((lib, id)) = value.split_once(':') {
                    return Some(ElRef::LibraryId(lib.to_owned(), id.to_owned()));
                }
                return Some(ElRef::Id(value.to_owned()));
            }
            None
        };

        let token_head = candidate
            .split_once([LOCSPEC_SEP, SCALARSPEC_SEP, RELPOS_SEP])
            .map(|(head, _)| head)
            .unwrap_or(candidate);

        if let Some(id_candidate) = token_head.strip_prefix(ELREF_ID_PREFIX) {
            // Only treat the final ':' as a suffix boundary when the tail is a
            // valid Length. Otherwise ':' remains part of the id.
            if let Some((id, suffix)) = id_candidate.rsplit_once(EDGESPEC_SEP)
                && let (Some(elref), Ok(_)) = (parse_id_elref(id), suffix.parse::<Length>())
            {
                return Ok((elref, &s[id.len() + 1..]));
            }

            if let Some(elref) = parse_id_elref(id_candidate) {
                return Ok((elref, &s[token_head.len()..]));
            }
        } else if token_head.starts_with([ELREF_PREVIOUS, ELREF_NEXT]) {
            let elref_char = if token_head.starts_with(ELREF_PREVIOUS) {
                ELREF_PREVIOUS
            } else {
                ELREF_NEXT
            };

            let new_s = token_head.trim_start_matches(elref_char);
            let num = (token_head.len() - new_s.len()) as u8; // asummes elref_char is 1 byte

            let non_zero_num = NonZeroU8::new(num).expect("cannot be 0 due to starts_with");

            let elref = if elref_char == ELREF_PREVIOUS {
                ElRef::Prev(non_zero_num)
            } else {
                ElRef::Next(non_zero_num)
            };
            return Ok((elref, &s[num as usize..]));
        }
    }

    Err(Error::Parse(format!("invalid elref format '{s}'")))
}

/// A reference to something with a layout (bounding box), which is not
/// necessarily a single element.
///
/// Use `ElRef` directly where an actual element is needed (e.g. `reuse`);
/// use `LayoutRef` where only a bounding box is required.
#[derive(Clone, Debug, PartialEq)]
pub enum LayoutRef {
    Element(ElRef),
    /// Bounding box union of several elements, e.g. `[#a #b ^]`
    Union(Vec<ElRef>),
}

fn lookup_element<'a>(
    ctx: &'a (impl ElementMap + ?Sized),
    elref: &ElRef,
) -> Result<&'a SvgElement> {
    ctx.get_element(elref)
        .ok_or_else(|| Error::Reference(elref.clone()))
}

impl LayoutRef {
    /// The single element reference, if this refers to exactly one element.
    #[allow(dead_code)] // for callers needing an actual element; none yet
    pub fn elref(&self) -> Option<&ElRef> {
        match self {
            LayoutRef::Element(elref) => Some(elref),
            LayoutRef::Union(_) => None,
        }
    }

    /// Bounding box of the referenced layout, if it has one.
    pub fn bbox(&self, ctx: &(impl ElementMap + ?Sized)) -> Result<Option<BoundingBox>> {
        match self {
            LayoutRef::Element(elref) => ctx.get_element_bbox(lookup_element(ctx, elref)?),
            LayoutRef::Union(elrefs) => {
                let mut bboxes = Vec::with_capacity(elrefs.len());
                for elref in elrefs {
                    match ctx.get_element_bbox(lookup_element(ctx, elref)?)? {
                        Some(bb) => bboxes.push(bb),
                        None => return Ok(None),
                    }
                }
                Ok(BoundingBox::union(bboxes))
            }
        }
    }

    /// Bounding box of the referenced layout, failing if it has none.
    pub fn require_bbox(&self, ctx: &(impl ElementMap + ?Sized)) -> Result<BoundingBox> {
        self.bbox(ctx)?
            .ok_or_else(|| Error::MissingBBox(self.to_string()))
    }

    /// Bounding box of a `target_shape` inscribed within the referenced layout.
    pub fn inscribed_bbox(
        &self,
        ctx: &(impl ElementMap + ?Sized),
        target_shape: &str,
    ) -> Result<Option<BoundingBox>> {
        match self {
            LayoutRef::Element(elref) => lookup_element(ctx, elref)?.inscribed_bbox(target_shape),
            // Other layouts only have a bbox, so are treated as rectangles
            _ => self.bbox(ctx),
        }
    }

    /// Coordinate of the given location on the referenced layout.
    pub fn loc_coord(
        &self,
        ctx: &(impl ElementMap + ?Sized),
        loc: ElementLoc,
    ) -> Result<(f32, f32)> {
        match (self, loc) {
            (LayoutRef::Element(elref), loc) => {
                lookup_element(ctx, elref)?.get_element_loc_coord(ctx, loc)
            }
            (LayoutRef::Union(_), ElementLoc::LocSpec(spec)) => {
                Ok(self.require_bbox(ctx)?.locspec(spec))
            }
            (LayoutRef::Union(_), ElementLoc::LineOffset(_)) => Err(Error::InvalidValue(
                "line offset".to_owned(),
                self.to_string(),
            )),
        }
    }
}

impl From<ElRef> for LayoutRef {
    fn from(elref: ElRef) -> Self {
        LayoutRef::Element(elref)
    }
}

impl FromStr for LayoutRef {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let (layout_ref, remain) = extract_layoutref(s)?;
        if remain.is_empty() {
            Ok(layout_ref)
        } else {
            Err(Error::Parse(format!("invalid layoutref format '{s}'")))
        }
    }
}

impl Display for LayoutRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutRef::Element(elref) => write!(f, "{elref}"),
            LayoutRef::Union(elrefs) => {
                write!(f, "[")?;
                for (idx, elref) in elrefs.iter().enumerate() {
                    if idx > 0 {
                        write!(f, " ")?;
                    }
                    write!(f, "{elref}")?;
                }
                write!(f, "]")
            }
        }
    }
}

/// Length of the leading whitespace-delimited token of `s`, treating `[...]` as unbroken.
pub fn layoutref_token_len(s: &str) -> usize {
    let mut in_brackets = false;
    for (idx, ch) in s.char_indices() {
        match ch {
            LAYOUT_UNION_START => in_brackets = true,
            LAYOUT_UNION_END => in_brackets = false,
            _ if ch.is_whitespace() && !in_brackets => return idx,
            _ => (),
        }
    }
    s.len()
}

/// Returns iterator over whitespace-or-comma separated values, keeping `[...]` unions intact.
pub fn layoutref_split(input: &str) -> impl Iterator<Item = String> + '_ {
    let mut rest = input;
    std::iter::from_fn(move || {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        if rest.is_empty() {
            return None;
        }
        let mut end = layoutref_token_len(rest);
        if !rest.starts_with(LAYOUT_UNION_START) {
            end = end.min(rest.find(',').unwrap_or(end));
        }
        let (token, tail) = rest.split_at(end);
        rest = tail;
        Some(token.to_owned())
    })
}

/// return LayoutRef and remaining string
///
/// Accepts either a single elref, or a `[...]` union of space-separated
/// elrefs. Unions do not nest.
pub fn extract_layoutref(s: &str) -> Result<(LayoutRef, &str)> {
    if let Some(inner) = s.strip_prefix(LAYOUT_UNION_START) {
        let (members, remain) = inner
            .split_once(LAYOUT_UNION_END)
            .ok_or_else(|| Error::Parse(format!("missing '{LAYOUT_UNION_END}' in '{s}'")))?;
        let elrefs = members
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<Vec<ElRef>>>()?;
        if elrefs.is_empty() {
            return Err(Error::Parse(format!("empty layoutref union '{s}'")));
        }
        return Ok((LayoutRef::Union(elrefs), remain));
    }
    extract_elref(s).map(|(elref, remain)| (LayoutRef::Element(elref), remain))
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_extract_elref() {
        assert_eq!(
            extract_elref("#id@tl:10%").unwrap(),
            (ElRef::Id("id".to_string()), "@tl:10%")
        );
        assert_eq!(
            extract_elref("#id:20%").unwrap(),
            (ElRef::Id("id".to_string()), ":20%")
        );
        assert_eq!(
            extract_elref("#ns:thing:20%").unwrap(),
            (
                ElRef::LibraryId("ns".to_string(), "thing".to_string()),
                ":20%"
            )
        );
        assert_eq!(
            extract_elref("#ns:thing@r").unwrap(),
            (
                ElRef::LibraryId("ns".to_string(), "thing".to_string()),
                "@r"
            )
        );
        assert_eq!(
            extract_elref("#id").unwrap(),
            (ElRef::Id("id".to_string()), "")
        );
        assert_eq!(
            extract_elref("#id@").unwrap(),
            (ElRef::Id("id".to_string()), "@")
        );
        assert_eq!(
            extract_elref("#id_a@xyz 2 3").unwrap(),
            (ElRef::Id("id_a".to_string()), "@xyz 2 3")
        );

        fn nz(num: u8) -> NonZeroU8 {
            NonZeroU8::new(num).expect("not 0")
        }

        assert_eq!(extract_elref("^@bl").unwrap(), (ElRef::Prev(nz(1)), "@bl"));
        assert_eq!(extract_elref("^").unwrap(), (ElRef::Prev(nz(1)), ""));
        assert_eq!(extract_elref("^^^^").unwrap(), (ElRef::Prev(nz(4)), ""));
        assert_eq!(extract_elref("^+").unwrap(), (ElRef::Prev(nz(1)), "+"));
        assert_eq!(extract_elref("^3^^").unwrap(), (ElRef::Prev(nz(1)), "3^^"));
        assert_eq!(extract_elref("^^3^").unwrap(), (ElRef::Prev(nz(2)), "3^"));
        assert_eq!(extract_elref("+").unwrap(), (ElRef::Next(nz(1)), ""));
        assert_eq!(extract_elref("++++").unwrap(), (ElRef::Next(nz(4)), ""));
        assert_eq!(extract_elref("++3+").unwrap(), (ElRef::Next(nz(2)), "3+"));
        assert!(extract_elref("id").is_err());
    }

    #[test]
    fn test_extract_layoutref() {
        let (lr, remain) = extract_layoutref("#id@tl").unwrap();
        assert_eq!(lr, LayoutRef::Element(ElRef::Id("id".to_string())));
        assert_eq!(lr.elref(), Some(&ElRef::Id("id".to_string())));
        assert_eq!(remain, "@tl");
        assert_eq!("#id".parse::<LayoutRef>().unwrap().to_string(), "#id");
        assert!(extract_layoutref("id").is_err());
    }

    #[test]
    fn test_extract_layoutref_union() {
        let id = |s: &str| ElRef::Id(s.to_string());
        let (lr, remain) = extract_layoutref("[#a #b ^]@tl 2").unwrap();
        assert_eq!(
            lr,
            LayoutRef::Union(vec![
                id("a"),
                id("b"),
                ElRef::Prev(NonZeroU8::new(1).unwrap())
            ])
        );
        assert_eq!(lr.elref(), None);
        assert_eq!(remain, "@tl 2");
        assert_eq!(lr.to_string(), "[#a #b ^]");
        assert_eq!(
            "[ #a   #b ]".parse::<LayoutRef>().unwrap().to_string(),
            "[#a #b]"
        );

        assert!(extract_layoutref("[]").is_err());
        assert!(extract_layoutref("[#a #b").is_err());
        assert!(extract_layoutref("[#a@tl]").is_err());
        assert!(extract_layoutref("[[#a] #b]").is_err());
        assert!("[#a] x".parse::<LayoutRef>().is_err());
    }

    #[test]
    fn test_layoutref_split() {
        let split = |s| layoutref_split(s).collect::<Vec<_>>();
        assert_eq!(split("#a #b"), ["#a", "#b"]);
        assert_eq!(split("#a,#b"), ["#a", "#b"]);
        assert_eq!(split("[#a #b] #c"), ["[#a #b]", "#c"]);
        assert_eq!(split("#c, [#a #b]@tl"), ["#c", "[#a #b]@tl"]);
        assert!(split("  ").is_empty());
    }
}
