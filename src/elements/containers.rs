use super::SvgElement;
use crate::context::{ElementMap, TransformerContext};
use crate::document::{EventKind, OutputList};
use crate::errors::Result;
use crate::style::ContextTheme;
use crate::transform::EventGen;
use crate::types::StyleMap;

/// Container will be used for elements which contain other elements, but have
/// no layout of their own, such as defs, marker, etc.
#[derive(Debug, Clone)]
pub struct Container<'a>(pub &'a SvgElement);

impl EventGen for Container<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        // Special case <svg> elements with an xmlns attribute - passed through
        // transparently, with no bbox calculation.
        if self.0.name() == "svg" && self.0.get_attr("xmlns").is_some() {
            return Ok(self.0.all_events(context).into());
        }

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
/// size/position attributes; inner content is passed through as-is and does not
/// affect the parent bbox.
#[derive(Debug, Clone)]
pub struct ForeignObject<'a>(pub &'a SvgElement);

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
#[derive(Debug, Clone)]
pub struct HtmlElement<'a>(pub &'a SvgElement);

impl HtmlElement<'_> {
    /// Styles for the `<div>`, in increasing order of priority: fixed styles;
    /// theme styles; the `style` attribute of the source `<html>` element.
    fn div_styles(user: &StyleMap, theme: &ContextTheme) -> StyleMap {
        StyleMap::from(vec![
            // styles to fill the `<foreignObject>`
            ("width".to_string(), "100%".to_string()),
            ("height".to_string(), "100%".to_string()),
            ("box-sizing".to_string(), "border-box".to_string()),
            // for readability; can be overridden by user styles
            ("padding".to_string(), "2px".to_string()),
        ])
        .override_with(&theme.html_styles())
        .override_with(user)
    }
}

impl EventGen for HtmlElement<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        const XHTML_NS: &str = "http://www.w3.org/1999/xhtml";

        let mut e = self.0.clone();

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
        e.finalize_layout(context)?;

        context.update_element(&e);
        let bbox = context.get_element_bbox(&e)?;

        // create inner div for content with user styles and xhtml namespace
        let mut div = SvgElement::new("div", &[("xmlns".to_string(), XHTML_NS.to_string())]);
        div.set_styles(Self::div_styles(
            &user_styles,
            &ContextTheme::from_context(context),
        ));

        let mut inner = OutputList::new();
        inner.push(EventKind::Start(div.into()));
        if let Some(content) = self.0.inner_events(context) {
            inner.extend(OutputList::from(content).iter());
        }
        inner.push(EventKind::End("div".to_string()));

        let output = e.render(Some(inner), context)?;
        context.extend_bbox(bbox);
        Ok(output)
    }
}

#[derive(Debug, Clone)]
pub struct GroupElement<'a>(pub &'a SvgElement);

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
pub fn is_graphics_element(el: &SvgElement) -> bool {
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

/// See <https://www.w3.org/TR/SVG11/intro.html#TermContainerElement>
/// Note `specs` is not a standard SVG element, but is used here in similar
/// contexts to the `defs` element.
pub fn is_container_element(el: &SvgElement) -> bool {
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
