mod connector;
mod containers;
mod element;
mod gradient;
mod layout;
mod line_offset;
mod loops;
mod path;
mod pipeline;
mod preprocess;
mod reuse;
mod special;
mod text;

use connector::{ConnectorType, is_connector};
use containers::{
    Container, ForeignObject, GroupElement, HtmlElement, SvgElement, is_container_element,
};
use gradient::GradientElement;
use loops::{ForElement, IfElement, LoopElement};
use reuse::ReuseElement;
use special::{ConfigElement, DefaultsElement, SpecsElement, ThemesElement, VarElement};

pub(crate) use special::apply_theme_var;
use text::process_text_attr;

pub use containers::accepts_html_child;
pub use element::Element;
pub use layout::is_layout_element;
pub use pipeline::element_pipeline;
