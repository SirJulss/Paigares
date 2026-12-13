// Licence-clean stand-in for @preview/xarrow:0.2.0 (which is GPL-3.0-only and uses `style`,
// removed from Typst). Written for the SP-PDF spike, MIT. Same call shape as MiTeX uses:
// xarrow(sym: <symbol>, body). The arrow stretches to the width of the label plus a margin.
#let xarrow(sym: sym.arrow.r.long, margin: 0.3em, body) = math.class(
  "relation",
  math.attach(math.limits(math.stretch(sym, size: 100% + 2 * margin)), t: body),
)
