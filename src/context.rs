use crate::TransformConfig;
use crate::document::{InputEvent, Library, parse_library};
use crate::elements::{SvgElement, is_layout_element};
use crate::errors::{Error, Result};
use crate::expr::eval_attr;
use crate::geometry::{BoundingBox, BoundingBoxBuilder, Size, TransformAttr};
use crate::scope::ScopeStack;
use crate::style::{ThemeDef, ThemeType, builtin_theme};
use crate::types::{ElRef, OrderIndex, extract_urlref, parse_float};

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::{Deref, DerefMut};

use rand::prelude::*;
use rand_pcg::Pcg32;

pub struct TransformerContext {
    /// Map of element `id` to corresponding OrderIndex
    id_map: HashMap<String, OrderIndex>,
    /// Original state of given element; used for `reuse` elements
    original_map: HashMap<String, SvgElement>,
    /// Tree of handled elements by OrderIndex, may be updated during processing
    index_map: BTreeMap<OrderIndex, SvgElement>,
    /// Current order index of the element being processed
    current_index: OrderIndex,
    /// Stack of scopes, storing defaults and variables.
    scope_stack: ScopeStack,
    /// Pcg32 is used as it is both seedable and portable.
    rng: RefCell<Pcg32>,
    /// Is this a 'real' SVG doc, or just a fragment?
    pub real_svg: bool,
    /// Bounding box accumulated for the overall output.
    pub overall_bbox: BoundingBoxBuilder,
    /// Local bounds for nested event processing, before parent transforms and clipping.
    bbox_scopes: Vec<BoundingBoxBuilder>,
    /// The event-representation of the entire input SVG
    pub events: HashMap<Option<String>, Vec<InputEvent>>,
    /// Config of transformer processing; updated by `<config>` elements
    pub config: TransformConfig,
    /// Included libraries
    libraries: Vec<Library>,
    /// Set of custom element names registered via `<specs element="...">`
    named_spec_map: HashSet<String>,
    /// Themes registered via `<themes>` elements
    themes: HashMap<String, ThemeDef>,
}

impl Default for TransformerContext {
    fn default() -> Self {
        let mut ctx = Self {
            original_map: HashMap::new(),
            index_map: BTreeMap::new(),
            id_map: HashMap::new(),
            current_index: OrderIndex::new(0),
            scope_stack: ScopeStack::new(),
            rng: RefCell::new(Pcg32::seed_from_u64(0)),
            real_svg: false,
            overall_bbox: BoundingBoxBuilder::new(),
            bbox_scopes: Vec::new(),
            events: HashMap::new(),
            config: TransformConfig::default(),
            libraries: Vec::new(),
            named_spec_map: HashSet::new(),
            themes: HashMap::new(),
        };
        // Evaluate the default theme so theme variables are always set.
        ctx.apply_theme(&ThemeType::default())
            .expect("default theme must be built-in");
        ctx
    }
}

pub trait ElementMap {
    fn set_current_element(&mut self, _el: &SvgElement);
    fn get_element(&self, elref: &ElRef) -> Option<&SvgElement>;
    fn get_element_bbox(&self, el: &SvgElement) -> Result<Option<BoundingBox>>;
    fn get_element_size(&self, el: &SvgElement) -> Result<Option<Size>>;
    fn get_target_element(&self, el: &SvgElement) -> Result<SvgElement> {
        Ok(el.clone())
    }
}

pub trait VariableMap {
    fn get_var(&self, name: &str) -> Option<String>;
    fn get_rng(&self) -> &RefCell<Pcg32>;
}

pub trait ContextView: ElementMap + VariableMap {}

impl ElementMap for TransformerContext {
    /// mark the current element as being processed.
    ///
    /// used when determining relative ElRef offsets.
    fn set_current_element(&mut self, el: &SvgElement) {
        self.current_index = el.order_index.clone();
        self.index_map.insert(el.order_index.clone(), el.clone());
    }

    fn get_element(&self, elref: &ElRef) -> Option<&SvgElement> {
        match elref {
            ElRef::Id(id) => self.get_element_by_id(id),
            ElRef::LibraryId(lib, id) => self
                .get_library(lib.as_str())
                .and_then(|library| library.lookup(id)),
            ElRef::Prev(num) => self.get_element_offset(-(num.get() as isize)),
            ElRef::Next(num) => self.get_element_offset(num.get() as isize),
        }
    }

    fn get_element_size(&self, el: &SvgElement) -> Result<Option<Size>> {
        let target_el = self.get_target_element(el)?;
        let el_size = target_el.size(self)?;

        Ok(el_size)
    }

    fn get_target_element(&self, el: &SvgElement) -> Result<SvgElement> {
        use crate::types::OrderIndex; // used for circular reference detection

        // TODO: this uses OrderIndex to uniquely identify elements, but that's a bit
        // of a hack. In particular using `id` or `href` is insufficient, as doesn't
        // cope with '^' where the target might not even have an id. Would be better
        // to assign a dedicated internal ID to every element and use that.
        let mut seen: Vec<OrderIndex> = vec![];
        let mut element = el;

        while let "use" | "reuse" = element.name() {
            let href = element
                .get_attr("href")
                .ok_or_else(|| Error::MissingAttr("href".to_owned()))?;
            let elref = href.parse()?;
            if let Some(el) = self.get_element(&elref) {
                if seen.contains(&el.order_index) {
                    return Err(Error::CircularRef(format!("{elref} already seen")));
                }
                seen.push(el.order_index.clone());
                element = el;
            } else {
                return Err(Error::Reference(elref));
            }
        }
        Ok(element.clone())
    }

    fn get_element_bbox(&self, el: &SvgElement) -> Result<Option<BoundingBox>> {
        let target_el = self.get_target_element(el)?;

        // Elements with unresolved containment derive their geometry from other elements
        // and must not report a bbox based on additional or default-injected attrs.
        if target_el.has_attr("surround") || target_el.has_attr("inside") {
            return Err(Error::MissingBBox(format!(
                "Unresolved containment: {target_el}"
            )));
        }

        let mut el_bbox = target_el.bbox()?;

        // TODO: move following to element::bbox() ?
        if let "use" | "reuse" = el.name() {
            // assumes el has already had position & attributes resolved
            let translate_x = el.get_attr("x");
            let translate_y = el.get_attr("y");
            if (translate_x.is_some() || translate_y.is_some())
                && let Some(bbox) = &mut el_bbox
            {
                el_bbox = Some(bbox.translated(
                    translate_x.map(parse_float).unwrap_or(Ok(0.))?,
                    translate_y.map(parse_float).unwrap_or(Ok(0.))?,
                ));
            }
            // apply any `transform` attr transformations from the use/reuse itself to the bbox
            // TODO: applying transform happens here for use/reuse, below in this function
            // for the surrounding elements, and elsewhere in svgdx; should all be done
            // in one place.
            if let (Some(transform), Some(bbox)) = (el.get_attr("transform"), &mut el_bbox) {
                let transform: TransformAttr = transform.parse()?;
                el_bbox = Some(transform.apply(bbox)?);
            }
        }

        // TODO: this logic is duplicated in `impl EventGen for SvgElement` so
        // it works in both '^' contexts and root SVG bbox generation context.
        // Can't just move this to SvgElement::bbox() as it needs ElementMap.
        if let (Some(clip_path), Some(bbox)) = (el.get_attr("clip-path"), &mut el_bbox) {
            let clip_id = extract_urlref(clip_path)
                .ok_or_else(|| Error::InvalidValue("clip-path".into(), clip_path.into()))?;
            let clip_el = self
                .get_element(&clip_id)
                .ok_or_else(|| Error::Reference(clip_id))?;
            if let ("clipPath", Some(clip_bbox)) = (clip_el.name(), self.get_element_bbox(clip_el)?)
            {
                el_bbox = bbox.intersect(&clip_bbox);
            }
        }

        // determine how many levels up we need to go to find common ancestor. OrderIndex is already
        // a path from root to element, so we can use that and see where they diverge.
        // TODO: this (probably) assumes that current is 'untransformed' relative to target;
        // may need to apply inverse transforms on current heading up to common ancestor, then
        // apply target transforms from there down to target?
        if let Some(bbox) = &mut el_bbox {
            let common_prefix = self.current_index.common_prefix(&target_el.order_index);
            // examine each element from common parent down to target
            // apply any transforms beyond common ancestor
            for oi in target_el
                .order_index
                .ancestors()
                .iter()
                .skip(common_prefix.depth())
            {
                if let Some(el) = self.index_map.get(oi) {
                    // any positional attrs on a group imply it hasn't yet been
                    // processed into a transform yet.
                    if el.pos_by_transform() && el.has_pos_attrs() {
                        // hasn't yet been expanded -> reference error.
                        return Err(Error::MissingBBox(format!(
                            "Element at {} has unexpanded position attribute",
                            oi
                        )));
                    }
                    if let Some(xfrm_attr) = el.get_attr("transform") {
                        let xfrm: TransformAttr = xfrm_attr.parse().unwrap_or_default();
                        *bbox = xfrm.apply(bbox)?;
                    }
                }
            }
        }

        Ok(el_bbox)
    }
}

impl VariableMap for TransformerContext {
    /// Lookup variable in either parent attribute values or global variables
    /// set using the `<var>` element.
    fn get_var(&self, name: &str) -> Option<String> {
        self.scope_stack.get_var(name)
    }

    fn get_rng(&self) -> &RefCell<Pcg32> {
        &self.rng
    }
}

impl ContextView for TransformerContext {}

impl TransformerContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a new `TransformerContext` from a given config object.
    ///
    /// Note the config object is cloned and stored in the context.
    pub fn from_config(config: &TransformConfig) -> Self {
        let mut ctx = Self::default();
        // Only a custom theme (which cannot be resolved before any
        // `<themes>` element is processed) can fail; keep the default theme.
        let _ = ctx.set_config(config.clone());
        ctx
    }

    pub fn register_theme(&mut self, theme: ThemeDef) {
        self.themes.insert(theme.name.clone(), theme);
    }

    fn find_theme(&self, name: &str) -> Option<ThemeDef> {
        self.themes
            .get(name)
            .cloned()
            .or_else(|| builtin_theme(name).cloned())
    }

    /// Evaluate the named theme, setting the `_theme_*` variables.
    ///
    /// Values not specified by the theme are taken from the 'default' theme.
    pub fn apply_theme(&mut self, theme: &ThemeType) -> Result<()> {
        let name = theme.to_string();
        let def = self
            .find_theme(&name)
            .ok_or_else(|| Error::InvalidValue("unknown theme".into(), name.clone()))?;
        if name != ThemeType::Default.to_string()
            && let Some(default_def) = self.find_theme(&ThemeType::Default.to_string())
        {
            default_def.apply(self)?;
        }
        def.apply(self)
    }

    /// Update the config; if the theme has changed it is evaluated, before
    /// any `vars` from the config are set so these may override theme values.
    pub fn set_config(&mut self, config: TransformConfig) -> Result<()> {
        if config.theme != self.config.theme {
            self.apply_theme(&config.theme)?;
        }
        self.seed_rng(config.seed);
        for (k, v) in &config.vars {
            self.set_var(k.as_str(), v.as_str());
        }

        // clear any existing _library_ events
        self.events.retain(|key, _| key.is_none());
        // parse and inject library events into the context
        self.libraries = config
            .library_sources
            .iter()
            .filter_map(|source| parse_library(source.to_string()).ok())
            .collect();
        for library in &self.libraries {
            self.events
                .insert(Some(library.name.clone()), library.events.events.clone());
        }
        self.config = config;
        Ok(())
    }

    pub fn set_events(&mut self, events: Vec<InputEvent>) {
        self.events.insert(None, events);
    }

    pub fn get_library(&self, name: &str) -> Option<&Library> {
        self.libraries.iter().find(|lib| lib.name == name)
    }

    pub fn libraries(&self) -> &[Library] {
        &self.libraries
    }

    pub fn get_original_element(&self, elref: &ElRef) -> Option<&SvgElement> {
        match elref {
            ElRef::Id(id) => self.original_map.get(id),
            ElRef::LibraryId(..) => self.get_element(elref),
            ElRef::Prev(num) => self.get_element_offset(-(num.get() as isize)),
            ElRef::Next(num) => self.get_element_offset(num.get() as isize),
        }
    }

    pub fn get_element_by_id(&self, id: &str) -> Option<&SvgElement> {
        self.id_map.get(id).and_then(|oi| self.index_map.get(oi))
    }

    pub fn register_named_spec(&mut self, name: String, el: SvgElement) {
        self.original_map.entry(name.clone()).or_insert(el);
        self.named_spec_map.insert(name);
    }

    pub fn is_named_spec(&self, name: &str) -> bool {
        self.named_spec_map.contains(name)
    }

    /// Are we in a `<specs>` block?
    pub fn in_specs(&self) -> bool {
        self.scope_stack.in_specs()
    }

    /// Are we in a `<defaults>` block?
    pub fn in_defaults(&self) -> bool {
        self.scope_stack.in_defaults()
    }

    pub fn seed_rng(&mut self, seed: u64) {
        self.rng = RefCell::new(Pcg32::seed_from_u64(seed));
    }

    pub fn set_element_default(&mut self, el: &SvgElement) {
        self.scope_stack.set_element_default(el);
    }

    pub fn apply_defaults(&mut self, el: &mut SvgElement) {
        self.scope_stack.apply_defaults(el);
    }

    pub fn set_var(&mut self, name: &str, value: &str) {
        self.scope_stack.set_var(name, value);
    }

    pub fn set_global_var(&mut self, name: &str, value: &str) {
        self.scope_stack.set_global_var(name, value);
    }

    pub fn set_var_default(&mut self, name: &str, value: &str) {
        // need a full 'get_var' search through scopes to check if already set.
        if self.get_var(name).is_none() {
            self.set_var(name, value);
        }
    }

    pub fn update_current_scope(&mut self, el: &SvgElement) {
        self.scope_stack.update_current_scope(el);
    }

    pub fn with_element_scope<T>(
        &mut self,
        el: &SvgElement,
        f: impl FnOnce(&mut TransformerContext) -> Result<T>,
    ) -> Result<T> {
        let mut scope = ElementScope::new(self, el)?;
        f(&mut scope)
    }

    pub fn is_top_level(&self) -> bool {
        self.scope_stack.is_empty()
    }

    pub fn update_element(&mut self, el: &SvgElement) {
        if let Some(id) = el.get_attr("id") {
            let id = eval_attr(id, self).unwrap_or(id.to_string());
            if self
                .id_map
                .insert(id.clone(), el.order_index.clone())
                .is_none()
            {
                self.original_map.insert(id, el.clone());
            }
        }
        self.set_current_element(el);
    }

    fn get_element_offset(&self, offset: isize) -> Option<&SvgElement> {
        let current = &self.current_index;
        if offset == 0 {
            return self.index_map.get(current);
        }

        // first element in a container etc should be able to reference the
        // previous element which will be at a higher level (lower depth).  but
        // first element *after* a container should not be able to see something
        // *inside* that container.  Loops / if / etc shouldn't count as
        // descending...

        if offset > 0 {
            self.index_map
                .range(current..)
                .filter(|(oi, _)| oi.depth() <= current.depth())
                .filter(|(_, el)| is_layout_element(el))
                .nth(offset as usize)
                .map(|(_, value)| value)
        } else {
            self.index_map
                .range(..current)
                .rev()
                .filter(|(oi, _)| oi.depth() <= current.depth())
                .filter(|(_, el)| is_layout_element(el))
                // when scanning backwards, ignore any parent elements, e.g. a <g> we're inside of
                .filter(|(oi, _)| !current.has_prefix(oi))
                .nth((-offset - 1) as usize)
                .map(|(_, value)| value)
        }
    }
}

impl TransformerContext {
    pub fn with_bbox_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.bbox_scopes.push(BoundingBoxBuilder::new());
        let result = f(self);
        let bbox = self
            .bbox_scopes
            .pop()
            .expect("bounding box scope must exist")
            .build();
        if result.is_ok() {
            self.extend_bbox(bbox);
        }
        result
    }

    fn current_bbox_builder(&mut self) -> &mut BoundingBoxBuilder {
        self.bbox_scopes
            .last_mut()
            .unwrap_or(&mut self.overall_bbox)
    }

    pub fn current_bbox(&self) -> Option<BoundingBox> {
        self.bbox_scopes
            .last()
            .unwrap_or(&self.overall_bbox)
            .clone()
            .build()
    }

    pub fn extend_bbox(&mut self, bbox: Option<BoundingBox>) {
        if !self.in_specs() {
            self.current_bbox_builder().extend_opt(bbox);
        }
    }

    pub fn clear_bbox(&mut self) {
        self.current_bbox_builder().clear();
    }

    pub fn set_bbox(&mut self, bbox: Option<BoundingBox>) {
        let builder = self.current_bbox_builder();
        *builder = BoundingBoxBuilder::new();
        builder.extend_opt(bbox);
    }
}

// RAII guard for element scope; pushes on creation, pops on drop.
#[must_use]
pub struct ElementScope<'a> {
    context: &'a mut TransformerContext,
}

impl<'a> ElementScope<'a> {
    fn new(context: &'a mut TransformerContext, el: &SvgElement) -> Result<Self> {
        let current_depth = context.scope_stack.len() as u32;
        if current_depth >= context.config.depth_limit {
            return Err(Error::DepthLimit(current_depth, context.config.depth_limit));
        }
        context.scope_stack.push_element(el);
        Ok(Self { context })
    }
}

impl Deref for ElementScope<'_> {
    type Target = TransformerContext;

    fn deref(&self) -> &Self::Target {
        self.context
    }
}

impl DerefMut for ElementScope<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.context
    }
}

impl Drop for ElementScope<'_> {
    fn drop(&mut self) {
        self.context.scope_stack.pop();
    }
}
