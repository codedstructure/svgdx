use super::Element;
use super::containers::is_graphics_element;
use crate::Error;
use crate::context::{ElementMap, TransformerContext};
use crate::document::{EventKind, InputList, OutputList};
use crate::elements::text::get_text_position;
use crate::errors::Result;
use crate::geometry::{ElementLoc, LocSpec};
use crate::style::ContextTheme;
use crate::transform::EventGen;
use crate::types::{ElRef, StyleMap};
use crate::utils::fstr;

/// The `<html>` element is a convenience wrapper generating a `<foreignObject>`
/// containing a single XHTML `<div>`, with the `<html>` element's own content
/// inside it, e.g. `<html wh="30" style="color: red">hi</html>` becomes
///
/// ```xml
/// <foreignObject width="30" height="30">
///   <div xmlns="http://www.w3.org/1999/xhtml" style="...">hi</div>
/// </foreignObject>
/// ```
///
/// All attributes of `<html>` (layout, `id`, etc.) apply to the `<foreignObject>`
/// except `style`, which (mostly!) applies to the `<div>`.
///
/// As for `<text>`, a `rel` attribute positions the element relative to another
/// element (see [`position_relative_box`]). The same layout is used when an
/// `html` attribute is present on another element, which generates an
/// `<html rel="...">` following that element, and for `<html>` elements nested
/// within a shape (see [`accepts_html_child`]).
#[derive(Debug, Clone)]
pub struct HtmlElement<'a>(pub &'a Element);

impl HtmlElement<'_> {
    /// Styles for the `<div>`, in increasing order of priority: fixed styles;
    /// content alignment (if any); theme styles; the `style` attribute of the
    /// source `<html>` element.
    fn div_styles(user: &StyleMap, theme: &ContextTheme, align: Option<&str>) -> StyleMap {
        let mut styles = StyleMap::from(vec![
            // styles to fill the `<foreignObject>`
            ("width".to_string(), "100%".to_string()),
            ("height".to_string(), "100%".to_string()),
            ("box-sizing".to_string(), "border-box".to_string()),
        ]);
        if let Some(loc) = align {
            // A flex container allows vertical alignment; the content then needs
            // to be within a single inner `<div>` to remain as normal inline flow
            // (otherwise each text run and child element would be a flex item).
            let vertical = if loc.contains('t') {
                "flex-start"
            } else if loc.contains('b') {
                "flex-end"
            } else {
                "center"
            };
            let horizontal = if loc.contains('l') {
                "left"
            } else if loc.contains('r') {
                "right"
            } else {
                "center"
            };
            styles.insert("display", "flex".to_string());
            styles.insert("flex-direction", "column".to_string());
            styles.insert("justify-content", vertical.to_string());
            styles.insert("text-align", horizontal.to_string());
        }
        styles
            .override_with(&theme.html_styles())
            .override_with(user)
    }
}

impl EventGen for HtmlElement<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        let content = self.0.inner_events(context);
        let mut e = self.0.clone();
        let Some(shape) = context
            .get_parent_element(&e)
            .filter(|parent| accepts_html_child(parent))
            .cloned()
        else {
            return Self::render_html(e, None, content, context);
        };

        // Nested within a shape: generated as though following it, positioned
        // relative to it unless there is an explicit `rel`.
        let ref_element = (!e.has_attr("rel")).then_some(&shape);
        if let Some(shape) = ref_element {
            inherit_text_layout(shape, &mut e)?;
        }
        let output = Self::render_html(e, ref_element, content, context)?;
        context.attach_output(output);
        Ok(OutputList::new())
    }
}

impl HtmlElement<'_> {
    /// Render an `html` element `e` with the given content. If `ref_element`
    /// is provided the output is positioned relative to it, as if `e` had a
    /// `rel` attribute referencing it; `e` is then generated from another
    /// element, and is not registered as an element in its own right.
    pub fn render_html(
        mut e: Element,
        ref_element: Option<&Element>,
        content: Option<InputList>,
        context: &mut TransformerContext,
    ) -> Result<OutputList> {
        const XHTML_NS: &str = "http://www.w3.org/1999/xhtml";

        // styles are handled differently to most attrs, so can't just pop_attr() it.
        let mut user_styles = e.get_styles().clone();
        let mut fo_styles = StyleMap::new();
        // most styles are moved to the inner div, but some need to be on the
        // foreignObject; this list is based on https://www.w3.org/TR/SVG11/propidx.html
        for style in ["overflow", "clip", "display"] {
            if let Some(val) = user_styles.pop(style) {
                fo_styles.insert(style, val);
            }
        }
        e.set_styles(fo_styles);

        // convert `html` element to `foreignObject`
        e.set_name("foreignObject");
        let align = position_relative_box(&mut e, ref_element, context)?;
        e.finalize_layout(context)?;

        // an element with an `id` must be registered so it can be referenced
        if ref_element.is_none() || e.has_attr("id") {
            context.update_element(&e);
        }
        let bbox = context.get_element_bbox(&e)?;

        // create inner div for content with user styles and xhtml namespace
        let mut div = Element::new("div", &[("xmlns".to_string(), XHTML_NS.to_string())]);
        div.set_styles(Self::div_styles(
            &user_styles,
            &ContextTheme::from_context(context),
            align.as_deref(),
        ));

        let mut inner = OutputList::new();
        inner.push(EventKind::Start(div.into()));
        if align.is_some() {
            inner.push(EventKind::Start(Element::new("div", &[]).into()));
        }
        if let Some(content) = content {
            inner.extend(OutputList::from(content).iter());
        }
        if align.is_some() {
            inner.push(EventKind::End("div".to_string()));
        }
        inner.push(EventKind::End("div".to_string()));

        let output = e.render(Some(inner), context)?;
        context.extend_bbox(bbox);
        Ok(output)
    }
}

impl Element {
    /// For an element with an `html` attribute, return an equivalent `html` element
    /// (with its content) to be generated relative to this one.
    ///
    /// `html-style` is the `style` of the generated element.
    pub(super) fn html_from_attr(&self) -> Result<Option<(Element, InputList)>> {
        let Some(html) = self.get_attr("html") else {
            return Ok(None);
        };
        let content: InputList = html.parse()?;
        let mut el = Element::new("html", &[]);
        el.order_index = self.order_index.clone();
        el.src_line = self.src_line;

        if let Some(style) = self.get_attr("html-style") {
            el.set_style_from(style);
        }
        inherit_text_layout(self, &mut el)?;
        Ok(Some((el, content)))
    }
}

/// Elements where a nested `<html>` element is 'attached' to the element, being
/// generated following it, as though with a `rel` attribute referencing it.
fn accepts_html_child(el: &Element) -> bool {
    match el.name() {
        // `text` content is the text itself, and `reuse` content isn't used
        "text" | "reuse" => false,
        // non-standard elements which also have a shape
        "box" | "point" => true,
        _ => is_graphics_element(el),
    }
}

pub(super) const TEXT_LAYOUT_ATTRS: [&str; 5] =
    ["text-loc", "text-dx", "text-dy", "text-dxy", "text-offset"];
pub(super) const TEXT_LAYOUT_CLASSES: [&str; 2] = ["d-text-inside", "d-text-outside"];

/// Give an `html` element attached to `shape` the text positioning and
/// `text-style` of the shape, as would apply to the shape's own text.
/// Values set on the `html` element itself take priority.
fn inherit_text_layout(shape: &Element, html: &mut Element) -> Result<()> {
    for attr in TEXT_LAYOUT_ATTRS {
        if let Some(value) = shape.get_attr(attr) {
            html.set_default_attr(attr, value);
        }
    }
    if !TEXT_LAYOUT_CLASSES.iter().any(|c| html.has_class(c)) {
        for class in TEXT_LAYOUT_CLASSES {
            if shape.has_class(class) {
                html.add_class(class);
            }
        }
    }
    if let Some(style) = shape.get_attr("text-style") {
        let style: StyleMap = style.parse()?;
        html.set_styles(style.override_with(html.get_styles()));
    }
    Ok(())
}

/// Position a box-like element (i.e. `html`) relative to a reference element,
/// using the same `rel`, `text-loc`, `text-dx` etc. semantics as `text`.
///
/// The reference is either given explicitly, or taken from the element's `rel`
/// attribute; if neither is present the element is left for normal layout.
///
/// Without any size, the element fills the bounding box of the reference.
/// Otherwise the element is placed with its `text-loc` anchor at the matching
/// point of the reference - inside the reference, or outside (so the box
/// touches the point from the opposite side) as for text.
///
/// Returns the location (e.g. `tl`, `c`) at which content should be anchored
/// within the element, if one applies: always for relative elements (default
/// `c`, as for text), otherwise only if `text-loc` is given.
fn position_relative_box(
    element: &mut Element,
    ref_element: Option<&Element>,
    ctx: &impl ElementMap,
) -> Result<Option<String>> {
    let ref_element = match ref_element {
        Some(r) => r,
        None => {
            let Some(ref_str) = element.pop_attr("rel") else {
                return element
                    .pop_attr("text-loc")
                    .map(|loc| match loc.parse::<ElementLoc>()? {
                        ElementLoc::LocSpec(ls) => Ok(box_loc_name(ls, false)),
                        ElementLoc::LineOffset(_) => Ok("c".to_string()),
                    })
                    .transpose();
            };
            let elref: ElRef = ref_str.parse()?;
            ctx.get_element(&elref)
                .ok_or_else(|| Error::Reference(elref))?
        }
    };

    let (x, y, outside, text_loc, _) = get_text_position(element, Some(ref_element), ctx)?;
    // a length along a line has no anchor sides, so is treated as centered
    let box_loc_for = |flip| match text_loc {
        ElementLoc::LocSpec(ls) => box_loc_name(ls, flip),
        ElementLoc::LineOffset(_) => "c".to_string(),
    };

    if !element.has_attr("width") && !element.has_attr("height") {
        let bbox = ref_element
            .bbox()?
            .ok_or_else(|| Error::MissingBBox(element.to_string()))?;
        element.set_attr("x", &fstr(bbox.x1()));
        element.set_attr("y", &fstr(bbox.y1()));
        element.set_attr("width", &fstr(bbox.width()));
        element.set_attr("height", &fstr(bbox.height()));
        return Ok(Some(box_loc_for(false)));
    }

    let box_loc = box_loc_for(outside);
    element.set_attr("x", &fstr(x));
    element.set_attr("y", &fstr(y));
    element.set_attr("xy-loc", &box_loc);
    Ok(Some(box_loc))
}

/// Short name (e.g. `tl`, `b`, `c`) for the sides of a box touched by `ls`,
/// or the opposite sides if `flip` is set.
fn box_loc_name(ls: LocSpec, flip: bool) -> String {
    let (mut top, mut bottom) = (ls.is_top(), ls.is_bottom());
    let (mut left, mut right) = (ls.is_left(), ls.is_right());
    if flip {
        std::mem::swap(&mut top, &mut bottom);
        std::mem::swap(&mut left, &mut right);
    }
    let vert = if top {
        "t"
    } else if bottom {
        "b"
    } else {
        ""
    };
    let horiz = if left {
        "l"
    } else if right {
        "r"
    } else {
        ""
    };
    match format!("{vert}{horiz}").as_str() {
        "" => "c".to_string(),
        loc => loc.to_string(),
    }
}
