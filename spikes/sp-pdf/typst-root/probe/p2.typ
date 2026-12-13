#set page(width: auto, height: auto, margin: 3pt)
#set text(font: "New Computer Modern")
#show math.equation: set text(font: "New Computer Modern Math")
#let rows(..args) = [#args.pos().len() rows: #repr(args.pos().map(r => if type(r) == array { r.len() } else { "x" }))]
1: $ \⟨ x \⟩ quad ⟨ x/y ⟩ quad |x/y| quad \| x/y \| quad ‖ x/y ‖ $
2: $ lr(a/b |) quad lr(\( a/b \)) quad lr(( a/b )) quad lr(\{ a/b \}) quad lr(size: #200%, \() $
3: $ stretch(→)^"long label here" quad stretch(⟶)^"long label here" quad stretch(⇒)^"abc" quad stretch(→, size: #3em) $
4: $ rows(a, b; c, d) quad rows(a, b;) quad rows(a, b) quad rows(a; b) $
5: $ f = #box($ a &= b + c \ &= d $) quad g $
6: inline $ x \ y $ and $a \ b$ text
7: $ a class("relation", \:) b quad a \; b quad \@ \# \" quad op("lim", limits: #true)_(x → 0) quad op("sin") x $
8: $ cases(1 & quad x ∈ A, 0 & quad "sonst") quad cases(reverse: #true, a, b) $
9: $ dot(x) dot.double(x) macron(x) breve(x) caron(x) circle(x) acute(x) grave(x) tilde(x) hat(x) arrow(x) arrow.l(x) arrow.l.r(x) overline(x) $
10: $ zws mat(1, ""; "", 4) quad mat(delim: #none, a, b; c, d) quad inline(mat(a, b; c, d)) $
