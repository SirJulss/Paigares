// Helpers called by formulas from the SP-PDF own converter (LaTeX/KaTeX subset -> Typst 0.15).
// Written for the spike, MIT. Everything else the converter emits is built-in Typst math.

// Arrays whose columns are not all aligned the same way (mat() has one alignment for all columns).
// cols: the LaTeX column spec ("rrr|r|l"), hl/dhl: row indices that get a solid/dashed rule above.
#let pgarray(cols: "c", hl: (), dhl: (), ..args) = {
  let rows = args.pos().map(r => if type(r) == array { r } else { (r,) })
  let aligns = ()
  let vl = ()
  let dvl = ()
  for ch in cols.clusters() {
    if ch == "|" { vl.push(aligns.len()) } else if ch == ":" { dvl.push(aligns.len()) } else if ch in ("l", "c", "r") { aligns.push(ch) }
  }
  let n = calc.max(1, aligns.len(), ..rows.map(r => r.len()))
  let amap = (l: left, c: center, r: right)
  let cells = rows.map(r => r + ((none,) * (n - r.len()))).flatten().map(c => if c == none { [] } else { $c$ })
  let thin = 0.04em
  math.class("normal", box(baseline: 50% - 0.25em, grid(
    columns: n,
    align: (x, y) => amap.at(aligns.at(x, default: "c")) + horizon,
    inset: (x: 0.45em, y: 0.18em),
    ..cells,
    ..vl.map(x => grid.vline(x: x, stroke: thin)),
    ..dvl.map(x => grid.vline(x: x, stroke: (thickness: thin, dash: "dashed"))),
    ..hl.map(y => grid.hline(y: y, stroke: thin)),
    ..dhl.map(y => grid.hline(y: y, stroke: (thickness: thin, dash: "dashed"))),
  )))
}

// A multi-line aligned block inside a larger formula, centred on the math axis like KaTeX's aligned.
#let pgaligned(body) = math.class("normal", box(baseline: 50% - 0.25em, math.equation(block: true, numbering: none, body)))

// \boxed, \fbox, \colorbox, \fcolorbox
#let pgboxed(body, fill: none, stroke: 0.04em) = box(fill: fill, stroke: stroke, inset: (x: 0.3em, y: 0.3em), outset: (y: 0.1em), body)

// \rule{w}{h}, \phantom and friends
#let pgrule(w, h, raise: 0pt) = box(width: w, height: h, fill: black, baseline: raise)
#let pghide(body, w: true, h: true) = if w and h { hide(body) } else if w { box(height: 0pt, hide(body)) } else { box(width: 0pt, hide(body)) }
// \llap, \rlap, \clap (zero-width overlap)
#let pglap(body, side) = box(width: 0pt, align(if side == "l" { right } else if side == "r" { left } else { center }, box(body)))
