use crate::assert_contains;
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
        r#"<foreignObject x="15" y="-5" width="20" height="20"><i>x</i></foreignObject>"#
    );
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
        r#"<foreignObject x="15" y="-5" width="20" height="20">"#
    );
}
