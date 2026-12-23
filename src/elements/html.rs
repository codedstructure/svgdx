use super::Element;
use super::containers::is_graphics_element;
use crate::context::{ElementMap, TransformerContext};
use crate::document::{EventKind, InputList, OutputList};
use crate::elements::text::position_relative_box;
use crate::errors::Result;
use crate::style::ContextTheme;
use crate::transform::EventGen;
use crate::types::StyleMap;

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
