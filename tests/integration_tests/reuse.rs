use crate::{assert_contains, assert_not_contains};
use svgdx::{TransformConfig, transform_str, transform_str_default};

#[test]
fn test_reuse_simple() {
    let input = r##"
<specs>
 <rect id="target" xy="0" wh="1 2"/>
</specs>
<reuse href="#target"/>
"##;
    let expected = r#"
<rect x="0" y="0" width="1" height="2" class="target"/>
"#;
    let output = transform_str_default(input).unwrap();
    // equality check: ensure that <specs> doesn't appear in the output.
    assert_eq!(output.trim(), expected.trim());
}

#[test]
fn test_reuse_attr_locals() {
    let input = r##"
<specs>
 <rect id="square" width="$size" height="$size"/>
</specs>
<reuse href="#square" size="10" x="3" y="4"/>
"##;
    let expected = r#"<rect x="3" y="4" width="10" height="10" class="square"/>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<specs>
  <rect id="square" rx="$rx" width="$size" height="$size"/>
</specs>
<reuse id="base" href="#square" rx="2" size="10" class="thing"/>
"##;
    let expected = r#"<rect id="base" width="10" height="10" rx="2" class="thing square"/>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_group() {
    let input = r##"
<specs>
<g id="a">
<rect xy="0" wh="{{10 + $h}} $h" text="$h" text-loc="bl"/>
<circle cx="0" cy="$h" r="0.5"/>
</g>
</specs>
<reuse id="first" href="#a" h="40"/>
<reuse href="#a" h="30"/>
<reuse id="third" href="#a" h="20" class="test-class"/>
"##;
    let expected = r#"
<g id="first" class="a">
  <rect x="0" y="0" width="50" height="40"/>
  <text x="1" y="39" class="d-text d-text-bottom d-text-left">40</text>
  <circle cx="0" cy="40" r="0.5"/>
</g>
<g class="a">
  <rect x="0" y="0" width="40" height="30"/>
  <text x="1" y="29" class="d-text d-text-bottom d-text-left">30</text>
  <circle cx="0" cy="30" r="0.5"/>
</g>
<g id="third" class="test-class a">
  <rect x="0" y="0" width="30" height="20"/>
  <text x="1" y="19" class="d-text d-text-bottom d-text-left">20</text>
  <circle cx="0" cy="20" r="0.5"/>
</g>
"#;
    let output = transform_str_default(input).unwrap();
    // exact equality check: ensure that <specs> doesn't appear in the output.
    assert_eq!(output.trim(), expected.trim());
}

#[test]
fn test_reuse_group_svg() {
    // At one point this failed because <reuse> remained on the element_stack
    // at the time '</svg>' was processed.
    let input = r##"
<svg>
  <specs>
    <g id="a"><rect xy="0" wh="10"/></g>
  </specs>
  <reuse id="b" href="#a"/>
</svg>
"##;
    assert!(transform_str_default(input).is_ok());
}

#[test]
fn test_reuse_positioning() {
    for (input, expected) in [
        (
            // Simplest case: reuse with no positioning
            r##"<specs><rect id="a1" wh="10 5"/></specs><reuse href="#a1" x="0" y="0"/>"##,
            r##"<rect x="0" y="0" width="10" height="5" class="a1"/>"##,
        ),
        (
            // Numeric xy in <reuse> element
            r##"<specs><rect id="a2" wh="10 5"/></specs><reuse href="#a2" xy="1 2"/>"##,
            r##"<rect x="1" y="2" width="10" height="5" class="a2"/>"##,
        ),
        (
            // Locspec xy in <reuse> element
            r##"<specs><rect id="a3" wh="10 5"/></specs><rect id="b" wh="5"/><reuse href="#a3" xy="#b@br"/>"##,
            r##"<rect x="5" y="5" width="10" height="5" class="a3"/>"##,
        ),
        (
            // Locspec _cxy_ in <reuse> element
            r##"<specs><rect id="a4" wh="10 5"/></specs><rect id="b" wh="20"/><reuse href="#a4" cxy="#b@br"/>"##,
            r##"<rect x="15" y="17.5" width="10" height="5" class="a4"/>"##,
        ),
        (
            // Locspec xy in <reuse> element with xy-loc anchor
            r##"<specs><rect id="a5" wh="10 5"/></specs><rect id="b" wh="20"/><reuse href="#a5" xy="#b@r" xy-loc="l"/>"##,
            r##"<rect x="20" y="7.5" width="10" height="5" class="a5"/>"##,
        ),
        (
            // Reuse of group element
            r##"<g id="a6"><rect wh="10 5"/></g><reuse href="#a6" x="1" y="2"/>"##,
            r##"<g transform="translate(1, 2)" class="a6"><rect width="10" height="5"/></g>"##,
        ),
        (
            // Reuse of symbol element
            r##"<defs><symbol id="a7"><rect wh="10 5"/></symbol></defs><reuse href="#a7" x="1" y="2"/>"##,
            r##"<g transform="translate(1, 2)" class="a7"><rect width="10" height="5"/></g>"##,
        ),
        (
            // Reuse of group element inside <specs> block
            r##"<specs><g id="a8"><rect wh="10 5"/></g></specs><reuse href="#a8" x="1" y="2"/>"##,
            r##"<g transform="translate(1, 2)" class="a8"><rect width="10" height="5"/></g>"##,
        ),
        (
            // Relspec (#id|h) in <reuse> element
            r##"<specs><rect id="a9" wh="1"/></specs><rect id="b" wh="3"/><reuse href="#a9" xy="#b|h"/>"##,
            r##"<rect x="3" y="1" width="1" height="1" class="a9"/>"##,
        ),
    ] {
        let output = transform_str_default(input).unwrap();
        assert_contains!(output, expected);
    }
}

#[test]
fn test_reuse_xy_transform() {
    let input = r##"
<specs>
  <rect id="tb" wh="20 10"/>
</specs>
<reuse href="#tb" x="123"/>
"##;
    let output = transform_str_default(input).unwrap();
    let expected = r#"<rect x="123" width="20" height="10" class="tb"/>"#;

    assert_contains!(output, expected);

    let input = r##"
<specs>
  <rect id="tb" text="$text" wh="20 10" transform="translate(10)"/>
</specs>
<reuse href="#tb" text="thing" y="1" transform="translate(11)"/>
"##;
    let output = transform_str_default(input).unwrap();
    let expected1 = r#"<rect y="1" width="20" height="10" transform="translate(10) translate(11)" class="tb"/>"#;
    let expected2 = r#"<text x="31" y="6" class="d-text tb">thing</text>"#;

    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_reuse_group_transform() {
    let input = r##"
<specs>
<g id="square">
<rect x="0" y="0" width="$size" height="$size"/>
</g>
</specs>
<reuse id="this" href="#square" size="10"/>
"##;
    let expected = r#"<g id="this" class="square">"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<specs>
<g id="square">
<rect x="0" y="0" width="$size" height="$size"/>
</g>
</specs>
<reuse id="this" href="#square" y="5" size="10"/>
"##;
    let expected = r#"<g id="this" transform="translate(0, 5)" class="square">"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<specs>
<g id="square">
<rect x="0" y="0" width="$size" height="$size"/>
</g>
</specs>
<reuse id="this" href="#square" x="3" y="5" size="10" transform="rotate(45)"/>
"##;
    let expected = r#"<g id="this" transform="rotate(45) translate(3, 5)" class="square">"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_symbol() {
    let input = r##"
<defs>
  <symbol id="sym"><circle r="1"/></symbol>
</defs>
<reuse href="#sym"/>
  "##;
    let expected = r#"<g class="sym"><circle r="1"/></g>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<defs>
  <symbol id="sym"><circle r="1"/></symbol>
</defs>
<reuse y="2" href="#sym"/>
  "##;
    let expected = r#"<g transform="translate(0, 3)" class="sym"><circle r="1"/></g>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_recursive() {
    let input = r##"
<specs>
<g id="a"><rect xy="0" wh="5" text="$t"/></g>
<reuse id="b" href="#a" t="2"/>
<reuse id="c" href="#b" t="3"/>
<reuse id="d" href="#c" t="4"/>
</specs>
<reuse href="#d" t="5"/>
"##;
    let expected = r#"<g class="d c b a"><rect x="0" y="0" width="5" height="5"/>
  <text x="2.5" y="2.5" class="d-text">5</text></g>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output.trim(), expected.trim());
}

#[test]
fn test_reuse_attr_eval() {
    // Check reuse attributes are evaluated prior to instancing.
    let input = r##"
<specs>
<g id="a"><rect xy="0" wh="10" text="{{$target~w}}"/></g>
</specs>
<loop count="3" start="1" var="ii">
  <rect id="r${ii}" height="2" width="{{$ii * 5}}"/>
  <reuse href="#a" target="#r${ii}"/>
</loop>
"##;
    let expected1 = r#">5</text>"#;
    let expected2 = r#">10</text>"#;
    let expected3 = r#">15</text>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
    assert_contains!(output, expected3);
}

#[test]
fn test_reuse_if() {
    // Check reuse target containing 'if' works
    let base_xml = r##"
<specs>
<g id="a">
 <if test="eq($sel, 1)"><text text="one"/></if>
 <if test="eq($sel, 2)"><text text="two"/></if>
</g>
</specs>
"##
    .to_string();
    let input = base_xml.clone() + r##"<reuse href="#a" sel="1"/>"##;
    let expected = r#">one</text>"#;
    let unexpected = r#">two</text>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
    assert_not_contains!(output, unexpected);

    let input = base_xml + r##"<reuse href="#a" sel="2"/>"##;
    let expected = r#">two</text>"#;
    let unexpected = r#">one</text>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
    assert_not_contains!(output, unexpected);
}

#[test]
fn test_use_circular() {
    assert!(transform_str_default(r##"<use id="a" href="#a"/>"##).is_err());

    assert!(transform_str_default(r##"<use id="a" href="#b"/><use id="b" href="#a"/>"##).is_err());

    // Should be fine; repeated identical _href_s with '^', but they reference different elements.
    // TODO: this doesn't work until we support closures properly; at present the
    //       `^` is evaluated in the context of the current element only, so is the
    //       same throughout the evaluation.
    //     let input = r##"
    // <rect id="a" wh="1"/>
    // <use id="b" href="#a"/>
    // <use id="c" href="^"/>
    // <use id="d" href="^"/>
    // "##;
    //     assert!(transform_str_default(input).is_ok());

    // Should _not_ be ok - circular reference
    let input = r##"
<rect id="a" wh="1"/>
<use id="b" href="#d"/>
<use id="c" href="^"/>
<use id="d" href="^"/>
"##;
    assert!(transform_str_default(input).is_err());
}

#[test]
fn test_reuse_circular() {
    assert!(transform_str_default(r##"<reuse id="a" href="#a"/>"##).is_err());

    assert!(
        transform_str_default(r##"<reuse id="a" href="#b"/><reuse id="b" href="#a"/>"##).is_err()
    );
}

#[test]
fn test_reuse_depth_limit() {
    let input_fn = |limit: u32| {
        format!(
            r##"
<config depth-limit="{limit}"/>
<rect id="a" wh="0"/>
<reuse id="b" href="#a"/>
<reuse id="c" href="#b"/>
<reuse id="d" href="#c"/>
"##
        )
    };

    let input = input_fn(4);
    assert!(transform_str_default(&input).is_ok());

    let input = input_fn(3);
    assert!(transform_str_default(&input).is_err());
}

#[test]
fn test_nesting_depth_limit() {
    let input_fn = |limit: u32| {
        format!(
            r##"
<config depth-limit="{limit}"/>
<g>
  <g>
    <g>
      <rect id="a" wh="0"/>
    </g>
  </g>
</g>
"##
        )
    };

    let input = input_fn(4);
    assert!(transform_str_default(&input).is_ok());

    let input = input_fn(3);
    assert!(transform_str_default(&input).is_err());
}

#[test]
fn test_reuse_group_rel() {
    let input = r##"
<svg>
<config border="0" auto-style-mode="none"/>
<g id="tt"><rect xy="5" wh="10"/></g>
<reuse id="a" href="#tt" xy="5 10"/>
</svg>
"##;
    let expected1 = r##"<g id="a" transform="translate(0, 5)" class="tt"><rect x="5" y="5" width="10" height="10"/></g>"##;
    let expected2 = r##"viewBox="5 5 10 15"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);

    let input = r##"
<svg>
<config border="0" auto-style-mode="none"/>
<defs>
<g id="tt"><rect xy="5" wh="10"/></g>
</defs>
<reuse id="a" href="#tt" x="10" y="15"/>
</svg>
"##;
    let expected1 = r##"<g id="a" transform="translate(5, 10)" class="tt"><rect x="5" y="5" width="10" height="10"/></g>"##;
    let expected2 = r##"viewBox="10 15 10 10"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);

    // same without the surrounding <g> element.
    // Now the 'xy="5"' on the target will be ignored/overwritten by the reuse
    // element's x/y attributes - we use the target from a *bbox* perspective,
    // since we (deliberately) don't distinguish between re-use of a shape in a
    // <defs> block and an arbitrary positioned element in the document.
    let input = r##"
<svg>
<config border="0" auto-style-mode="none"/>
<defs>
<rect id="tt" xy="5" wh="10"/>
</defs>
<reuse id="a" href="#tt" x="10" y="15"/>
</svg>
"##;
    let expected1 = r##"<rect id="a" x="10" y="15" width="10" height="10" class="tt"/>"##;
    let expected2 = r##"viewBox="10 15 10 10"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_use_bbox() {
    let input = r##"
<svg>
  <config border="0"/>
  <defs>
    <g id="a"><rect xy="0" wh="10"/></g>
  </defs>
  <use x="0" y="0" href="#a"/>
</svg>
"##;
    let expected = r#"viewBox="0 0 10 10""#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_bbox() {
    let input = r##"
<svg>
  <config border="0"/>
  <specs>
    <g id="a"><rect xy="0" wh="10"/></g>
  </specs>
  <reuse id="b" href="#a"/>
  <circle xy="#b|h" r="5"/>
</svg>
"##;
    let expected = r#"viewBox="0 0 20 10""#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_use_symbol_bbox() {
    let input = r##"
<svg>
  <config border="0"/>
  <symbol id="tt">
    <rect xy="0" wh="5"/>
    <rect xy="3" wh="5"/>
  </symbol>
  <use href="#tt" x="2" y="5"/>
</svg>
"##;
    let expected = r##"viewBox="2 5 8 8""##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_use_relpos() {
    let input = r##"
<defs>
  <rect id="abc" wh="3" xy="-5"/>
  <rect id="pqr" wh="7" xy="-3"/>
</defs>
<use id="u1" href="#abc"/>
<use id="u2" href="#pqr" xy="^|v"/>
"##;
    let expected = r##"<use id="u2" href="#pqr" x="-4" y="1"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<defs>
 <g id="thing">
  <rect wh="5"/>
 </g>
</defs>
<use href="#thing"/>
<use xy="^|h 2" href="#thing"/>
"##;
    let expected1 = r##"<use href="#thing"/>"##;
    let expected2 = r##"<use href="#thing" x="7" y="0"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_reuse_prev() {
    let input = r##"
<rect wh="3" xy="0"/>
<reuse id="z" href="^" y="2"/>"##;
    let expected = r##"<rect id="z" x="0" y="2" width="3" height="3"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_use_relspec() {
    // For the <use> case, the bbox of the target is derived,
    // then an adjustment is made to the x/y of the <use> element
    // to put it in the right locspec.
    let input = r##"
<rect id="a" wh="10 6"/>
<circle id="b" r="0.1"/>
<use id="z" href="#b" cxy="#a@c"/>
"##;
    let expected = r##"<use id="z" href="#b" x="5" y="3"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<rect id="a" wh="10 6"/>
<rect id="b" wh="2" />
<use id="z" href="#b" cxy="#a@c"/>
"##;
    let expected = r##"<use id="z" href="#b" x="4" y="2"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<defs>
 <g id="zz">
  <rect id="a" wh="5"/>
  <rect xy="^|h 5" wh="^"/>
  <line start="^@l:30%" end="#a@r:30%"/>
 </g>
</defs>
<circle id="base" xy="15 30" r="10"/>
<use cxy="#base 0 -2" href="#zz"/>
"##;
    let expected = r##"
<defs>
  <g id="zz">
    <rect id="a" width="5" height="5"/>
    <rect x="10" y="0" width="5" height="5"/>
    <line x1="10" y1="1.5" x2="5" y2="1.5"/>
  </g>
</defs>
<circle id="base" cx="25" cy="40" r="10"/>
<use href="#zz" x="17.5" y="35.5"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected.trim());
}

#[test]
fn test_reuse_relspec() {
    // For the <reuse> case, the bbox of the target is derived,
    // then an adjustment is made to the x/y of the <reuse> element
    // to put it in the right locspec.
    let input = r##"
<rect id="a" wh="10 6"/>
<circle id="b" r="1"/>
<reuse id="z" href="#b" x="7" y="2"/>
"##;
    let expected = r##"<circle id="z" cx="8" cy="3" r="1" class="b"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<rect id="a" wh="10 6"/>
<circle id="b" r="1"/>
<reuse id="z" href="#b" xy="#a@r"/>
"##;
    let expected = r##"<circle id="z" cx="11" cy="4" r="1" class="b"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    // check reuse of use element
    let input = r##"
<rect id="a" wh="10 6"/>
<rect id="b" wh="2" />
<use id="c" href="#b"/>
<reuse id="z" href="#c" cxy="#a@c"/>
"##;
    let expected = r##"<use id="z" href="#b" x="4" y="2" class="c"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_wh_attrs() {
    // width/height should *not* be considered in reuse elements,
    // and just considered as context variables.
    let input = r##"
<specs>
<polyline id="a" points="0 0 $width $height"/>
</specs>
<reuse id="z" href="#a" x="7" y="2" width="10" height="0"/>
"##;
    let expected =
        r##"<polyline id="z" points="0 0 10 0" transform="translate(7, 2)" class="a"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_path() {
    // Check that reuse of a path element works.
    let input = r##"
<path id="a" d="M0 0L1 1"/>
<reuse id="z" href="#a" x="2" y="3"/>
"##;
    let expected = r#"<path id="z" d="M0 0L1 1" transform="translate(2, 3)" class="a"/>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<path id="a" d="M0 0L1 1"/>
<reuse id="z" href="#a" xy="#a|h 2"/>
"##;
    let expected = r#"<path id="z" d="M0 0L1 1" transform="translate(3, 0)" class="a"/>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<path id="a" d="M0 0L1 1"/>
<use id="z" href="#a" xy="#a|h 2"/>
"##;
    let expected = r##"<use id="z" href="#a" x="3" y="0"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_path_refvar() {
    // Check reuse of a path element containing a reference variable.
    let input = r##"
<specs>
<path id="origin" d="M0 0L $target@c"/>
</specs>
<point id="one" xy="1"/>
<reuse href="#origin" target="#one"/>
"##;
    let expected = r#"<path d="M0 0L 1 1" class="origin"/>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    let input = r##"
<specs>
<path id="diamond" d="M0 0 b-45 h$size b90 h$size b90 h$size z" text="$text"/>
</specs>
<reuse href="#diamond" size="2" text="ok?"/>
"##;
    let expected1 = r#"<path d="M0 0 l1.414 -1.414l1.414 1.414l-1.414 1.414z" class="diamond"/>"#;
    let expected2 = r#"<text x="1.414" y="0" class="d-text diamond">ok?</text>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_reuse_orderindex_1() {
    let input = r##"
<defs>
<symbol id="a">
</symbol>
</defs>
<reuse id="z" href="#a"/>
"##;
    let expected = r#"<g id="z" class="a">"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_orderindex_2() {
    let input = r##"
<defs>
<symbol id="a">
<rect wh="1"/><rect xy="^|h" wh="1"/>
</symbol>
</defs>
<reuse id="z" href="#a"/>
<rect id="z1" surround="^"/>
"##;
    let expected = r#"<rect id="z1" x="0" y="0" width="2" height="1""#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);
}

#[test]
fn test_reuse_orderindex_3() {
    let input = r##"
<specs>
<symbol id="a">
<rect wh="1"/><rect xy="^|h" wh="1"/>
</symbol>
<symbol id="b">
<rect wh="1"/><rect xy="^|h" wh="1"/>
</symbol>
</specs>
<reuse id="z" href="#a"/>
<reuse id="z1" href="#b" xy="#z|v"/>
<rect id="z2" surround="#z1"/>
"##;
    let expected1 = r#"<g id="z1" transform="translate(0, 1)""#;
    let expected2 = r#"<rect id="z2" x="0" y="1" width="2" height="1""#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_reuse_orderindex_4() {
    let input = r##"
<specs>
<symbol id="a">
<rect wh="1"/><rect xy="^|h" wh="1"/>
</symbol>
</specs>
<reuse id="z" href="#a"/>
<reuse id="z1" href="#a" xy="#z|v"/>
<rect id="z2" surround="#z1"/>
"##;
    let expected1 = r#"<g id="z1" transform="translate(0, 1)""#;
    let expected2 = r#"<rect id="z2" x="0" y="1" width="2" height="1""#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_reuse_orderindex_5() {
    let input = r##"
<specs>
<symbol id="a">
<rect wh="1"/><rect xy="^|h" wh="1"/>
</symbol>
</specs>
<reuse id="z" href="#a"/>
<reuse id="z1" href="#a" xy="^|v"/>
<rect id="z2" surround="^"/>
"##;
    let expected1 = r#"<g id="z1" transform="translate(0, 1)""#;
    let expected2 = r#"<rect id="z2" x="0" y="1" width="2" height="1""#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_specs_element_simple() {
    // Single-element custom definition: <r> maps to <rect>
    let input = r##"
<specs element="r">
  <rect wh="$w $h" text="$t"/>
</specs>
<r w="10" h="5" t="hello" xy="0"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"width="10""#);
    assert_contains!(output, r#"height="5""#);
    assert_contains!(output, "hello</text>");
    // The usage site's element name becomes a class on the output group
    assert_contains!(output, r#"class="r""#);
}

#[test]
fn test_specs_element_multi_child() {
    // Multi-element body: badge with rect + text
    let input = r##"
<specs element="badge">
  <rect wh="$w $h" rx="3"/>
  <text xy="2 {{$h * 0.7}}">$label</text>
</specs>
<badge w="60" h="20" label="Hello" xy="10 10"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"translate(10, 10)"#);
    assert_contains!(output, r#"width="60""#);
    assert_contains!(output, r#"height="20""#);
    assert_contains!(output, r#"rx="3""#);
    assert_contains!(output, "Hello</text>");
}

#[test]
fn test_specs_element_position_forwarding() {
    // xy on usage site becomes a translate on the wrapping <g>
    let input = r##"
<specs element="box">
  <rect wh="20 10"/>
</specs>
<box xy="5 15"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"translate(5, 15)"#);
    assert_contains!(output, r#"width="20""#);
}

#[test]
fn test_specs_element_expression_in_body() {
    // Expressions using $vars from usage site
    let input = r##"
<specs element="die">
  <rect wh="$s $s"/>
  <text cxy="{{$s / 2}} {{$s / 2}}">d$s</text>
</specs>
<die s="6" xy="0"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"width="6""#);
    assert_contains!(output, r#"height="6""#);
    assert_contains!(output, "d6");
}

#[test]
fn test_specs_element_multiple_instances() {
    // Same custom element used multiple times with different attrs
    let input = r##"
<specs element="dot">
  <circle r="$r"/>
</specs>
<dot r="5" xy="10 10"/>
<dot r="3" xy="20 20"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"r="5""#);
    assert_contains!(output, r#"r="3""#);
    // Both instances should produce a <g> with a translate
    let g_count = output.matches("translate(").count();
    assert_eq!(g_count, 2);
}

#[test]
fn test_specs_element_with_class() {
    // Classes on usage site are propagated
    let input = r##"
<specs element="box">
  <rect wh="10 10"/>
</specs>
<box xy="0" class="d-fill-red"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, "d-fill-red");
}

#[test]
fn test_specs_element_reserved_name_error() {
    // Using a reserved svgdx element name should fail
    let input = r##"<specs element="loop"><rect wh="1"/></specs>"##;
    let result = transform_str_default(input);
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert_contains!(err, "'loop' invalid");
}

#[test]
fn test_specs_element_alongside_regular_specs() {
    // Named specs can coexist with regular specs in the same document
    let input = r##"
<specs>
  <rect id="base" wh="20 10"/>
</specs>
<specs element="dot">
  <circle r="$r"/>
</specs>
<reuse href="#base" xy="0"/>
<dot r="5" xy="30 0"/>
"##;
    let output = transform_str_default(input).unwrap();
    // regular reuse still works
    assert_contains!(output, r#"width="20""#);
    // named element also works
    assert_contains!(output, r#"r="5""#);
    assert_contains!(output, r#"class="dot""#);
}

#[test]
fn test_specs_element_with_id_on_usage() {
    // id on usage site is preserved on the output group
    let input = r##"
<specs element="box">
  <rect wh="10 10"/>
</specs>
<box id="mybox" xy="0"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, r#"id="mybox""#);
}

#[test]
fn test_reuse_wh_expansion() {
    // check wh expands to width/height *variables* in reuse context
    let input = r##"
<specs>
<path id="p1" d="M0 0h${width} v${height}"/>
</specs>
<reuse id="r1" href="#p1" wh="10 5"/>
"##;
    let expected = r##"<path id="r1" d="M0 0h10 v5" class="p1"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected);

    // explicit width/height on reuse should override wh expansion
    let input = r##"
<specs><path id="p2" d="M0 0h${width} v{{$height / 2}}"/></specs>
<reuse id="r2" href="#p2" wh="70" width="20"/>
<reuse id="r3" href="#p2" wh="70" height="20"/>
"##;
    let expected1 = r##"<path id="r2" d="M0 0h20 v35" class="p2"/>"##;
    let expected2 = r##"<path id="r3" d="M0 0h70 v10" class="p2"/>"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}

#[test]
fn test_reuse_id_on_usage() {
    // id on usage site is injected as variable
    let input = r##"
<specs>
  <circle id="c" r="1"/>
  <g id="socket">
    <rect wh="18 5"/>
    <reuse id="${id}1" cxy="^" href="#c"/>
    <reuse id="${id}2" cxy="^" href="#c"/>
  </g>
</specs>
<reuse id="a" href="#socket"/>
<reuse id="b" href="#socket" xy="^|v 2"/>
"##;
    let expected = r##"
<g id="a" class="socket">
  <rect width="18" height="5"/>
  <circle id="a1" cx="9" cy="2.5" r="1" class="c"/>
  <circle id="a2" cx="9" cy="2.5" r="1" class="c"/>
</g>
<g id="b" transform="translate(0, 7)" class="socket">
  <rect width="18" height="5"/>
  <circle id="b1" cx="9" cy="2.5" r="1" class="c"/>
  <circle id="b2" cx="9" cy="2.5" r="1" class="c"/>
</g>
"##;
    let output = transform_str_default(input).unwrap();
    assert_eq!(output.trim(), expected.trim());
}

#[test]
fn test_reuse_builtin_standard_library() {
    let input = r##"<svg><reuse href="#d:document" wh="10 20"/></svg>"##;
    let output = transform_str(input, &TransformConfig::default().with_stdlib()).unwrap();

    assert_contains!(
        output,
        r#"<g stroke="black" fill="white" stroke-width="0.5" class="document">"#
    );
    assert_contains!(
        output,
        r#"<path d="M 7.5 0 v 2.5 h 2.5 v 17.5 h -10 v -20 h 7.5 l 2.5 2.5 h -2.5 z" style="stroke-linejoin: round; stroke: inherit; fill: inherit; stroke-width: inherit;"/>"#
    );
}

#[test]
fn test_reuse_builtin_standard_library_theme() {
    let input = r##"<svg><config theme="dark"/><reuse href="#d:document" wh="10 20"/></svg>"##;
    let output = transform_str(input, &TransformConfig::default().with_stdlib()).unwrap();

    assert_contains!(
        output,
        r##"<g stroke="#93a1a1" fill="#002b36" stroke-width="0.5" class="document">"##
    );
}

#[test]
fn test_var_fallback() {
    // variables in varTryDefault are ignored if lookup fails
    // useful for providing fallback values in reuse.
    let input = r##"
<specs>
<symbol id="tall">
<varTryDefault width="{{ $height * 0.5 }}" height="{{ $width * 2 }}"/>
<varDefault width="2" height="4"/>
<rect name="$name" width="$width" height="$height"/>
</symbol>
</specs>
<reuse name="z1" href="#tall"/>
<reuse name="z2" href="#tall" width="50"/>
<reuse name="z3" href="#tall" height="60"/>
<reuse name="z4" href="#tall" width="23" height="45"/>
"##;
    let expected1 = r#"<rect width="2" height="4" name="z1"/>"#;
    let expected2 = r#"<rect width="50" height="100" name="z2"/>"#;
    let expected3 = r#"<rect width="30" height="60" name="z3"/>"#;
    let expected4 = r#"<rect width="23" height="45" name="z4"/>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
    assert_contains!(output, expected3);
    assert_contains!(output, expected4);
}

#[test]
fn test_reuse_rotate() {
    // rotate on the use element itself.
    let input = r##"
<symbol id="t"><rect  wh="20 5"/></symbol>
<use href="#t" rotate="0"/>
<circle id="z1" xy="^|h 2" r="1"/>
<use href="#t" rotate="90"/>
<circle id="z2" xy="^|h 2" r="1"/>
"##;
    let expected1 = r#"<circle id="z1" cx="23" cy="2.5" r="1"/>"#;
    let expected2 = r#"<circle id="z2" cx="15.5" cy="2.5" r="1"/>"#;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);

    // same thing but reuse rather than use.
    let input = r##"
<symbol id="t"><rect  wh="20 5"/></symbol>
<reuse href="#t" rotate="0"/>
<circle id="z1" xy="^|h 2" r="1"/>
<reuse href="#t" rotate="90"/>
<circle id="z2" xy="^|h 2" r="1"/>
"##;
    let output = transform_str_default(input).unwrap();
    assert_contains!(output, expected1);
    assert_contains!(output, expected2);
}
