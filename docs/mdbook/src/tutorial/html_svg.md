# Delta 11 - Including SVG & HTML

> `svgdx` documents can include fragments of HTML and SVG

## Overview

While writing svgdx documents entirely by hand from scratch might be some sort of ideal, in practice it's likely you want to include content from existing sources of SVG documents.
Perhaps you have a favourite SVG icon you want to include, or you want to include a blob of styled HTML.

`svgdx` supports these in three different ways:

 * embedded `svg` elements: just include the entire content of the SVG document at the appropriate place in your document.
 * the `foreignObject` element: since svg is a superset of SVG, you may include arbitrary html content with an appropriate `xmlns` attribute in SVG's `foreignObject` element that is designed for exactly this purpose.
 * the `svgdx`-specific `html` custom element or attribute: this autogenerates a `foreignObject` element with a bbox-filling `<div>` containing its inner content.

  > Note that html content (whether through the `html` custom element / attribute or as part of `foreignObject`) are only supported in selected applications; if your output will only be consumed by web-browsers then you are probably fine, but SVG editing applications may fail to recognise any non-SVG content.

## Including SVG

To include a source of SVG data as-is, simply include it in the input document at the appropriate place.

The presence or absence of the `xmlns` attribute (regardless of value) on an `<svg>` element tells `svgdx` whether to process the inner elements: if **present** (as it normally will be for SVG from other tools), it is considered a 'real' SVG source and its content is passed through untouched. If the `xmlns` attribute is **absent**, the content is considered an `svgdx` source, and it is processed as such.

A nested `<svg>` element takes part in layout similarly to a `<rect>`: it may be sized and positioned using the usual `svgdx` attributes, including relative positioning, and other elements may be positioned relative to it. Its specified outer dimensions determine its bounding box, regardless of any inner elements.

```xml-svgdx
<svg>
  <rect id="r1" wh="20"/>
  <svg id="icon" xy="^|h 5" wh="20" viewBox="0 0 10 10"
       xmlns="http://www.w3.org/2000/svg">
    <path d="M5 0 L10 10 L0 10 z" style="fill: teal; stroke: none"/>
  </svg>
  <circle id="c1" xy="^|h 5" wh="20"/>
  <line start="#r1" end="#icon"/>
  <line start="#icon" end="#c1"/>
</svg>
```

### Reusing SVG content

SVG placed inside `<defs>` or `<specs>` isn't rendered directly, but can be instantiated as required with `<use>` or `<reuse>` respectively (see [reuse](./reuse.md)). This can be used to build up a [library](./libraries.md), allowing sharing shapes between documents.

The following example uses SVG derived from [https://github.com/tabler/tabler-icons](https://github.com/tabler/tabler-icons) - specifically the [filled/air-balloon.svg](https://github.com/tabler/tabler-icons/blob/main/icons/filled/air-balloon.svg) icon.

```xml-svgdx
<svg>
  <config auto-style-mode="none" seed="43"/>

  <defs>
    <svg id="balloon" xmlns="http://www.w3.org/2000/svg"
         width="24" height="24" viewBox="0 0 24 24" fill="inherit">
      <path d="M13 18a2 2 0 0 1 2 2v1a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-1a2 2 0 0 1 2 -2z"/>
      <path d="M12 1a7 7 0 0 1 7 7c0 4.185 -3.297 9 -7 9s-7 -4.815 -7 -9a7 7 0 0 1 7 -7"/>
    </svg>
  </defs>

  <loop count="5">
    <use x="{{random() * 100}}" y="{{random() * 100}}" href="#balloon"
        style="fill:{{_(if(randint(0,1) eq 1, 'blue', 'orange'))}}"/>
  </loop>
</svg>
```

With `<reuse>`, each instance can be given its own size and the content will be scaled to fit.

```xml-svgdx
<svg>
  <specs>
    <svg id="target" xmlns="http://www.w3.org/2000/svg"
         width="10" height="10" viewBox="0 0 10 10">
      <circle cx="5" cy="5" r="4" style="fill: none; stroke: red"/>
      <circle cx="5" cy="5" r="1" style="fill: red; stroke: none"/>
    </svg>
  </specs>
  <reuse href="#target"/>
  <reuse href="#target" xy="^|h 3" width="20" height="20"/>
  <reuse href="#target" xy="^|h 3" width="30" height="30"/>
</svg>
```

### Tips for including SVG

* If importing an existing SVG file, omit any XML declarations or doctype lines (`<?xml ...?>` or `DOCTYPE`).
* Normal svgdx layout needs the `width` and `height` values without units. Values such as `2cm` or `50%` are kept as written, but don't contribute to the document size.
* Auto-styles apply to the whole document including imported SVG content: by default `<rect>` elements gain a white fill and black stroke, and `<path>` elements a black stroke and _no_ fill. These take priority over attributes like `fill="red"`. Use a `style` attribute on the shape, or `<config auto-style-mode="none"/>` to disable auto-styles.
* Similarly, `id` values and `<style>` rules in pasted SVG will leak to the rest of the document, so be aware of potential clashes.
* To set the fill or stroke of each instance when using `<use>` or `<reuse>`, the CSS `inherit` value on the source `<svg>` may work better than `currentColor`.

## Including HTML

SVG has very limited support for laying out text - in particular there's no automatic line wrapping. The standard `<foreignObject>` element allows HTML to be embedded in SVG - in some circumstances this may be an effective solution.

> HTML inside SVG is generally only supported by web browsers. Image viewers, editors and converters will often show nothing at all.
> If your diagram needs to be portable, stick with [shape text](./shape_text.md) (including its `md` attribute for simple formatting).

### The `html` element

`<foreignObject>` needs a size, and an inner element with the XHTML namespace before it is much use. The `svgdx` custom `<html>` element provides a shortcut to facilitate this, generating a `<foreignObject>` containing a `<div>`, with content nested inside.

```xml-svgdx
<svg>
  <html wh="60 30">
    <b>Wrapped text</b> is easy with HTML: this paragraph
    flows to fit the <i>width</i> of the element.
    <ul style="padding-left: 10px">
      <li>lists</li>
      <li>and <s>other</s> <code>markup</code> <strong>work</strong> too</li>
    </ul>
  </html>
</svg>
```

The content must be well-formed XML, so write `<br/>` rather than `<br>`, and `&#160;` rather than `&nbsp;`. It is passed through as-is, so variables and expressions are not evaluated within it.

The usual layout attributes as well as `id` and any classes are applied to the generated `<foreignObject>` element,
while the content of any `style` attribute is applied to the generated `<div>`. Note it takes CSS properties as used in HTML, e.g. `color` and `background` rather than `fill`.
The defaults for these (and the font), follow the document [theme](./auto_styles.md).
Be aware that CSS for HTML may differ from the expectations of svgdx (i.e. one px to one user-unit), so styling may need adapting (e.g. the 10px padding for list elements above).

```xml-svgdx
<svg>
  <html id="note" wh="50 20" class="d-softshadow"
        style="background: papayawhip; border: 0.5px solid tan">
    <b>Note:</b> this annotation is <small>HTML</small> and is styled with CSS.
  </html>
  <circle id="c" xy="#note|h 15" r="10"/>
  <line start="#note" end="#c" class="d-arrow"/>
</svg>
```

### The `html` attribute

For the common case of HTML within a shape, any element may be given an `html` attribute, analogous to `text`. Use `html-style` (or `text-style`) to style it, and `text-loc` to align it.

```xml-svgdx
<svg>
  <rect wh="40 20" html="some <b>bold</b> and <i>italic</i> text"/>
  <rect xy="^|h 5" wh="40 20" text-loc="tl"
        html="<code>top left</code>" html-style="color: blue"/>
</svg>
```

Unlike element content, variables and expressions _are_ evaluated in the `html` attribute. The HTML fills the shape's bounding box, so for lines (which have no area) use a separate `<html rel="...">` element with a size, as above.

### Positioning relative to other elements

As well as normal positioning, `<html>` may be attached to another element either by nesting it within a shape element, or using the `rel` attribute, much like `<text>`.
Without a size it fills the referenced element; with a size, `text-loc` selects position. `text-loc` also aligns the content - (centred by default as with text).

```xml-svgdx
<svg>
  <rect id="r" wh="50 30"/>
  <html rel="#r">fills the <b>whole</b> rectangle</html>
  <rect id="s" xy="#r|h 5" wh="50 30"/>
  <html rel="#s" wh="30 8" text-loc="br"
        style="background: gold">bottom right</html>
  <line id="l" xy="#r|v 15" wh="105 0"/>
  <html rel="#l" wh="40 8" text-loc="t">above a line</html>
</svg>
```

### Nesting `html` within a shape

An `<html>` element may also be placed inside a shape, which avoids having to escape markup in an attribute, or give the shape an `id`. It behaves like an `<html>` element following the shape with a `rel` attribute referencing it, so the layout attributes above all apply. In addition, any `text-loc` (and related `text-*` offset attributes and `d-text-inside` / `d-text-outside` classes) and `text-style` on the shape also apply to the nested `<html>`, unless it sets its own.

```xml-svgdx
<svg>
  <rect wh="50 30">
    <html>Some <b>bold</b> text</html>
  </rect>
  <rect xy="^|h 5" wh="50 30">
    <html wh="30 8" text-loc="b" style="background: gold">label</html>
  </rect>
</svg>
```

### Using `foreignObject` directly

If the generated `<div>` gets in the way, use `<foreignObject>` itself. It supports the same layout attributes, but the content is entirely up to you - including the XHTML namespace.

```xml-svgdx
<svg>
  <foreignObject wh="50 10" style="font-size: 4px">
    <div xmlns="http://www.w3.org/1999/xhtml">All your own work</div>
  </foreignObject>
</svg>
```
