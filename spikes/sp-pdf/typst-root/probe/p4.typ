#set page(width: auto, height: auto, margin: 3pt)
#set text(font: "New Computer Modern", size: 12pt)
#show math.equation: set text(font: "New Computer Modern Math")
inline: $x = mat(delim: "(", a, frac(1, 2); c, d;) quad cases(a & "if" b, c) quad mat(delim: "(", inline(a), inline(frac(1, 2)); inline(c), inline(d);)$ end

display: $ x = mat(delim: "(", a, frac(1, 2); c, d;) quad cases(a & "if" b, c) quad mat(delim: "(", inline(a), inline(frac(1, 2)); inline(c), inline(d);) quad cases(inline(a) & inline("if" b), inline(c)) $
