use super::path::{points_to_path, process_path_data};
use super::preprocess::preprocess_dpoints;
use super::{
    ConfigElement, ConnectorType, Container, DefaultsElement, ForElement, ForeignObject,
    GradientElement, GroupElement, HtmlElement, IfElement, LoopElement, ReuseElement, SpecsElement,
    SvgElement, ThemesElement, VarElement, is_connector, is_container_element, process_text_attr,
};
use crate::context::{ContextView, ElementMap, TransformerContext};
use crate::document::{EventKind, InputList, OutputList, Spacing};
use crate::elements::text::{inherit_text_layout, remove_text_layout};
use crate::errors::{Error, Result};
use crate::expr::eval_attr;
use crate::geometry::{BoundingBox, TransformAttr, TransformType};
use crate::style::{Selectable, Stylable};
use crate::transform::{EventGen, process_events};
use crate::types::{AttrMap, ClassList, ElRef, OrderIndex, StyleMap, extract_urlref};
use crate::utils::{fstr, parse_float};

use core::fmt::Display;

impl EventGen for Element {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        context.with_bbox_scope(|context| {
            let ol = context.with_element_scope(self, |context| match self.name() {
                "loop" => LoopElement(self).generate_events(context),
                "config" => ConfigElement(self).generate_events(context),
                "reuse" => ReuseElement(self).generate_events(context),
                "specs" => SpecsElement(self).generate_events(context),
                "themes" => ThemesElement(self).generate_events(context),
                "var" | "varTry" | "varDefault" | "varTryDefault" => {
                    VarElement(self).generate_events(context)
                }
                "if" => IfElement(self).generate_events(context),
                "defaults" => DefaultsElement(self).generate_events(context),
                "for" => ForElement(self).generate_events(context),
                "foreignObject" => ForeignObject(self).generate_events(context),
                "html" => HtmlElement(self).generate_events(context),
                "svg" => SvgElement(self).generate_events(context),
                "g" | "symbol" => GroupElement(self).generate_events(context),
                "linearGradient" | "radialGradient" => {
                    GradientElement(self).generate_events(context)
                }
                _ if is_container_element(self) => Container(self).generate_events(context),
                _ => OtherElement(self).generate_events(context),
            })?;

            if let Some(el_bbox) = context.current_bbox()
                && let Some(clip_bbox) = self.clip_bbox(context)?
            {
                let bbox = el_bbox.intersect(&clip_bbox);
                context.set_bbox(bbox);
                let mut el = self.clone();
                el.content_bbox = bbox;
                context.update_element(&el);
            }

            Ok(ol)
        })
    }
}

#[derive(Debug, Clone)]
struct OtherElement<'a>(pub &'a Element);

impl EventGen for OtherElement<'_> {
    fn generate_events(&self, context: &mut TransformerContext) -> Result<OutputList> {
        let mut e = self.0.clone();

        e.finalize_layout(context)?;

        context.update_element(&e);
        let mut bb = context.get_element_bbox(&e)?;

        // references to a library (href="#lib:id") are rewritten to href="#id"; the relevant
        // fragment from the library is marked for inclusion in the output. Note this won't
        // apply to <reuse> (where the fragment is duplicated for the instance) as that uses a
        // different generate_events() path.
        if let Some(ElRef::LibraryId(lib, id)) = e.get_attr("href").and_then(|h| h.parse().ok())
            && let Some(library) = context.get_library(&lib)
            && library.lookup(&id).is_some()
            && library.mark_used(&id)
        {
            e.set_attr("href", &format!("#{id}"));
        }

        let attr_html = e.html_from_attr()?;
        // output from any nested `html` elements, which is to follow this element
        let (mut inner, nested_html) =
            context.with_attached_scope(|context| e.inner_event_list(context))?;
        let has_html = attr_html.is_some() || !nested_html.is_empty();

        // only modify what is output, as later references to `e` need the original
        let mut output_el = e.clone();
        if has_html {
            output_el.remove_attrs(&["html", "html-style"]);
            remove_text_layout(&mut output_el);
        }
        if !nested_html.is_empty()
            && inner.iter().all(|events| {
                events
                    .iter()
                    .all(|ev| matches!(ev.event, EventKind::Spacing(_)))
            })
        {
            // nothing else is left, so this becomes an empty element
            output_el.event_range = None;
            inner = None;
        }
        let mut output = output_el.render(inner, context)?;

        if self.0.name == "point" {
            // point elements don't contribute to parent bounding box,
            // and are primarily used for update_element() side-effects.
            // (They can generate text though, so not rejected earlier.)
            bb = None;
        }
        context.extend_bbox(bb);

        if let Some((html, content)) = attr_html {
            output.extend(HtmlElement::render_html(html, Some(&e), Some(content), context)?.iter());
        }
        output.extend(nested_html.iter());
        if has_html {
            // generating html elements repositioned 'current element'
            context.update_element(&e);
        }
        Ok(output)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    name: String,
    pub library: Option<String>,
    pub original: String,
    attrs: AttrMap,
    classes: ClassList,
    styles: StyleMap,
    pub text_content: Option<String>,
    pub order_index: OrderIndex,
    pub indent: usize,
    pub src_line: usize,
    /// records the source line of elements instanced (perhaps recursively)
    /// from a `<reuse>` element.
    instance_origin_line: Option<usize>,
    pub event_range: Option<(usize, usize)>,
    pub content_bbox: Option<BoundingBox>,
}

impl Display for Element {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{}", self.name)?;
        if !self.attrs.is_empty() {
            write!(f, " {}", self.attrs)?;
        }
        let c = self.get_classes().join(" ");
        if !c.is_empty() {
            write!(f, r#" class="{c}""#)?;
        }
        let s = self.styles.to_string();
        if !s.is_empty() {
            write!(f, r#" style="{s}""#)?;
        }
        write!(f, ">")?;
        Ok(())
    }
}

impl Selectable for Element {
    fn name(&self) -> &str {
        self.name()
    }

    fn get_classes(&self) -> Vec<String> {
        self.get_classes()
    }
}

impl Stylable for Element {
    fn apply_styles(&mut self, styles: &StyleMap) {
        self.apply_auto_styles(styles);
    }
}

/// Push Start, Text and End events for an element with text content
fn push_text_events(events: &mut OutputList, elem: &Element, end_tag: &str) -> Result<()> {
    let Some(value) = &elem.text_content else {
        return Err(Error::InternalLogic(
            "text element should have content".to_owned(),
        ));
    };
    events.push(EventKind::Start(elem.clone().into()));
    events.push(EventKind::Text(value.clone()));
    events.push(EventKind::End(end_tag.to_string()));
    Ok(())
}

impl Element {
    pub fn new(name: &str, attrs: &[(String, String)]) -> Self {
        let mut attr_map = AttrMap::new();
        let mut classes = ClassList::new();
        let mut styles = StyleMap::new();

        for (key, value) in attrs {
            if key == "class" {
                for c in value.split(' ') {
                    classes.insert(c.to_string());
                }
            } else if key == "style" {
                if let Ok(s) = value.parse() {
                    styles = s;
                } else {
                    // If parsing fails, treat as a regular attribute -
                    // at least it will get round-tripped.
                    attr_map.insert(key.to_string(), value.to_string());
                }
            } else {
                attr_map.insert(key.to_string(), value.to_string());
            }
        }
        Self {
            name: name.to_string(),
            library: None,
            original: format!("<{name} {attr_map}>"),
            attrs: attr_map.clone(),
            classes,
            styles,
            text_content: None,
            order_index: OrderIndex::default(),
            indent: 0,
            src_line: 0,
            instance_origin_line: None,
            event_range: None,
            content_bbox: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
    }

    pub fn add_class(&mut self, class: &str) {
        self.classes.insert(class.to_string());
    }

    pub fn add_classes(&mut self, classes: &ClassList) {
        for class in classes {
            self.add_class(class);
        }
    }

    pub fn add_classes_from(&mut self, other: &Self) {
        for class in other.get_classes() {
            self.add_class(&class);
        }
    }

    pub fn set_classes(&mut self, classes: &[String]) {
        self.classes.clear();
        for class in classes {
            self.add_class(class);
        }
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.classes.contains(class)
    }

    /// Remove a class from the element, returning `true` if the class was present
    pub fn pop_class(&mut self, class: &str) -> bool {
        self.classes.remove(class)
    }

    pub fn get_classes(&self) -> Vec<String> {
        self.classes.to_vec()
    }

    pub fn add_style(&mut self, key: &str, value: &str) {
        self.styles.insert(key.to_string(), value.to_string());
    }

    pub fn add_auto_style(&mut self, key: &str, value: &str) {
        // Add a style only if it doesn't already exist
        if !self.styles.contains_key(key) {
            self.add_style(key, value);
        }
    }

    pub fn apply_auto_styles(&mut self, styles: &StyleMap) {
        self.styles = self.styles.merge_styles(styles);
    }

    pub fn add_styles_from(&mut self, other: &Self) {
        for (key, value) in &other.styles {
            // TODO: should this be an add_auto_style?
            self.add_style(key, value);
        }
    }

    pub fn get_styles(&self) -> &StyleMap {
        &self.styles
    }

    pub fn set_styles(&mut self, styles: StyleMap) {
        self.styles = styles;
    }

    pub fn set_style_from(&mut self, style: &str) {
        if let Ok(styles) = style.parse() {
            self.styles = styles;
        } else {
            // malformed style, treat as a regular attribute
            self.attrs.insert("style".to_string(), style.to_string());
        }
    }

    pub fn has_attr(&self, key: &str) -> bool {
        self.attrs.contains_key(key)
    }

    fn replace_attrs(&mut self, attrs: AttrMap) {
        self.attrs = attrs;
    }

    #[must_use]
    pub fn without_attr(&self, key: &str) -> Self {
        let attrs: Vec<(String, String)> = self
            .attrs
            .clone()
            .into_iter()
            .filter(|(k, _v)| k != key)
            .collect();
        let mut element = self.clone();
        element.replace_attrs(attrs.into());
        element
    }

    /// copy attributes, classes and indentation from another element,
    /// returning the merged element
    #[must_use]
    pub fn with_attrs_from(&self, other: &Self) -> Self {
        let mut attrs = self.attrs.clone();
        for (k, v) in &other.attrs {
            attrs.insert(k, v);
        }
        let mut element = other.clone();
        element.replace_attrs(attrs);
        // Everything but the name and any attrs unique to the original element
        // is from the other element.
        element.name.clone_from(&self.name);
        element
    }

    pub fn pop_attr(&mut self, key: &str) -> Option<String> {
        self.attrs.pop(key)
    }

    pub fn remove_attrs(&mut self, keys: &[&str]) {
        for key in keys {
            self.pop_attr(key);
        }
    }

    pub fn get_attr(&self, key: &str) -> Option<&str> {
        self.attrs.get(key)
    }

    pub fn set_attr(&mut self, key: &str, value: &str) {
        self.attrs.insert(key, value);
    }

    /// set an attribute key/value if the key does not already exist
    pub fn set_default_attr(&mut self, key: &str, value: &str) {
        if !self.has_attr(key) {
            self.set_attr(key, value);
        }
    }

    /// Get a numeric attribute, returning None if absent, Err if not a valid number.
    pub fn get_num_attr(&self, key: &str) -> Result<Option<f32>> {
        self.get_attr(key).map(parse_float).transpose()
    }

    /// Set an attribute to a formatted numeric value.
    pub fn set_num_attr(&mut self, key: &str, value: f32) {
        self.set_attr(key, &fstr(value));
    }

    /// Set a default attribute to a formatted numeric value (only if key is absent).
    pub fn set_default_num_attr(&mut self, key: &str, value: f32) {
        if !self.has_attr(key) {
            self.set_num_attr(key, value);
        }
    }

    /// Pop an attribute and parse as numeric, returning None if absent, Err if not a valid number.
    pub fn pop_num_attr(&mut self, key: &str) -> Result<Option<f32>> {
        self.pop_attr(key).map(|v| parse_float(&v)).transpose()
    }

    /// order-preserving attribute list
    pub fn get_attrs(&self) -> Vec<(String, String)> {
        self.attrs.to_vec()
    }

    /// get attrs including styles and classes
    pub fn get_full_attrs(&self) -> Vec<(String, String)> {
        let mut all_attrs = self.attrs.to_vec();
        if !self.styles.is_empty() {
            all_attrs.push(("style".to_string(), self.styles.to_string()));
        }
        if !self.classes.is_empty() {
            all_attrs.push(("class".to_string(), self.get_classes().join(" ")));
        }
        all_attrs
    }
}

impl Element {
    pub fn inner_events(&self, context: &TransformerContext) -> Option<InputList> {
        if let Some((start, end)) = self.event_range {
            // empty events will have end == start
            if end > start
                && let Some(events) = context.events.get(&self.library)
            {
                return Some(InputList::from(&events[start + 1..end]));
            }
        }
        None
    }

    /// process element's inner events, rebasing them under given order index
    pub fn process_inner_events(
        &self,
        oi_base: OrderIndex,
        context: &mut TransformerContext,
    ) -> Result<OutputList> {
        if let Some(mut inner_events) = self.inner_events(context) {
            inner_events.rebase_under(oi_base);
            if let Some(line) = self.instance_origin_line {
                inner_events.set_common_src_line(line);
            }
            process_events(inner_events, context)
        } else {
            Ok(OutputList::new())
        }
    }

    pub fn all_events(&self, context: &TransformerContext) -> InputList {
        if let Some((start, end)) = self.event_range {
            if let Some(events) = context.events.get(&self.library) {
                InputList::from(&events[start..end + 1])
            } else {
                InputList::new()
            }
        } else {
            InputList::new()
        }
    }

    /// Processed output events for the inner content of an element, or `None` if empty.
    /// Content without child elements (e.g. text) is passed through as-is.
    pub fn inner_event_list(&self, context: &mut TransformerContext) -> Result<Option<OutputList>> {
        let Some(inner_events) = self.inner_events(context) else {
            return Ok(None);
        };
        if inner_events.iter().any(|ev| ev.element().is_some()) {
            self.process_inner_events(self.order_index.clone(), context)
                .map(Some)
        } else {
            Ok(Some(inner_events.into()))
        }
    }

    /// Generate the final output events for this element, wrapping any `inner` content.
    pub fn render(
        &self,
        inner: Option<OutputList>,
        context: &mut TransformerContext,
    ) -> Result<OutputList> {
        let mut output = OutputList::new();
        let mut inner = inner;
        for svg_ev in self.element_events(context)? {
            let has_inner =
                inner.is_some() && matches!(svg_ev, EventKind::Empty(_) | EventKind::Start(_));
            let is_empty = matches!(svg_ev, EventKind::Empty(_)) && !has_inner;
            let adapted = if let EventKind::Empty(mut raw) | EventKind::Start(mut raw) = svg_ev {
                let attrs = raw.get_attrs_mut();
                attrs.retain(|(k, _v)| k != "data-src-line" && k != "_" && k != "__");

                // Add 'data-src-line' for all elements generated by input `element`
                if context.config.add_metadata {
                    attrs.push(("data-src-line".into(), self.src_line.to_string()));
                }
                if is_empty {
                    EventKind::Empty(raw)
                } else {
                    EventKind::Start(raw)
                }
            } else {
                svg_ev
            };
            output.push(adapted);
            // Inner content belongs to the element itself, which is the first
            // Start / Empty event (any text elements generated from a `text`
            // attribute follow it).
            if has_inner && let Some(inner) = inner.take() {
                output.extend(inner);
                output.push(EventKind::End(self.name.clone()));
            }
        }
        Ok(output)
    }

    /// Process a given `Element` into a list of `SvgEvent`s
    // TODO: would be nice to make this infallible and have any potential errors handled earlier.
    fn element_events(&self, ctx: &mut TransformerContext) -> Result<OutputList> {
        let mut events = OutputList::new();

        if ctx.config.debug {
            // Prefix replaced element(s) with a representation of the original element
            //
            // Replace double quote with backtick to avoid messy XML entity conversion
            // (i.e. &quot; or &apos; if single quotes were used)
            events.push(EventKind::Comment(
                format!(" {} ", self.original)
                    .replace('"', "`")
                    .replace(['<', '>'], ""),
            ));
            events.push(Spacing::LineBreak);
        }

        // Standard comment: expressions & variables are evaluated.
        if let Some(comment) = self.get_attr("_") {
            // Expressions in comments are evaluated
            let value = eval_attr(comment, ctx)?;
            events.push(EventKind::Comment(format!(" {value} ")));
            events.push(Spacing::LineBreak);
        }

        // 'Raw' comment: no evaluation of expressions occurs here
        if let Some(comment) = self.get_attr("__") {
            events.push(EventKind::Comment(format!(" {comment} ")));
            events.push(Spacing::LineBreak);
        }

        // Some elements don't generate text themselves, but can have
        // associated text.
        // TODO: refactor this method to handle text event gen better
        let phantom = matches!(self.name(), "point" | "box");

        if self.has_attr("text") || self.has_attr("md") {
            let (orig_elem, text_elements) = process_text_attr(self, ctx)?;

            if orig_elem.name != "text" && !phantom {
                // We only care about the original element if it wasn't a text element
                // (otherwise we generate a useless empty text element for the original)
                events.push(EventKind::Empty(orig_elem.into()));
                if !text_elements.is_empty() {
                    events.push(Spacing::LineBreak);
                }
            }
            match text_elements.as_slice() {
                [] => {}
                [elem] => push_text_events(&mut events, elem, "text")?,
                _ => {
                    // Multiple text spans
                    let text_elem = &text_elements[0];
                    events.push(EventKind::Start(text_elem.clone().into()));
                    events.push(Spacing::LineBreak);
                    for elem in &text_elements[1..] {
                        // Note: we can't insert a Spacing::LineBreak here as whitespace
                        // following a tspan is compressed to a single space and causes
                        // misalignment - see https://stackoverflow.com/q/41364908
                        push_text_events(&mut events, elem, "tspan")?;
                    }
                    events.push(Spacing::LineBreak);
                    events.push(EventKind::End("text".to_string()));
                }
            }
        } else if !phantom {
            if self.is_empty_element() {
                events.push(EventKind::Empty(self.clone().into()));
            } else {
                events.push(EventKind::Start(self.clone().into()));
            }
        }

        Ok(events)
    }

    /// For an element with an `html` attribute, return an equivalent `html` element
    /// (with its content) to be generated relative to this one.
    ///
    /// `html-style` is the `style` of the generated element.
    fn html_from_attr(&self) -> Result<Option<(Element, InputList)>> {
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

    pub fn set_indent(&mut self, indent: usize) {
        self.indent = indent;
    }

    pub fn set_src_line(&mut self, line: usize) {
        self.src_line = line;
    }

    pub fn set_instance_origin_line(&mut self, line: usize) {
        self.instance_origin_line = Some(line);
    }

    pub fn set_order_index(&mut self, order_index: &OrderIndex) {
        self.order_index = order_index.clone();
    }

    pub fn set_event_range(&mut self, range: (usize, usize)) {
        self.event_range = Some(range);
    }

    pub fn is_empty_element(&self) -> bool {
        if let Some((start, end)) = self.event_range {
            start == end
        } else {
            true
        }
    }
}

impl Element {
    pub fn prepare_element(&mut self, ctx: &mut TransformerContext) -> Result<()> {
        self.eval_attributes(ctx)?;
        self.expand_compound_attributes()?;
        self.expand_relspec_attributes(ctx);
        self.transmute(ctx)?;
        Ok(())
    }

    pub fn finalize_layout(&mut self, ctx: &mut impl ContextView) -> Result<()> {
        let mut pos = self.resolve_position(ctx)?;
        pos = self.reposition_content_to_origin(&pos, ctx)?;
        pos.set_position_attrs(self);
        // rotation requires a bbox to identify center of rotation; for `<use>`
        // elements derive from context and inject via `content_bbox`. Allows
        // handle_rotation to be independent of context.
        if self.name() == "use"
            && self.content_bbox.is_none()
            && let Some(bbox) = ctx.get_element_bbox(self)?
        {
            self.content_bbox = Some(bbox);
        }
        self.handle_rotation()?;
        Ok(())
    }

    fn transmute(&mut self, ctx: &mut TransformerContext) -> Result<()> {
        if self.name() == "path"
            && let Some(d) = self.get_attr("d")
        {
            // Path expressions are evaluated during path parsing so repeated commands
            // can resolve dynamic values independently.
            let d = preprocess_dpoints(d);
            // TODO: because this sets content_bbox, it's really a `finalize_layout`
            // operation, but don't want to split it out (keep single pass). Really
            // need to have prepare_element() (i.e. transmute) and finalize_layout()
            // be part of a common per-element-type trait function.
            let (processed_d, path_bbox) = process_path_data(&d, ctx)?;
            self.content_bbox = path_bbox;

            self.set_attr("d", &processed_d);
        }

        if is_connector(self) {
            let conn = ConnectorType::from_element(self, ctx)?;
            // replace with rendered connection element
            *self = conn.render(ctx)?;
        }

        if let ("polyline" | "polygon", Some(points)) = (self.name(), self.get_attr("points")) {
            self.set_attr("points", &preprocess_dpoints(points));
        }

        if let (Some(_), Some(_)) = (self.get_attr("corner-radius"), self.get_attr("points")) {
            let path_el = points_to_path(self);
            if let Ok(r) = path_el {
                *self = r;
            }
        }

        Ok(())
    }

    // Evaluate any expressions (e.g. var lookups or {{..}} blocks) in attributes
    // TODO: this is not idempotent in the case of e.g. RNG lookups, so should only
    // be called once per element; currently a bit ad-hoc.
    pub fn eval_attributes(&mut self, ctx: &impl ContextView) -> Result<()> {
        // Resolve any attributes
        for (key, value) in self.attrs.clone() {
            if key == "__" || (self.name == "path" && key == "d") {
                // Raw comments and path 'd' attrs are not evaluated
                continue;
            }
            let replace = eval_attr(&value, ctx)?;
            self.set_attr(&key, &replace);
        }
        // Classes are handled separately to other attributes
        for class in &self.get_classes() {
            self.pop_class(class);
            let new = eval_attr(class, ctx)?;
            for class in new.split_whitespace() {
                self.add_class(class);
            }
        }
        for (key, value) in self.styles.clone() {
            let replace = eval_attr(&value, ctx)?;
            self.styles.insert(key, replace);
        }

        Ok(())
    }

    /// Parsed `transform` attribute; empty if the element doesn't have one.
    pub fn transform_attr(&self) -> Result<TransformAttr> {
        Ok(self
            .get_attr("transform")
            .map(str::parse)
            .transpose()?
            .unwrap_or_default())
    }

    /// Add a transformation which is applied *first* (i.e. innermost).
    ///
    /// This works on by *appending* to the attribute string; transforms are
    /// applied to points in right-to-left order.
    pub fn append_transform(&mut self, xfrm: TransformType) {
        let value = match self.get_attr("transform") {
            Some(existing) => format!("{existing} {xfrm}"),
            None => xfrm.to_string(),
        };
        self.set_attr("transform", &value);
    }

    /// Add a transformation which is applied *last* (i.e. outermost).
    ///
    /// This works on by *prepending* to the attribute string; transforms are
    /// applied to points in right-to-left order.
    pub fn prepend_transform(&mut self, xfrm: TransformType) {
        let value = match self.pop_attr("transform") {
            Some(existing) => format!("{xfrm} {existing}"),
            None => xfrm.to_string(),
        };
        self.set_attr("transform", &value);
    }

    /// Bounding box of the `clipPath` referenced by this element's `clip-path`
    /// attribute, if any.
    pub fn clip_bbox(&self, ctx: &impl ElementMap) -> Result<Option<BoundingBox>> {
        let Some(clip_path) = self.get_attr("clip-path") else {
            return Ok(None);
        };
        let clip_id = extract_urlref(clip_path)
            .ok_or_else(|| Error::InvalidValue("clip-path".into(), clip_path.into()))?;
        let clip_el = ctx
            .get_element(&clip_id)
            .ok_or_else(|| Error::Reference(clip_id))?;
        if clip_el.name() == "clipPath" {
            ctx.get_element_bbox(clip_el)
        } else {
            Ok(None)
        }
    }

    pub fn handle_rotation(&mut self) -> Result<()> {
        let angle = self.pop_num_attr("rotate")?;
        // determine center of rotation; default center of bbox
        let rot_loc = self
            .pop_attr("rotate-loc")
            .unwrap_or("c".to_string())
            .parse()?;
        let Some(angle) = angle else {
            return Ok(());
        };

        // bbox() handles existing transform attrs, but not the rotate/rotate-loc
        // attributes that we've just popped.
        let unrotated_bbox = self.bbox()?;
        if let Some((cx, cy)) = unrotated_bbox.map(|bb| bb.locspec(rot_loc)) {
            // rotation should be the outermost transform (transforms apply right-to-left)
            self.prepend_transform(TransformType::Rotate(angle, cx, cy));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transform_attr() {
        let mut el = Element::new("rect", &[]);
        let bbox = BoundingBox::new(0., 0., 10., 5.);
        assert!(el.transform_attr().unwrap().is_empty());
        assert_eq!(el.transform_attr().unwrap().apply(&bbox).unwrap(), bbox);

        el.set_attr("transform", "translate(10, 20)");
        assert_eq!(
            el.transform_attr().unwrap().apply(&bbox).unwrap(),
            BoundingBox::new(10., 20., 20., 25.)
        );

        el.set_attr("transform", "blob(1)");
        assert!(el.transform_attr().is_err());
    }

    #[test]
    fn test_compose_transforms() {
        let mut el = Element::new("g", &[]);
        el.append_transform(TransformType::Scale(2., 2.));
        assert_eq!(el.get_attr("transform"), Some("scale(2)"));
        el.append_transform(TransformType::Translate(1., 1.));
        el.prepend_transform(TransformType::Rotate(90., 0., 0.));
        assert_eq!(
            el.get_attr("transform"),
            Some("rotate(90) scale(2) translate(1, 1)")
        );
    }
}
