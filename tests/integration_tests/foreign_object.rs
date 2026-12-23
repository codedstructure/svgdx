use crate::{assert_contains, assert_not_contains};
use svgdx::transform_str_default;

#[test]
fn test_fo_passthrough_with_bbox() {
    let input = r#"
<svg>
  <config border="0"/>
  <foreignObject wh="50 20">this is <b>bold</b> text</foreignObject>
</svg>"#;
    let output = transform_str_default(input).unwrap();
    // root SVG gains bbox from foreignObject
    assert_contains!(output, r#"width="50mm" height="20mm" viewBox="0 0 50 20""#);
    // foreignObject has width and height; inner is as-is
    assert_contains!(
        output,
        r#"<foreignObject width="50" height="20">this is <b>bold</b> text</foreignObject>"#
    );
}

#[test]
fn test_fo_relative_layout() {
    let input = r#"
<svg>
  <config border="0"/>
  <rect id="a" wh="10"/>
  <foreignObject xy="^|h 5" wh="20"><i>x</i></foreignObject>
</svg>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"viewBox="0 -5 35 20""#);
    assert_contains!(
        output,
        r#"<foreignObject width="20" height="20" transform="translate(15, -5)"><i>x</i></foreignObject>"#
    );
}

#[test]
fn test_fo_position_by_transform() {
    // x/y are replaced by a translation, applied inside any existing transform
    let input = r##"
<svg>
  <config border="0"/>
  <foreignObject id="a" x="-10" y="-20" width="30" height="20" transform="scale(2)">a</foreignObject>
  <foreignObject x="-5" y="-6">no size</foreignObject>
  <rect surround="#a"/>
</svg>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(
        output,
        r#"<foreignObject id="a" width="30" height="20" transform="scale(2) translate(-10, -20)">a</foreignObject>"#
    );
    assert_contains!(
        output,
        r#"<foreignObject transform="translate(-5, -6)">no size</foreignObject>"#
    );
    assert_contains!(output, r#"<rect x="-20" y="-40" width="60" height="40""#);
}

#[test]
fn test_html_basic() {
    let input = r#"
<svg>
  <config border="0"/>
  <html id="h" wh="30 20">this is <b>bold</b> text</html>
</svg>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"width="30mm" height="20mm" viewBox="0 0 30 20""#);
    assert_contains!(output, r#"<foreignObject id="h" width="30" height="20">"#);
    assert_contains!(
        output,
        r#"<div xmlns="http://www.w3.org/1999/xhtml" style="width: 100%; height: 100%; box-sizing: border-box;"#
    );
    assert_contains!(output, r#"font-size: 3px;"#);
    assert_contains!(output, r#">this is <b>bold</b> text</div></foreignObject>"#);
}

#[test]
fn test_html_style_override() {
    let input = r#"
<svg>
  <html wh="30" style="background: red; width: 50%; color: blue"/>
</svg>"#;
    let output = transform_str_default(input).unwrap();
    // style attr moves to the div, replacing same-named defaults in place
    assert_contains!(output, r#"<foreignObject width="30" height="30">"#);
    assert_contains!(output, "width: 50%; height: 100%;");
    assert_contains!(output, "color: blue;");
    assert_contains!(output, "background: red;");
    assert!(!output.contains("background: white"));
    assert!(!output.contains("color: black"));
    assert!(!output.contains(r#"<foreignObject width="30" height="30" style"#));
}

#[test]
fn test_html_relative_layout() {
    let input = r#"
<svg>
  <config border="0"/>
  <rect id="a" wh="10"/>
  <html xy="^|h 5" wh="20">x</html>
</svg>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"viewBox="0 -5 35 20""#);
    assert_contains!(
        output,
        r#"<foreignObject width="20" height="20" transform="translate(15, -5)">"#
    );
}

#[test]
fn test_html_rel_fills_reference() {
    let input = r##"
<svg>
  <config border="0"/>
  <rect id="r" xy="10 20" wh="100 50"/>
  <html rel="#r">hi</html>
</svg>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(
        output,
        r#"<foreignObject width="100" height="50" transform="translate(10, 20)">"#
    );
    assert!(!output.contains("rel="));
}

#[test]
fn test_html_rel_text_loc() {
    // rect is 'inside' by default: box top-left is at the rect's top-left + offset
    let input = r##"
<svg>
  <config border="0"/>
  <rect id="r" xy="10 20" wh="100 50"/>
  <html rel="#r" text-loc="tl" wh="20 10">a</html>
  <html rel="#r" text-loc="tl" wh="20 10" class="d-text-outside">b</html>
  <html rel="#r" text-loc="b" wh="20 10" text-dy="3">c</html>
</svg>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(
        output,
        r#"<foreignObject width="20" height="10" transform="translate(11, 21)">"#
    );
    // outside: box touches point from the opposite side
    assert_contains!(
        output,
        r#"<foreignObject width="20" height="10" transform="translate(-11, 9)">"#
    );
    assert_contains!(
        output,
        r#"<foreignObject width="20" height="10" transform="translate(50, 62)">"#
    );
    assert!(!output.contains("text-loc"));
}

#[test]
fn test_html_rel_nonexistent() {
    let input = r##"<html rel="#nope" wh="10">x</html>"##;
    assert!(transform_str_default(input).is_err());
}

#[test]
fn test_html_attr() {
    let input = r##"
<svg>
  <config border="0"/>
  <rect id="r" xy="10 20" wh="100 50" html="a &lt;b&gt;bold&lt;/b&gt;" html-style="color: red"/>
  <rect xy="^|h 5" wh="10"/>
</svg>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(
        output,
        r#"<rect id="r" x="10" y="20" width="100" height="50"/>"#
    );
    assert_contains!(
        output,
        r#"<foreignObject width="100" height="50" transform="translate(10, 20)">"#
    );
    assert_contains!(output, "color: red;");
    assert_contains!(output, "<div>a <b>bold</b></div></div></foreignObject>");
    // `^` still refers to the rect, not the generated html
    assert_contains!(output, r#"<rect x="115" y="40" width="10" height="10"/>"#);
}

#[test]
fn test_html_attr_with_text_loc() {
    let input = r##"
<svg>
  <config border="0"/>
  <rect xy="0" wh="100 50" text="label" html="x" text-loc="t"/>
</svg>"##;
    let output = transform_str_default(input).unwrap();
    // shared text-loc used by text too, so still present for the text
    assert_contains!(output, r#"class="d-text d-text-top""#);
    assert_contains!(output, "<foreignObject");
}

#[test]
fn test_html_default_style() {
    let input = r#"<html wh="30">x</html>"#;
    let output = transform_str_default(input).unwrap();
    // no border; padding is half the font-size; no alignment by default
    assert!(!output.contains("border:"));
    assert_contains!(output, "font-size: 3px;");
    assert_contains!(output, "padding: 1.5px;");
    assert!(!output.contains("flex"));
}

#[test]
fn test_html_text_loc_alignment() {
    // standalone: text-loc only affects content alignment
    let output = transform_str_default(r#"<html wh="30" text-loc="br">x</html>"#).unwrap();
    assert_contains!(
        output,
        "display: flex; flex-direction: column; justify-content: flex-end; text-align: right;"
    );
    assert!(!output.contains("text-loc"));

    // relative: centered by default
    let input = r##"
<rect id="r" wh="40 20"/>
<html rel="#r">x</html>
<html rel="#r" text-loc="t">y</html>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, "justify-content: center; text-align: center;");
    assert_contains!(output, "justify-content: flex-start; text-align: center;");
}

#[test]
fn test_html_outside_alignment() {
    // box above the rect, so content is aligned towards the rect
    let input = r##"
<rect id="r" xy="10 20" wh="40 20"/>
<html rel="#r" wh="20 10" text-loc="t" class="d-text-outside">x</html>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(
        output,
        r#"<foreignObject width="20" height="10" transform="translate(20, 9)">"#
    );
    assert_contains!(output, "justify-content: flex-end; text-align: center;");
}

#[test]
fn test_html_nested() {
    let input = r##"
<svg>
  <rect id="r" xy="10 20" wh="100 50" transform="translate(5)">
    <html id="h" wh="20 10" style="color: red">a <b>bold</b></html>
  </rect>
  <rect surround="#h"/>
  <rect xy="#r|h 5" wh="10"><html/></rect>
</svg>"##;
    let output = transform_str_default(input).unwrap();
    // html follows the (now empty) rect rather than being inside it
    assert_contains!(
        output,
        r#"<rect id="r" x="10" y="20" width="100" height="50" transform="translate(5)"/>"#
    );
    assert_contains!(
        output,
        r#"<foreignObject id="h" width="20" height="10" transform="translate(55, 40)">"#
    );
    assert_contains!(output, "color: red;");
    assert_contains!(output, "<div>a <b>bold</b></div></div></foreignObject>");
    // referencing the nested element by id; rect's transform isn't applied again
    assert_contains!(output, r#"<rect x="55" y="40" width="20" height="10""#);
    assert!(!output.contains("</rect>"));
}

#[test]
fn test_html_nested_text_layout() {
    // text layout and style of a shape apply to html nested within it
    let input = r##"
<rect wh="40 20" text-loc="tl" text-style="color: blue">
  <html>x</html>
</rect>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, "justify-content: flex-start");
    assert_contains!(output, "text-align: left");
    assert_contains!(output, "color: blue");
    assert_not_contains!(output, "text-loc");

    // the html element's own settings take priority, and the shape's text is unaffected
    let input = r##"
<rect wh="40 20" text="t" text-loc="b" text-style="color: blue">
  <html text-loc="t" style="color: red">x</html>
</rect>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, "d-text-bottom");
    assert_contains!(output, "justify-content: flex-start");
    assert_contains!(output, "text-align: center");
    assert_contains!(output, "color: red;");
}
