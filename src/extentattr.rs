use std::fmt::{self, Display};

use crate::constants::SCALARSPEC_SEP;
use crate::context::ContextView;
use crate::errors::{Error, Result};
use crate::geometry::{Length, ScalarSpec};
use crate::types::{extract_layoutref, fstr, parse_float};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExtentKind {
    #[default]
    Width,
    Height,
}

impl Display for ExtentKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Width => write!(f, "width"),
            Self::Height => write!(f, "height"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtentAttr {
    kind: ExtentKind,
    raw: String,
}

impl Default for ExtentAttr {
    fn default() -> Self {
        Self::new(ExtentKind::Width, "0")
    }
}

impl ExtentAttr {
    pub fn new(kind: ExtentKind, value: impl Into<String>) -> Self {
        Self {
            kind,
            raw: value.into(),
        }
    }

    pub fn kind(&self) -> ExtentKind {
        self.kind
    }

    pub fn raw(&self) -> &str {
        self.raw.as_str()
    }

    pub fn parse(kind: ExtentKind, value: &str) -> Result<Self> {
        let value = value.trim();
        if value.is_empty() {
            return Err(Error::Parse("empty extent value".to_owned()));
        }
        Ok(Self::new(kind, value))
    }

    pub fn adjust(&mut self, l: Length) {
        let trimmed = self.raw.trim();
        if let Ok(base) = parse_float(trimmed) {
            self.raw = fstr(l.adjust(base));
            return;
        }
        if let Ok(len) = trimmed.parse::<Length>() {
            match len {
                Length::Absolute(v) => self.raw = fstr(l.adjust(v)),
                Length::Ratio(v) => self.raw = fstr(l.adjust(v)),
                Length::Rational(numer, denom) => {
                    let v = numer as f32 / denom.get() as f32;
                    self.raw = fstr(l.adjust(v));
                }
            }
            return;
        }
        if let Ok((layout_ref, remain)) = extract_layoutref(trimmed) {
            let mut parts = remain.split_whitespace();
            if let Some(delta) = parts.next() {
                if let Ok(base) = parse_float(delta) {
                    let new_value = fstr(l.adjust(base));
                    self.raw = format!("{layout_ref} {new_value}");
                    return;
                }
                if let Ok(len) = delta.parse::<Length>() {
                    let value = match len {
                        Length::Absolute(v) => l.adjust(v),
                        Length::Ratio(v) => l.adjust(v),
                        Length::Rational(numer, denom) => {
                            let v = numer as f32 / denom.get() as f32;
                            l.adjust(v)
                        }
                    };
                    self.raw = format!("{layout_ref} {value}");
                }
            }
        }
    }

    pub fn resolve(&self, context: &impl ContextView) -> Result<String> {
        let raw = self.raw.trim();
        if raw.is_empty() {
            return Err(Error::Parse("empty extent value".to_owned()));
        }

        if let Ok((layout_ref, remain)) = extract_layoutref(raw) {
            let Some(bbox) = layout_ref.bbox(context)? else {
                return Ok(raw.to_owned());
            };

            let mut base = match self.kind {
                ExtentKind::Width => bbox.width(),
                ExtentKind::Height => bbox.height(),
            };

            let remain = remain.trim();
            if !remain.is_empty() {
                let token = remain
                    .split_whitespace()
                    .next()
                    .unwrap_or_default();

                if let Some(scalar) = token.strip_prefix(SCALARSPEC_SEP) {
                    let scalar = scalar.parse::<ScalarSpec>()?;
                    base = bbox.scalarspec(scalar);
                    let rest = remain[token.len()..].trim();
                    if !rest.is_empty() {
                        if let Ok(len) = rest.parse::<Length>() {
                            base = len.adjust(base);
                        }
                    }
                    return Ok(fstr(base));
                }

                if let Ok(len) = token.parse::<Length>() {
                    base = len.adjust(base);
                    return Ok(fstr(base));
                }
            }
            return Ok(fstr(base));
        }

        if let Ok(value) = parse_float(raw) {
            return Ok(fstr(value));
        }
        if let Ok(len) = raw.parse::<Length>() {
            return Ok(len.to_string());
        }

        Ok(raw.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use rand::SeedableRng;
    use rand_pcg::Pcg32;

    use super::{ExtentAttr, ExtentKind};
    use crate::context::{ContextView, ElementMap, VariableMap};
    use crate::elements::SvgElement;
    use crate::geometry::Length;
    use crate::types::ElRef;

    struct TestContext {
        elements: HashMap<String, SvgElement>,
        rng: RefCell<Pcg32>,
    }

    impl Default for TestContext {
        fn default() -> Self {
            Self {
                elements: HashMap::new(),
                rng: RefCell::new(Pcg32::seed_from_u64(0)),
            }
        }
    }

    impl ElementMap for TestContext {
        fn set_current_element(&mut self, _el: &SvgElement) {}

        fn get_element(&self, elref: &ElRef) -> Option<&SvgElement> {
            match elref {
                ElRef::Id(id) => self.elements.get(id),
                _ => None,
            }
        }

        fn get_element_bbox(&self, el: &SvgElement) -> crate::errors::Result<Option<crate::geometry::BoundingBox>> {
            el.bbox()
        }

        fn get_element_size(&self, el: &SvgElement) -> crate::errors::Result<Option<crate::geometry::Size>> {
            el.size(self)
        }
    }

    impl VariableMap for TestContext {
        fn get_var(&self, _name: &str) -> Option<String> {
            None
        }

        fn get_rng(&self) -> &RefCell<Pcg32> {
            &self.rng
        }
    }

    impl ContextView for TestContext {}

    #[test]
    fn test_extent_attr_parses_numeric_and_reference_values() {
        let mut ctx = TestContext::default();
        ctx.elements.insert(
            "box".to_string(),
            SvgElement::new(
                "rect",
                &[
                    ("x".to_string(), "10".to_string()),
                    ("y".to_string(), "20".to_string()),
                    ("width".to_string(), "30".to_string()),
                    ("height".to_string(), "12".to_string()),
                ],
            ),
        );

        let width = ExtentAttr::new(ExtentKind::Width, "#box");
        assert_eq!(width.resolve(&ctx).unwrap(), "30");

        let height = ExtentAttr::new(ExtentKind::Height, "#box 50%");
        assert_eq!(height.resolve(&ctx).unwrap(), "6");

        let scalar = ExtentAttr::new(ExtentKind::Width, "#box~w");
        assert_eq!(scalar.resolve(&ctx).unwrap(), "30");

        let ratio = ExtentAttr::new(ExtentKind::Width, "1/2");
        assert_eq!(ratio.resolve(&ctx).unwrap(), "50%");

        let bare = ExtentAttr::new(ExtentKind::Width, "12.5");
        assert_eq!(bare.resolve(&ctx).unwrap(), "12.5");
    }

    #[test]
    fn test_extent_attr_adjusts_numeric_values() {
        let mut attr = ExtentAttr::new(ExtentKind::Width, "12");
        attr.adjust(Length::Absolute(-1.));
        assert_eq!(attr.resolve(&TestContext::default()).unwrap(), "11");

        let mut ref_attr = ExtentAttr::new(ExtentKind::Height, "#box 20");
        ref_attr.adjust(Length::Absolute(5.));
        assert_eq!(ref_attr.raw(), "#box 25");
    }
}
