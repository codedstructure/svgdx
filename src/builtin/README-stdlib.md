# Builtin stdlib authoring

`src/builtin/stdlib.xml` is embedded as the `d` library. Each child under `<specs>` becomes available as a reusable builtin such as `<reuse href="#d:document"/>` whenever the transform is run with `--stdlib` or `TransformConfig::with_stdlib()`.

## Pattern

Every entry in the file follows the same shape:

1. Wrap the reusable geometry in `<g id="name">`.
2. Negotiate size first.
   - Use `varTryDefault` to map a single `size` input onto a default width/height pair.
   - Add a second `varTryDefault` to derive the missing dimension from the other one when only `width` or `height` is supplied.
   - Finish with `varDefault` for the final fallback.
3. Pull repeated lengths into `<var>` definitions so path data stays proportional and readable.
4. Emit the geometry, usually as a single `<path>`.
5. Keep the local coordinate system rooted at `0 0` and keep the default bbox small, typically no larger than `10x10`.

`document`, `store`, and `pipeline` show the standard width/height fallback pattern. `cloud` and `actor` show how to derive several helper lengths before drawing. `message` is the most compact icon-style example.

## Theme defaults

The outer `<g>` of each entry sets `stroke`, `fill` and `stroke-width` from the theme variables `$_theme_stroke`, `$_theme_fill` and `$_theme_stroke_width` (see `themes.xml`), and each child shape uses `style="stroke:inherit;fill:inherit;stroke-width:inherit"` to pick these up.

## Template

```xml
<g id="example">
  <varTryDefault width="{{ $size }}" height="{{ $size * 3/4 }}"/>
  <varTryDefault width="{{ $height * 4/3 }}" height="{{ $width * 3/4 }}"/>
  <varDefault width="8" height="6"/>
  <var inset="{{ min($width, $height) / 5 }}"/>
  <path d="..."/>
</g>
```

Use `fill-rule="evenodd"` when one path needs interior cutouts, as in overlapping documents, floppy-disk windows, or clipboard paper insets.

## Smoke check

When iterating on a builtin, push a tiny reuse snippet through the CLI with the embedded stdlib enabled:

```sh
printf '<svg><reuse href="#d:close"/></svg>\n' | cargo run --quiet --bin svgdx -- --stdlib - -
```

Swap `close` for the id you are working on.