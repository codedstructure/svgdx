use crate::{assert_contains, assert_not_contains};
use svgdx::transform_str_default;

#[test]
fn test_basic_rect_text() {
    let input = r#"
<rect x="0" y="1" width="5" height="4" text="thing"/>
"#;
    let expected = r#"
<rect x="0" y="1" width="5" height="4"/>
<text x="2.5" y="3" class="d-text">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_expanded_rect_text() {
    let input = r#"
<rect cxy="20" wh="20" text="thing"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="20" y="20" class="d-text">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_loc() {
    let input = r#"
<rect cxy="20" wh="20" text="thing" text-loc="t"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="20" y="11" class="d-text d-text-top">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect cxy="20" wh="20" text="thing" text-loc="bl"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="11" y="29" class="d-text d-text-bottom d-text-left">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_multiline() {
    let input = r#"
<rect xy="0" wh="10" text="multi\nline"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">
  <tspan x="5" dy="-0.525em">multi</tspan><tspan x="5" dy="1.05em">line</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect xy="0" wh="10" text-loc="t" text-lsp="2" text="multi\nline"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="1" class="d-text d-text-top">
  <tspan x="5" dy="0em">multi</tspan><tspan x="5" dy="2em">line</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect xy="0" wh="10" text-loc="br" text-lsp="1" text="multi\nline"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="9" y="9" class="d-text d-text-bottom d-text-right">
  <tspan x="9" dy="-1em">multi</tspan><tspan x="9" dy="1em">line</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    // test adjacent empty lines
    let input = r#"
<rect xy="0" wh="10" text-lsp="1" text="multi\n\n\nline"/>
"#;
    // Slightly hacky, we insert zero-width spaces in empty lines
    let expected = format!(
        "{}\u{200b}{}\u{200b}{}",
        r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">
  <tspan x="5" dy="-1.5em">multi</tspan><tspan x="5" dy="1em">"#,
        r#"</tspan><tspan x="5" dy="1em">"#,
        r#"</tspan><tspan x="5" dy="1em">line</tspan>
</text>
"#
    );
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_vertical() {
    let input = r#"
<rect xy="0" wh="10 50" text="The Rust\nProgramming Language" class="d-text-vertical"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="50"/>
<text x="5" y="25" writing-mode="tb" class="d-text d-text-vertical">
  <tspan y="25" dx="-0.525em">Programming Language</tspan><tspan y="25" dx="1.05em">The Rust</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_dxy() {
    let input = r#"
<rect xy="0" wh="10" text-dx="2" text="blob"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="7" y="5" class="d-text">blob</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect xy="0" wh="10" text-dy="-2" text="blob"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="3" class="d-text">blob</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect xy="0" wh="10" text-dxy="1.5 3" text="blob"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="6.5" y="8" class="d-text">blob</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_line() {
    let input = r#"
<line xy1="0" xy2="10 0" text="blob"/>
"#;
    // TODO: at least for horizontal(ish?) lines like this,
    // would it be better if default was 'above' the line?
    let expected = r#"
<line x1="0" y1="0" x2="10" y2="0"/>
<text x="5" y="0" class="d-text">blob</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<line xy1="0" xy2="10 0" text="blob" text-loc="r"/>
"#;
    let expected = r#"
<line x1="0" y1="0" x2="10" y2="0"/>
<text x="11" y="0" class="d-text d-text-left">blob</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_line_offset_loc() {
    let input = r#"
<line xy1="0" xy2="10" text="blob" text-loc="20%"/>
"#;
    let expected = r#"
<line x1="0" y1="0" x2="10" y2="10"/>
<text x="2" y="2" class="d-text">blob</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<polyline points="0 0 10 0 10 10" text="corner" text-loc="12"/>
"#;
    let expected = r#"
<polyline points="0 0 10 0 10 10"/>
<text x="10" y="2" class="d-text">corner</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<path d="M0 0h10v10" text="corner" text-loc="3/4"/>
"#;
    let expected = r#"
<path d="M0 0h10v10"/>
<text x="10" y="5" class="d-text">corner</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_line_offset_multiline_and_rel() {
    let input = r#"
<line xy1="0" xy2="10 0" text="multi\nline" text-loc="80%"/>
"#;
    let expected = r#"
<line x1="0" y1="0" x2="10" y2="0"/>
<text x="8" y="0" class="d-text">
  <tspan x="8" dy="-0.525em">multi</tspan><tspan x="8" dy="1.05em">line</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r##"
<polyline id="p1" points="0 0 10 0 10 10"/>
<text rel="#p1" text="label" text-loc="75%"/>
"##;
    let expected = r##"
<polyline id="p1" points="0 0 10 0 10 10"/>
<text x="10" y="5" class="d-text">label</text>
"##;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_attrs_consumed() {
    let input = r##"
<rect id="r1" wh="100" text="control" text-rotate="90"/>
<text id="t1" rel="#r1" text="text\nlines" text-rotate="45" text-lsp="0.8"/>
"##;

    let output = transform_str_default(input).unwrap();
    assert_contains!(
        output,
        r#"<text x="50" y="50" transform="rotate(90, 50, 50)" class="d-text">control</text>"#
    );
    assert_contains!(
        output,
        r#"<text id="t1" x="50" y="50" transform="rotate(45, 50, 50)" class="d-text">"#
    );
    assert_contains!(
        output,
        r#"<tspan x="50" dy="-0.4em">text</tspan><tspan x="50" dy="0.8em">lines</tspan>"#
    );
    assert_not_contains!(output, "text-rotate=");
    assert_not_contains!(output, "text-lsp=");
}

#[test]
fn test_text_content() {
    let input = r#"
<rect xy="0" wh="10">some text</rect>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">some text</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect xy="0" wh="10">multi-line
text</rect>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">
  <tspan x="5" dy="-0.525em">multi-line</tspan><tspan x="5" dy="1.05em">text</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_tspan_bbox() {
    let plain = transform_str_default(r#"<svg><text x="3" y="4">thing</text></svg>"#).unwrap();
    let tspan =
        transform_str_default(r#"<svg><text x="3" y="4"><tspan>thing</tspan></text></svg>"#)
            .unwrap();
    let multi = transform_str_default(
        r#"<svg><text x="3" y="4"><tspan>a</tspan><tspan>b</tspan></text></svg>"#,
    )
    .unwrap();
    let viewbox = |s: &str| {
        let start = s.find("viewBox=").expect("viewBox present");
        s[start..].split('"').nth(1).unwrap().to_owned()
    };
    assert_eq!(viewbox(&plain), viewbox(&tspan));
    assert_eq!(viewbox(&plain), viewbox(&multi));
}

#[test]
fn test_text_cdata() {
    let input = r#"
<rect xy="0" wh="10"><![CDATA[some text]]></rect>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">some text</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect xy="0" wh="10">
<![CDATA[
    def start():
        print("Hello World!")
]]>
</rect>
"#;

    // In this test we replace 'Z' with a zero-width space for easier string authoring...
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">
  <tspan x="5" dy="-1.05em">Z</tspan><tspan x="5" dy="1.05em">    def start():</tspan><tspan x="5" dy="1.05em">        print("Hello World!")</tspan>
</text>
"#;
    let expected = expected.replace('Z', "\u{200b}");
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_cdata_pre() {
    // While conversion preserves whitespace, the rendering of SVG does not, due
    // to XML whitespace rules. The `d-text-pre` class converts whitespace to
    // non-breaking spaces to preserve formatting.
    let input = r#"
<rect xy="0" wh="10" class="d-text-pre">
<![CDATA[
    def start():
        print("Hello World!")
]]>
</rect>
"#;

    // In this test we replace 'N' and 'Z' for non-breaking and zero-width spaces
    // repectively, for easier string authoring...
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text d-text-pre">
  <tspan x="5" dy="-1.05em">Z</tspan><tspan x="5" dy="1.05em">NNNNdefNstart():</tspan><tspan x="5" dy="1.05em">NNNNNNNNprint("HelloNWorld!")</tspan>
</text>
"#;
    let expected = expected.replace('N', "\u{a0}").replace('Z', "\u{200b}");
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_offset() {
    let input = r#"
<rect cxy="20" wh="20" text="thing" text-loc="t" text-offset="3"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="20" y="13" class="d-text d-text-top">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect cxy="20" wh="20" text="thing" text-loc="bl" text-offset="3"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="13" y="27" class="d-text d-text-bottom d-text-left">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_inset_dxy() {
    // text-dxy should be applied after text-offset (which defaults to 1)
    let input = r#"
<rect cxy="20" wh="20" text="thing" text-loc="t" text-dx="1" text-dy="2"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="21" y="13" class="d-text d-text-top">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect cxy="20" wh="20" text="thing" text-loc="t" text-offset="3" text-dxy="0.5"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="20.5" y="13.5" class="d-text d-text-top">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect cxy="20" wh="20" text="thing" text-loc="tr" text-offset="3" text-dxy="-0.5"/>
"#;
    let expected = r#"
<rect x="10" y="10" width="20" height="20"/>
<text x="26.5" y="12.5" class="d-text d-text-top d-text-right">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_style() {
    let input = r#"
<rect xy="0" wh="10" text="thing" text-style="font-size: 2em; font-weight: bold;"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" style="font-size: 2em; font-weight: bold;" class="d-text">thing</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    // Multi-line - check tspan gets the style
    let input = r#"
<rect xy="0" wh="10" text="two\nlines" text-style="font-size: 2em;"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="5" y="5" style="font-size: 2em;" class="d-text">
  <tspan x="5" dy="-0.525em" style="font-size: 2em;">two</tspan><tspan x="5" dy="1.05em" style="font-size: 2em;">lines</tspan>
</text>
"#;

    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_element() {
    let input = r#"
<text xy="0" text="thing"/>
"#;
    let expected = r#"
<text x="0" y="0" class="d-text">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<text xy="0">thing</text>
"#;
    let expected = r#"
<text x="0" y="0" class="d-text">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z@c">thing</text>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z@c" text="thing"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_anchor() {
    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z|h 3" text="thing"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="14" y="5" class="d-text d-text-left">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z@bl" text-offset="2" text="thing"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="-2" y="12" class="d-text d-text-top d-text-right">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z@bl" text-offset="2" class="d-text-inside" text="thing"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="2" y="8" class="d-text d-text-bottom d-text-left">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r##"
<rect id="z" xy="0" wh="10" text="thing" text-loc="r" class="d-text-outside"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="11" y="5" class="d-text d-text-left">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_element_anchor() {
    // Key thing: xy doesn't have a locspec => text should be centered
    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z" text="thing"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="5" y="5" class="d-text">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    // No locspec on xy, but text-loc is set (outside by default)
    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z" text-loc="r" text="thing"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="11" y="5" class="d-text d-text-left">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    // No locspec on xy, text-loc set, inside flag set
    let input = r##"
<rect id="z" xy="0" wh="10"/>
<text xy="#z" text-loc="r" text="thing" class="d-text-inside"/>
"##;
    let expected = r#"
<rect id="z" x="0" y="0" width="10" height="10"/>
<text x="9" y="5" class="d-text d-text-right">thing</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_element_attrs() {
    let input1 = r#"
<text xy="0" text="thing" font-size="2em" font-weight="bold"/>
"#;
    let input2 = r#"
<text xy="0" font-size="2em" font-weight="bold">thing</text>
"#;
    let expected = r#"
<text x="0" y="0" font-size="2em" font-weight="bold" class="d-text">thing</text>
"#;
    assert_eq!(
        transform_str_default(input1).unwrap().trim(),
        expected.trim()
    );
    assert_eq!(
        transform_str_default(input2).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_multiline_outside() {
    let input = r#"
<rect xy="0" wh="10" text="multi\nline" text-loc="br" class="d-text-outside"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="11" y="11" class="d-text d-text-top d-text-left">
  <tspan x="11" dy="0em">multi</tspan><tspan x="11" dy="1.05em">line</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect xy="0" wh="10"/>
<text xy="^@tl">multi\nline</text>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="-1" y="-1" class="d-text d-text-bottom d-text-right">
  <tspan x="-1" dy="-1.05em">multi</tspan><tspan x="-1" dy="1.05em">line</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_rel_centered() {
    // text element with rel should position text at center of referenced element
    let input = r##"
<rect id="r" xy="10 20" wh="100 50"/>
<text rel="#r" text="hello"/>
"##;
    let expected = r##"
<rect id="r" x="10" y="20" width="100" height="50"/>
<text x="60" y="45" class="d-text">hello</text>
"##;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_rel_with_text_loc() {
    // text-loc should position text at the top of the rect bbox;
    // since referenced element is a rect, text defaults to 'inside'
    let input = r##"
<rect id="r" xy="10 20" wh="100 50"/>
<text rel="#r" text="top" text-loc="t"/>
"##;
    let expected = r##"
<rect id="r" x="10" y="20" width="100" height="50"/>
<text x="60" y="21" class="d-text d-text-top">top</text>
"##;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_rel_outside() {
    // explicit d-text-outside class should push text outside the rect
    let input = r##"
<rect id="r" xy="10 20" wh="100 50"/>
<text rel="#r" text="above" text-loc="t" class="d-text-outside"/>
"##;
    let expected = r##"
<rect id="r" x="10" y="20" width="100" height="50"/>
<text x="60" y="19" class="d-text d-text-bottom">above</text>
"##;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_rel_line_outside_default() {
    // relative to line element should default to 'outside'
    let input = r##"
<line id="l1" xy1="0 0" xy2="100 0"/>
<text rel="#l1" text="label" text-loc="t"/>
"##;
    let expected = r##"
<line id="l1" x1="0" y1="0" x2="100" y2="0"/>
<text x="50" y="-1" class="d-text d-text-bottom">label</text>
"##;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_rel_prev_element() {
    // Use ^ (previous element) as rel
    let input = r##"
<rect xy="10 20" wh="100 50"/>
<text rel="^" text="prev"/>
"##;
    let expected = r##"
<rect x="10" y="20" width="100" height="50"/>
<text x="60" y="45" class="d-text">prev</text>
"##;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_text_rel_nonexistent() {
    // reference to nonexistent element should error
    let input = r##"
<text rel="#nonexistent" text="fail"/>
"##;
    assert!(transform_str_default(input).is_err());
}

#[test]
fn test_text_rel_bottom_right() {
    // Test bottom-right loc on text rel (inside default)
    let input = r##"
<rect id="r" xy="0" wh="100 50"/>
<text rel="#r" text="br" text-loc="br"/>
"##;
    let expected = r##"
<rect id="r" x="0" y="0" width="100" height="50"/>
<text x="99" y="49" class="d-text d-text-bottom d-text-right">br</text>
"##;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_md() {
    let input = r#"
<rect xy="0" wh="10" md="m*ult*i\nline" text-loc="br" class="d-text-outside"/>
"#;
    let expected = r#"
<rect x="0" y="0" width="10" height="10"/>
<text x="11" y="11" class="d-text d-text-top d-text-left">
  <tspan x="11" dy="0em">m</tspan><tspan class="d-text-italic">ult</tspan><tspan>i</tspan><tspan x="11" dy="1.05em">line</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect id="proc" xy="0 0" wh="40 20" text="`hello`\n*m\nark* __down__" class="d-markdown"/>
"#;
    let expected = r#"<rect id="proc" x="0" y="0" width="40" height="20" class="d-markdown"/>
<text x="20" y="10" class="d-text d-markdown">
  <tspan x="20" dy="-1.05em" class="d-text-monospace">hello</tspan><tspan x="20" dy="1.05em" class="d-text-italic">m</tspan><tspan x="20" dy="1.05em" class="d-text-italic">ark</tspan><tspan> </tspan><tspan class="d-text-bold">down</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect id="proc" xy="0 0" wh="40 20" text="`hello`\n*m\nark* __down__" class="d-markdown d-text-vertical"/>
"#;
    let expected = r#"
<rect id="proc" x="0" y="0" width="40" height="20" class="d-markdown"/>
<text x="20" y="10" writing-mode="tb" class="d-text d-markdown d-text-vertical">
  <tspan y="10" dx="-1.05em" class="d-text-italic">ark</tspan><tspan> </tspan><tspan class="d-text-bold">down</tspan><tspan y="10" dx="1.05em" class="d-text-italic">m</tspan><tspan y="10" dx="1.05em" class="d-text-monospace">hello</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );

    let input = r#"
<rect id="proc" xy="0 0" wh="40 20" text="`hello`\n\*m\nark* __down__" class="d-markdown d-text-vertical"/>
"#;
    let expected = r#"
<rect id="proc" x="0" y="0" width="40" height="20" class="d-markdown"/>
<text x="20" y="10" writing-mode="tb" class="d-text d-markdown d-text-vertical">
  <tspan y="10" dx="-1.05em">ark* </tspan><tspan class="d-text-bold">down</tspan><tspan y="10" dx="1.05em">*m</tspan><tspan y="10" dx="1.05em" class="d-text-monospace">hello</tspan>
</text>
"#;
    assert_eq!(
        transform_str_default(input).unwrap().trim(),
        expected.trim()
    );
}

#[test]
fn test_md_parser_safety() {
    for input in [
        // Mixed and interleaved delimiters
        r#"<rect xy="0" wh="10" md="***nested***"/>"#,
        r#"<rect xy="0" wh="10" md="*a_b*c_d"/>"#,
        // Adjacent backticks with no content between them
        r#"<rect xy="0" wh="10" md="``"/>"#,
        // Two backtick pairs with nothing in between
        r#"<rect xy="0" wh="10" md="````"/>"#,
        // Single backtick (unmatched)
        r#"<rect xy="0" wh="10" md="`"/>"#,
        // Code block containing only spaces
        r#"<rect xy="0" wh="10" md="`  `"/>"#,
        r#"<rect xy="0" wh="10" md="` `"/>"#,
        // Multi-byte char at start and end of code block (after spaces)
        r#"<rect xy="0" wh="10" md="` é `"/>"#,
        // Multi-byte chars directly adjacent to backticks
        r#"<rect xy="0" wh="10" md="`café`"/>"#,
        // Code block with only multi-byte chars and spaces
        r#"<rect xy="0" wh="10" md="` ñ ñ `"/>"#,
        // CJK characters in code block
        r#"<rect xy="0" wh="10" md="` 你好 `"/>"#,
        // Emoji in code block (4-byte UTF-8)
        r#"<rect xy="0" wh="10" md="` 🦀 `"/>"#,
        // \n followed by multi-byte character
        r#"<rect xy="0" wh="10" md="hello\né"/>"#,
        // \n followed by CJK
        r#"<rect xy="0" wh="10" md="line1\n你好"/>"#,
        // \n followed by emoji
        r#"<rect xy="0" wh="10" md="line1\n🦀world"/>"#,
        // Multiple \n in sequence
        r#"<rect xy="0" wh="10" md="a\n\n\nb"/>"#,
        // Trailing single backslash
        r#"<rect xy="0" wh="10" md="hello\"/>"#,
        // Trailing double backslash
        r#"<rect xy="0" wh="10" md="hello\\"/>"#,
        // Trailing triple backslash
        r#"<rect xy="0" wh="10" md="hello\\\"/>"#,
        // Only a backslash
        r#"<rect xy="0" wh="10" md="\"/>"#,
        // Backslash before delimiter at end
        r#"<rect xy="0" wh="10" md="hello\*"/>"#,
        // Backslash at end after code block
        r#"<rect xy="0" wh="10" md="`code`\"/>"#,
        // Escaped backtick inside code block
        r#"<rect xy="0" wh="10" md="`\``"/>"#,
        // Deeply nested emphasis
        r#"<rect xy="0" wh="10" md="***a]b**c*d"/>"#,
        // All delimiter types in one string
        r#"<rect xy="0" wh="10" md="`code` *italic* **bold** _also_ __also__"/>"#,
        // Empty input
        r#"<rect xy="0" wh="10" md=""/>"#,
        // Only delimiters, no text
        r#"<rect xy="0" wh="10" md="***___```\\\"/>"#,
        // Very long delimiter run
        r#"<rect xy="0" wh="10" md="**********hello**********"/>"#,
        // Interleaved newlines and emphasis
        r#"<rect xy="0" wh="10" md="*line1\nline2*"/>"#,
        // Backslash before every special character
        r#"<rect xy="0" wh="10" md="\*\*\`\\_"/>"#,
        // Delimiter immediately after punctuation, before alphanumeric
        r#"<rect xy="0" wh="10" md="(*foo*)"/>"#,
        // Delimiter between two punctuation marks
        r#"<rect xy="0" wh="10" md="!*!*!"/>"#,
        // Underscore emphasis next to punctuation (stricter rules per CommonMark)
        r#"<rect xy="0" wh="10" md="(_foo_)"/>"#,
        // Mixed punctuation and emphasis
        r#"<rect xy="0" wh="10" md="**foo**bar**baz**"/>"#,
        // Emphasis starting/ending at punctuation boundaries
        r#"<rect xy="0" wh="10" md="a]]*b[*c"/>"#,
    ] {
        assert!(
            transform_str_default(input).is_ok(),
            "Markdown parser failed on input: {input}"
        );
    }
}

#[test]
fn test_inner_text_with_inner_element() {
    // Inner text is promoted to a text attribute, retaining inner elements.
    let input = r#"<svg><rect wh="20"><title>thing</title>This is some text</rect></svg>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(
        output,
        r#"<rect width="20" height="20"><title>thing</title></rect>"#
    );
    assert_contains!(output, ">This is some text</text>");
    assert_not_contains!(output, "<title>This is some text");
}

#[test]
fn test_inner_text_title_not_promoted() {
    let input = r#"<svg><rect wh="20"><title>thing</title></rect></svg>"#;
    let output = transform_str_default(input).unwrap();
    assert_not_contains!(output, "<text");
}
