use super::Element;
use crate::context::{ElementMap, TransformerContext};
use crate::document::{EventKind, InputList, OutputList};
use crate::elements::text::{inherit_text_layout, position_relative_box};
use crate::errors::Result;
use crate::style::ContextTheme;
use crate::transform::EventGen;
use crate::types::StyleMap;

/// Container will be used for elements which contain other elements, but have
/// no layout of their own, such as defs, marker, etc.
#[derive(Debug, Clone)]
pub struct Container<'a>(pub &'a Element);

impl EventGen for Container<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        let inner = self.0.inner_event_list(context)?;
        let mut new_el = self.0.clone();
        if new_el.name() == "defs" {
            context.clear_bbox();
        } else {
            new_el.content_bbox = context.current_bbox();
            context.update_element(&new_el);
        }
        new_el.render(inner, context)
    }
}

/// ForeignObject elements have rect-like layout semantics based on their own
/// size/position attributes, though are positioned in the output by `transform`;
/// inner content is passed through as-is and does not affect the parent bbox.
#[derive(Debug, Clone)]
pub struct ForeignObject<'a>(pub &'a Element);

impl EventGen for ForeignObject<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        let mut e = self.0.clone();
        e.finalize_layout(context)?;

        context.update_element(&e);
        let bbox = context.get_element_bbox(&e)?;

        let inner = self.0.inner_events(context).map(OutputList::from);
        let output = e.render(inner, context)?;
        context.extend_bbox(bbox);
        Ok(output)
    }
}

/// The presence of an `xmlns` attribute distinguishes 'real' SVG from svgdx;
/// content of real SVG is passed through unprocessed, otherwise it is processed.
///
/// - A root `<svg>` with `xmlns` is passed through as-is, with no layout.
/// - A root `<svg>` without `xmlns` is an svgdx container.
/// - Any other (inner) `<svg>` is analogous to `foreignObject`: it has rect-like
///   layout semantics based on its own size/position attributes (and so can be
///   positioned relative to other elements), and its outer rectangle (if it has
///   one) is what contributes to the parent bbox, rather than any content.
///   This allows SVG from other sources to be included in a document as-is.
#[derive(Debug, Clone)]
pub struct SvgElement<'a>(pub &'a Element);

impl EventGen for SvgElement<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        let real_svg = self.0.has_attr("xmlns");
        if context.is_root_element() {
            if real_svg {
                return Ok(self.0.all_events(context).into());
            }
            return Container(self.0).generate_events(context);
        }

        let mut e = self.0.clone();

        // Sizes with units (e.g. `20cm`) or percentages can't be handled by layout;
        // hide them with a placeholder and restore afterwards. Such an element
        // has no bbox of its own.
        let mut unparseable = Vec::new();
        for key in ["width", "height"] {
            if e.get_num_attr(key).is_err() {
                // safety: get_num_attr() only errors if the attr is present
                unparseable.push((key, e.pop_attr(key).expect("attr present")));
                e.set_attr(key, "0");
            }
        }
        let layout_result = e.finalize_layout(context);
        for (key, value) in &unparseable {
            e.set_attr(key, value);
        }
        layout_result?;

        context.update_element(&e);
        let bbox = if unparseable.is_empty() {
            context.get_element_bbox(&e)?
        } else {
            None
        };

        let inner = if real_svg {
            self.0.inner_events(context).map(OutputList::from)
        } else {
            self.0.inner_event_list(context)?
        };
        let output = e.render(inner, context)?;
        // Content of an inner svg is in its own coordinate system, so its
        // outer rectangle replaces any content bbox.
        if bbox.is_some() {
            context.set_bbox(bbox);
        }
        Ok(output)
    }
}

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

#[derive(Debug, Clone)]
pub struct GroupElement<'a>(pub &'a Element);

impl EventGen for GroupElement<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        // since we synthesize the opening element event here, we need to
        // do any required transformations on the <g> itself here.
        let mut new_el = self.0.clone();

        // get the inner events / bbox first, as some outer element attrs
        // (e.g. `transform` via rotate) may depend on the bbox.
        let inner = self
            .0
            .process_inner_events(new_el.order_index.clone(), context)?;

        // Need bbox to provide center of rotation
        new_el.content_bbox = context.current_bbox();
        new_el.finalize_layout(context)?;

        let mut events = OutputList::new();
        if self.0.is_empty_element() {
            events.push(EventKind::Empty(new_el.clone().into()));
        } else {
            let el_name = new_el.name().to_owned();
            events.push(EventKind::Start(new_el.clone().into()));
            events.extend(inner);
            events.push(EventKind::End(el_name));
        }

        context.update_element(&new_el);

        if self.0.name() == "symbol" {
            // symbols have a size which needs storing in context for evaluating
            // bbox of 'use' elements referencing them, but they don't contribute
            // to the parent bbox.
            context.clear_bbox();
        } else {
            // `bbox()` handles any `transform` attr. Assumes .content_bbox is set.
            context.set_bbox(new_el.bbox()?);
        };
        Ok(events)
    }
}

/// See <https://www.w3.org/TR/SVG11/intro.html#TermGraphicsElement>
/// Note `reuse` is not a standard SVG element, but is used here in similar
/// contexts to the `use` element.
pub fn is_graphics_element(el: &Element) -> bool {
    matches!(
        el.name(),
        "circle"
                | "ellipse"
                | "image"
                | "line"
                | "path"
                | "polygon"
                | "polyline"
                | "rect"
                | "text"
                | "use"
                // Following are non-standard.
                | "reuse"
    )
}

/// Elements where a nested `<html>` element is 'attached' to the element, being
/// generated following it, as though with a `rel` attribute referencing it.
pub fn accepts_html_child(el: &Element) -> bool {
    match el.name() {
        // `text` content is the text itself, and `reuse` content isn't used
        "text" | "reuse" => false,
        // non-standard elements which also have a shape
        "box" | "point" => true,
        _ => is_graphics_element(el),
    }
}

/// See <https://www.w3.org/TR/SVG11/intro.html#TermContainerElement>
/// Note `specs` is not a standard SVG element, but is used here in similar
/// contexts to the `defs` element.
pub fn is_container_element(el: &Element) -> bool {
    matches!(
        el.name(),
        "a" | "defs"
                | "glyph"
                | "g"
                | "marker"
                | "mask"
                | "missing-glyph"
                | "pattern"
                | "svg"
                | "switch"
                | "symbol"
                // Following not listed as 'container elements', but act like it
                | "clipPath"
                | "filter"
                // Following are non-standard.
                | "specs"
    )
}
