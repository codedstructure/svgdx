use crate::context::ElementMap;
use crate::elements::Element;
use crate::elements::line_offset::get_point_along_linelike_el;
use crate::errors::{Error, Result};
use crate::geometry::{ElementLoc, LocSpec};
use crate::types::{ElRef, StyleMap};
use crate::utils::{attr_split_cycle, fstr, parse_float};

use super::markdown::{MdSpan, get_md_value};

/// Convert unescaped r"\n" into newline characters for multi-line text
fn get_text_value(text_value: &str) -> String {
    let mut result = String::new();
    let mut remain = text_value;
    while !remain.is_empty() {
        if let Some(idx) = remain.find("\\n") {
            let (start, new_remain) = remain.split_at(idx);
            remain = &new_remain[2..]; // Skip the two chars '\', 'n'
            if idx > 0 && start.ends_with('\\') {
                // Escaped newline; re-apply the backslash and continue
                result.push_str(&start[..idx - 1]);
                result.push_str("\\n");
            } else {
                result.push_str(start);
                result.push('\n');
            }
        } else {
            // No more newlines
            result.push_str(remain);
            break;
        }
    }
    result
}

const TEXT_LAYOUT_ATTRS: [&str; 5] = ["text-loc", "text-dx", "text-dy", "text-dxy", "text-offset"];
const TEXT_LAYOUT_CLASSES: [&str; 2] = ["d-text-inside", "d-text-outside"];

/// Give an `html` element attached to `shape` the text positioning and
/// `text-style` of the shape, as would apply to the shape's own text.
/// Values set on the `html` element itself take priority.
pub fn inherit_text_layout(shape: &Element, html: &mut Element) -> Result<()> {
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

/// Remove the values used by `inherit_text_layout()` from a shape, unless it
/// has text of its own which will make use of them.
pub fn remove_text_layout(shape: &mut Element) {
    if shape.has_attr("text") || shape.has_attr("md") {
        return;
    }
    for attr in TEXT_LAYOUT_ATTRS.iter().chain(&["text-style"]) {
        shape.pop_attr(attr);
    }
    for class in TEXT_LAYOUT_CLASSES {
        shape.pop_class(class);
    }
}

fn get_text_position(
    element: &mut Element,
    ref_element: Option<&Element>,
    ctx: &impl ElementMap,
) -> Result<(f32, f32, bool, ElementLoc, Vec<String>)> {
    let mut t_dx = 0.;
    let mut t_dy = 0.;
    {
        let dx = element.pop_attr("text-dx");
        let dy = element.pop_attr("text-dy");
        let dxy = element.pop_attr("text-dxy");
        if let Some(dxy) = dxy {
            let mut parts = attr_split_cycle(&dxy);
            if let Some(pdx) = parts.next() {
                t_dx = parse_float(pdx)?;
            }
            if let Some(pdy) = parts.next() {
                t_dy = parse_float(pdy)?;
            }
        }
        if let Some(dx) = dx {
            t_dx = parse_float(dx)?;
        }
        if let Some(dy) = dy {
            t_dy = parse_float(dy)?;
        }
    }

    // If a 'rel' attribute is present on a <text> element, resolve it to
    // determine the bounding box and element type (for inside/outside default).
    let mut text_ref_element = ref_element.unwrap_or(element).clone();
    if ref_element.is_none()
        && matches!(element.name(), "text" | "html")
        && let Some(ref_str) = element.pop_attr("rel")
    {
        text_ref_element = resolve_rel(&ref_str, ctx)?;
    }

    let mut text_classes = vec!["d-text".to_owned()];
    let text_loc_str = element.pop_attr("text-loc").unwrap_or("c".into());
    let text_anchor = text_loc_str.parse::<ElementLoc>()?;

    // Default dx/dy to push it in slightly from the edge (or out for lines);
    // Without offset text squishes to the edge and can be unreadable
    // Any specified dx/dy override this behaviour.
    let text_offset = element.pop_num_attr("text-offset")?.unwrap_or(1.);

    let vertical = element.has_class("d-text-vertical");
    // text associated with a line, point or text element is pushed 'outside';
    // for other shapes it's pulled 'inside'. This can be overridden with
    // the 'd-text-inside' and 'd-text-outside' classes. Anchor classes and
    // text_offset direction are affected by the value of 'outside'.
    let outside = if element.pop_class("d-text-outside") {
        true
    } else if element.pop_class("d-text-inside") {
        false
    } else {
        matches!(text_ref_element.name(), "line" | "point" | "text")
    };
    // Anchor class for text anchored at `side`, flipped to the opposite side
    // (`other`) when text is outside the element.
    let side_class = |side: &str, other: &str| {
        let side = if outside { other } else { side };
        let suffix = if vertical { "-vertical" } else { "" };
        format!("d-text-{side}{suffix}")
    };
    // Offset direction: pull 'inside' for inside text, push away for outside.
    let inward = if outside { -text_offset } else { text_offset };
    match text_anchor {
        ElementLoc::LocSpec(ls) if ls.is_top() => {
            text_classes.push(side_class("top", "bottom"));
            t_dy += inward;
        }
        ElementLoc::LocSpec(ls) if ls.is_bottom() => {
            text_classes.push(side_class("bottom", "top"));
            t_dy -= inward;
        }
        _ => (),
    }
    // NOTE: we need to left/right *as well as* top/bottom, so this cannot be
    // merged into the match above.
    match text_anchor {
        ElementLoc::LocSpec(ls) if ls.is_left() => {
            text_classes.push(side_class("left", "right"));
            t_dx += inward;
        }
        ElementLoc::LocSpec(ls) if ls.is_right() => {
            text_classes.push(side_class("right", "left"));
            t_dx -= inward;
        }
        _ => (),
    }

    // Assumption is that text should be centered within the rect,
    // and has styling via CSS to reflect this, e.g.:
    //  text.d-text { dominant-baseline: central; text-anchor: middle; }
    let (mut tdx, mut tdy) = match text_anchor {
        ElementLoc::LocSpec(text_anchor) => text_ref_element
            .bbox()?
            .ok_or_else(|| Error::MissingBBox(element.to_string()))?
            .locspec(text_anchor),
        ElementLoc::LineOffset(length) => get_point_along_linelike_el(&text_ref_element, length)?,
    };

    tdx += t_dx;
    tdy += t_dy;
    Ok((tdx, tdy, outside, text_anchor, text_classes))
}

fn resolve_rel(ref_str: &str, ctx: &impl ElementMap) -> Result<Element> {
    let elref: ElRef = ref_str.parse()?;
    Ok(ctx
        .get_element(&elref)
        .ok_or_else(|| Error::Reference(elref))?
        .clone())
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
pub fn position_relative_box(
    element: &mut Element,
    ref_element: Option<&Element>,
    ctx: &impl ElementMap,
) -> Result<Option<String>> {
    let resolved;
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
            resolved = resolve_rel(&ref_str, ctx)?;
            &resolved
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

pub fn process_text_attr(
    element: &Element,
    ctx: &impl ElementMap,
) -> Result<(Element, Vec<Element>)> {
    // Different conversions from line count to first-line offset based on whether
    // top, center, or bottom justification.
    const WRAP_DOWN: fn(usize, f32) -> f32 = |_count, _spacing| 0.;
    const WRAP_UP: fn(usize, f32) -> f32 = |count, spacing| -(count as f32 - 1.) * spacing;
    const WRAP_MID: fn(usize, f32) -> f32 = |count, spacing| -(count as f32 - 1.) / 2. * spacing;

    const ZWSP: &str = "\u{200B}"; // Zero-width space
    const NBSP: &str = "\u{00A0}"; // Non-breaking space

    let mut orig_elem = element.clone();

    let spans = match (orig_elem.pop_attr("text"), orig_elem.pop_attr("md")) {
        (None, Some(md)) => get_md_value(&md),
        (Some(t), Some(md)) if md.is_empty() => get_md_value(&t),
        (Some(t), None) if orig_elem.has_class("d-markdown") => get_md_value(&t),
        (Some(t), None) => vec![MdSpan::plain(get_text_value(&t))],
        (Some(_), Some(_)) => {
            return Err(Error::InvalidAttr(
                "'md' attribute must be empty if text content or 'text' attribute present".into(),
            ));
        }
        (None, None) => {
            return Err(Error::InternalLogic(
                "process_text_attr expects text/md values".into(),
            ));
        }
    };

    let full_text_parsed_string = spans
        .iter()
        .map(|s| s.text.clone())
        .collect::<Vec<_>>()
        .join("");

    let (tdx, tdy, outside, text_loc, mut text_classes) =
        get_text_position(&mut orig_elem, None, ctx)?;

    let x_str = fstr(tdx);
    let y_str = fstr(tdy);
    let mut text_elements = Vec::new();
    // lines is a vec of (line)s
    // a line is a vec of spans
    // it starts with a single empty line
    let mut lines = vec![vec![]];
    for span in spans.iter() {
        let mut segments = span.text.lines();
        if let Some(first) = segments.next()
            && !first.is_empty()
        {
            lines
                .last_mut()
                .expect("added item not removed")
                .push(span.with_text(first));
        }

        for s in segments {
            lines.push(vec![span.with_text(s)]);
        }

        if let Some(last_char) = span.text.chars().last()
            && last_char == '\n'
        {
            lines.push(vec![]);
        }
    }
    // if last char is newline don't do the new line
    if let Some(last_span) = spans.last()
        && let Some(last_char) = last_span.text.chars().last()
        && last_char == '\n'
    {
        lines.pop();
    }

    // fill empty lines with empty strings
    for l in &mut lines {
        if l.is_empty() {
            l.push(MdSpan::plain(""));
        }
    }
    let line_count = lines.len();

    let multielement = line_count > 1 || spans.len() > 1;
    let vertical = orig_elem.has_class("d-text-vertical");
    // Whether text is pre-formatted (i.e. spaces are not collapsed)
    let text_pre = orig_elem.has_class("d-text-pre");

    let text_rotate = orig_elem.pop_attr("text-rotate");
    // line spacing (in 'em').
    let line_spacing = orig_elem.pop_num_attr("text-lsp")?.unwrap_or(1.05);
    // Extract style and class(es) from original element. Note we use
    // `text-style` for styling text rather than copying `style` to both outer
    // element and generated text, as is likely there will be conflicts with
    // the original element's desired style (e.g. setting `style="fill:red"`
    // on a rect with `text` present would cause red-on-red invisible text).
    let text_style = orig_elem.pop_attr("text-style");

    // There will always be a text element; if not multielement this is the only element.
    let mut text_elem = if orig_elem.name() == "text" {
        orig_elem.clone()
    } else {
        Element::new("text", &[])
    };
    text_elem.set_attr("x", &x_str);
    text_elem.set_attr("y", &y_str);

    // handle text-rotate; note this is ignored by positioning and alignment
    // logic and generally assumes central text anchoring...
    if let Some(rotate) = text_rotate {
        // move to text element, then process as if it were there to begin with
        text_elem.set_attr("rotate", &rotate);
        text_elem.handle_rotation()?;
    }

    if let Some(ref style) = text_style {
        text_elem.set_style_from(style);
    }

    // The following should *not* be inherited by the text element.
    // Ideally we'd just have a list of classes to *include*, but this would
    // match all the d-<colour> classes which would be very extensive.
    //
    // In an SVG + CSS3 context, could just use `[selector]:not(text,tspan)`
    // instead of this, but that doesn't work in e.g. Inkscape.
    let text_ignore_classes = [
        "d-softshadow",
        "d-hardshadow",
        "d-grid",
        "d-hatch",
        "d-crosshatch",
        "d-stipple",
        "d-surround",
        "d-flow",
        "d-dot",
        "d-dash",
        "d-dot-dash",
        "d-thinner",
        "d-thin",
        "d-thick",
        "d-thicker",
    ];
    let text_ignore_class_fns = [
        |c: &str| c.starts_with("d-flow-"),
        |c: &str| c.starts_with("d-grid-"),
        |c: &str| c.starts_with("d-crosshatch-"),
        |c: &str| c.starts_with("d-hatch-"),
        |c: &str| c.starts_with("d-stipple-"),
    ];
    // Split classes into text-related and non-text-related and
    // assign to appropriate elements.
    for class in orig_elem.get_classes() {
        if class.starts_with("d-text-") {
            orig_elem.pop_class(&class);
        }
        if !text_ignore_classes.contains(&class.as_str())
            && !text_ignore_class_fns.iter().any(|f| f(&class))
        {
            text_classes.push(class);
        }
    }

    if !multielement {
        if lines[0][0].code {
            text_classes.push("d-text-monospace".to_string());
        }
        if lines[0][0].bold {
            text_classes.push("d-text-bold".to_string());
        }
        if lines[0][0].italic {
            text_classes.push("d-text-italic".to_string());
        }
    }
    text_elem.src_line = orig_elem.src_line;
    text_elem.set_classes(&text_classes);

    // Add this prior to copying over presentation attrs which take precedence
    if vertical {
        text_elem.set_attr("writing-mode", "tb");
    }
    // Move text-related presentation attributes from original element to text element
    let text_presentation_attrs = [
        "alignment-baseline",
        "font-family",
        "font-size",
        "font-size-adjust",
        "font-stretch",
        "font-style",
        "font-variant",
        "font-weight",
        "text-decoration",
        "text-rendering",
        "text-anchor",
        "textLength",
        "lengthAdjust",
        "word-spacing",
        "letter-spacing",
        "writing-mode",
        "unicode-bidi",
    ];
    for text_attr in text_presentation_attrs.iter() {
        if let Some(attr) = orig_elem.pop_attr(text_attr) {
            text_elem.set_attr(text_attr, &attr);
        }
    }
    text_elem.text_content = Some(full_text_parsed_string.clone());
    text_elements.push(text_elem);
    if multielement {
        // Determine position of first text line; others follow this based on line spacing
        let first_line_offset = match (outside, vertical, text_loc) {
            // shapes - text 'inside'
            (false, false, ElementLoc::LocSpec(ls)) if ls.is_top() => WRAP_DOWN,
            (false, false, ElementLoc::LocSpec(ls)) if ls.is_bottom() => WRAP_UP,
            (false, true, ElementLoc::LocSpec(ls)) if ls.is_left() => WRAP_DOWN,
            (false, true, ElementLoc::LocSpec(ls)) if ls.is_right() => WRAP_UP,
            // lines - text 'beyond' (unless Element::LineOffset)
            (true, false, ElementLoc::LocSpec(ls)) if ls.is_top() => WRAP_UP,
            (true, false, ElementLoc::LocSpec(ls)) if ls.is_bottom() => WRAP_DOWN,
            (true, true, ElementLoc::LocSpec(ls)) if ls.is_left() => WRAP_UP,
            (true, true, ElementLoc::LocSpec(ls)) if ls.is_right() => WRAP_DOWN,
            (_, _, _) => WRAP_MID,
        };

        let mut tspan_elem = Element::new("tspan", &[]);
        if let Some(ref style) = text_style {
            tspan_elem.set_style_from(style);
        }
        tspan_elem.src_line = orig_elem.src_line;
        if vertical {
            lines = lines.into_iter().rev().collect();
        }

        for (idx, line) in lines.into_iter().enumerate() {
            for (idn, md_span) in line.into_iter().enumerate() {
                let mut text_fragment = md_span.text;
                let mut tspan = tspan_elem.clone();
                if idn == 0 {
                    if vertical {
                        tspan.set_attr("y", &y_str);
                    } else {
                        tspan.set_attr("x", &x_str);
                    }
                }

                if md_span.code {
                    tspan.add_class("d-text-monospace");
                }
                if md_span.bold {
                    tspan.add_class("d-text-bold");
                }
                if md_span.italic {
                    tspan.add_class("d-text-italic");
                }

                let line_offset = if idx == 0 {
                    first_line_offset(line_count, line_spacing)
                } else {
                    line_spacing
                };

                if text_pre {
                    // Replace spaces with non-breaking spaces so they aren't collapsed
                    // by XML processing. This allows pre-formatted multi-line text (e.g. for
                    // code listings)
                    text_fragment = text_fragment.replace(' ', NBSP);
                }

                if idn == 0 {
                    tspan.set_attr(
                        if vertical { "dx" } else { "dy" },
                        &format!("{}em", fstr(line_offset)),
                    );
                }

                tspan.text_content = Some(if text_fragment.is_empty() {
                    // Empty tspans don't take up vertical space, so use a zero-width space.
                    // Without this "a\n\nb" would render three tspans, but it would appear
                    // to have 'b' immediately below 'a' without a blank line between them.
                    ZWSP.to_string()
                } else {
                    text_fragment.to_string()
                });
                text_elements.push(tspan);
            }
        }
    }
    Ok((orig_elem, text_elements))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_string() {
        assert_eq!(get_text_value(r"Hello, \nworld!"), "Hello, \nworld!");

        // when not part of a '\n', '\' is not special
        assert_eq!(get_text_value(r"Hello, world! \1"), "Hello, world! \\1");

        // when precedes '\n', '\' escapes it.
        assert_eq!(get_text_value(r"Hello, \\nworld!"), r"Hello, \nworld!");
    }
}
