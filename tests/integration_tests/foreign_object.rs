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
