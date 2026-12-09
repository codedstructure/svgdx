use super::SvgElement;
use crate::context::{ElementMap, TransformerContext};
use crate::document::{EventKind, OutputList};
use crate::errors::Result;
use crate::transform::EventGen;

/// Container will be used for many elements which contain other elements,
/// but have no independent behaviour, such as defs, linearGradient, etc.
#[derive(Debug, Clone)]
pub struct Container<'a>(pub &'a SvgElement);

impl EventGen for Container<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        let Some(inner_events) = self.0.inner_events(context) else {
            return Ok(OutputList::new());
        };

        // Special case <svg> elements with an xmlns attribute - passed through
        // transparently, with no bbox calculation.
        if self.0.name() == "svg" && self.0.get_attr("xmlns").is_some() {
            return Ok(self.0.all_events(context).into());
        }
        let mut new_el = self.0.clone();

        if is_graphics_element(&new_el) {
            new_el.finalize_layout(context)?;
        }

        if context.config.add_metadata {
            new_el.set_attr("data-src-line", &self.0.src_line.to_string());
        }
        let mut events = OutputList::new();
        events.push(EventKind::Start(new_el.clone().into()));
        let need_inner_processing = inner_events.iter().any(|e| e.element().is_some());
        let evlist = if !need_inner_processing {
            // no inner processing needed - return events as-is
            inner_events.into()
        } else {
            self.0
                .process_inner_events(new_el.order_index.clone(), context)?
        };
        events.extend(evlist);
        events.push(EventKind::End(self.0.name().to_owned()));

        if self.0.name() == "defs" {
            context.clear_bbox();
        } else if self.0.name() == "text" {
            // As with text-only content, a text element with child elements
            // (e.g. tspans) contributes its anchor point to the bbox.
            context.update_element(&new_el);
            let text_bbox = context.get_element_bbox(&new_el)?;
            context.extend_bbox(text_bbox);
        } else if is_container_element(&new_el) {
            new_el.content_bbox = context.current_bbox();
            context.update_element(&new_el);
        }

        Ok(events)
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

/// Elements which are laid out and rendered as a single shape, but may still
/// have inner content such as `<title>`, `<desc>` or (for `foreignObject`) HTML.
/// `text` is excluded as its inner content is part of the text itself.
pub fn is_content_element(el: &SvgElement) -> bool {
    el.name() == "foreignObject" || (el.name() != "text" && is_graphics_element(el))
}

/// See <https://www.w3.org/TR/SVG11/intro.html#TermContainerElement>
/// Note `specs` is not a standard SVG element, but is used here in similar
/// contexts to the `defs` element.
fn is_container_element(el: &SvgElement) -> bool {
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
                // Following not listed as a 'container element', but acts like it
                | "clipPath"
                // Following are non-standard.
                | "specs"
    )
}
