"""Formulas from Paigares 0.3 (/home/user/kladde, MIT, read-only) for SP-PDF corpus part (b).

Selection rule: every math segment that 0.3's fixtures and tests feed in as a recognised reading
or expect as a cleaned result (want values), plus the raw token-spaced model outputs of the
tidy_spacing table (realistic reader output). Each entry keeps the file:line it comes from.
verify() checks mechanically that the source line contains the literal in its escaped form.
Run: python3 -I kladde_formulas.py <kladde dir> <out json>
"""
import json, sys

E = []  # (latex, display, file, line, note)
def add(tex, file, line, display=False, note="", derived=False):
    E.append(dict(latex=tex, display=display, file=file, line=line, note=note, derived=derived))

T = "tests/latex.test.mjs"
for tex in [r"Q", r"\Sigma", r"q_0 \in Q", r"\delta(q,a) = p", r"\frac{n+1}{2n}"]:
    add(tex, T, 25, note="READ.lines")
for tex in [r"a", r"b", r"y", r"n", r"T(n)"]:
    add(tex, T, 26, note="READ.cells")
for tex in [r"q_0", r"q_1", r"x"]:
    add(tex, T, 27, note="READ.labels")
add(r"O(n²)", T, 82, note="raw reading with a superscript-two character")
add(r"O(n^{2})", T, 82, note="cleaned")
add(r"\rightarrow", T, 82, note="cleaned arrow")
add(r"x ≤ y", T, 84, note="raw reading with Unicode <=")
add(r"x \leq y", T, 84, note="cleaned")
add(r"\frac{a}{b", T, 85, note="unbalanced raw reading")
add(r"\frac{a}{b}", T, 85, note="cleaned")
add(r"M = (Q, \Sigma, \delta, q_0, F)", T, 97, display=True)
add(r"f(n) = 3n^2 + 2n", T, 114, display=True)
add(r"= O(n^2)", T, 114, display=True)
add(r"x \leq y", T, 114, display=True)
add(r"\begin{aligned}f(n) &= 3n^2 + 2n\\&= O(n^2)\end{aligned}", "static/js/latex.js", 320, display=True,
    note="preview form of the align run expected at tests/latex.test.mjs:115 (built by latex.js:320)", derived=True)
add(r"\begin{align*}" "\n" r"  f(n) &= 3n^2 + 2n \\" "\n" r"  &= O(n^2)" "\n" r"\end{align*}", T, 115, display=True,
    note="export form that the regex at this line expects", derived=True)
add(r"a = b", T, 116, display=True)
add(r"b = c", T, 116, display=True)
add(r"\begin{aligned}a &= b\\b &= c\end{aligned}", T, 117, display=True, note="preview form of the align* that the regex at this line expects", derived=True)
add(r"E = mc^2", T, 118, display=True)
add(r"\boxed{E = mc^2}", T, 119, display=True, note="the regex at this line expects it", derived=True)
add("a^2 + b^2 = c^2", T, 134, display=True)
add(r"a^2", T, 152)
add(r"x ≤ y", T, 174, note="raw reading in the pdflatex test")

R = "crates/paigares-server/src/recognize.rs"
add(r"\alpha", R, 343)
add(r"x ^ 2", R, 343, note="raw token-spaced reading")
add(r"x^2", "crates/paigares-server/src/export.rs", 316)

C = "crates/paigares-server/src/cleanup.rs"
for tex, line in [(r"q_0 \in Q", 511), (r"\frac{a}{b}", 513), (r"\delta(q,a) = p", 514), (r"x^2", 519),
                  (r"\alpha + \beta", 572), (r"a_1, a_2", 573), (r"q_0", 574), (r"\{1,2,3\}", 581),
                  (r"x \in A", 582), (r"y", 582), (r"\sum_{i=1}^n i", 583), (r"x^2 + y^2 = z^2", 587),
                  (r"\to", 588), (r"x_1 + 3", 589), (r"a_1 < a_2 <= a_3", 590), (r"\lambda", 591),
                  (r"\begin{pmatrix} 1 & 0 \\ 0 & 1 \end{pmatrix}", 592),
                  (r"\begin{pmatrix} 1 & 0 \\ 1 & 0 \end{pmatrix}", 593), (r"x+1", 595),
                  (r"\begin{pmatrix} a \end{pmatrix}", 596), (r"-", 597), (r"F \subseteq Q", 605),
                  (r"\frac{1}{2}", 607), (r"x_{1}", 614), (r"x^{2}", 614), (r"\int_0^1", 615),
                  (r"x", 617), (r"a\\b", 619), (r"z_1", 622)]:
    add(tex, C, line, note="clean_reading want")
for tex, line in [(r"\frac{a}{b}", 626), (r"x^2", 627), (r"x", 628), (r"E = mc^2", 631), (r"x+y", 634),
                  (r"\sqrt{2}", 635), (r"\begin{aligned} a &= b \\ c &= d \end{aligned}", 636),
                  (r"\begin{gathered} a = b \\ c \end{gathered}", 637), (r"\begin{aligned} a & b \\ c \end{aligned}", 638),
                  (r"\begin{gathered} x \\ y \end{gathered}", 639), (r"\begin{gathered} a \\ b \end{gathered}", 640),
                  (r"a", 641), ("\\begin{cases} a\nb \\end{cases}", 642), ("{a\nb}", 643),
                  (r"\begin{aligned} x &= 1 \\  &= 2 \end{aligned}", 644),
                  (r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}", 645), (r"\begin{Bmatrix} 0 & 0 \end{Bmatrix}", 646),
                  (r"\begin{matrix} a & b \end{matrix}", 649), (r"0", 650), (r"\begin{matrix} a \\ b \end{matrix}", 651),
                  (r"\,x", 655), (r"x \\ y", 659), (r"a\\begin{pmatrix} 1 \end{pmatrix}", 660),
                  (r"\begin{matrix} x \end{matrix} + \begin{bmatrix} y \end{bmatrix}", 661),
                  (r"\begin{matrix}\begin{matrix} x \end{matrix}\end{matrix}", 670),
                  ("x　=　y", 664)]:
    add(tex, C, line, display=("\\begin" in tex or "\\\\" in tex), note="clean_latex want")
for tex, line in [(r"x ^ { 2 }", 673), (r"\frac { a } { b }", 674), (r"\alpha \beta", 676), (r"\sum _ { i = 1 } ^ { n } i", 678),
                  (r"\mathrm { d } x", 679), (r"\cdot ä", 680), (r"\cdot 1", 681), (r"\ \ x", 682), (r"q _ 0", 683),
                  (r"\left ( x \right )", 684)]:
    add(tex, C, line, note="tidy_spacing input (raw reader output)")
for tex, line in [(r"x^{2}", 673), (r"\frac{a}{b}", 674), (r"\alpha x", 675), (r"\alpha\beta", 676), (r"a & b \\ c & d", 677),
                  (r"\sum_{i=1}^{n}i", 678), (r"\mathrm{d}x", 679), (r"\cdot1", 681), (r"\left(x\right)", 684), (r"ab", 685)]:
    add(tex, C, line, note="tidy_spacing want")
add(r"\$", C, 699, note="math_only want")

def escaped_forms(tex):
    js = tex.replace("\\", "\\\\").replace("\n", "\\n")
    rs = js.replace("　", "\\u{3000}")
    return {js, rs, tex}

def verify(root):
    bad = []
    for e in E:
        lines = open(f"{root}/{e['file']}", encoding="utf-8").read().split("\n")
        src = lines[e["line"] - 1]
        if not e["derived"] and not any(f in src for f in escaped_forms(e["latex"])):
            bad.append(e)
    return bad

if __name__ == "__main__":
    root, out = sys.argv[1], sys.argv[2]
    bad = verify(root)
    for b in bad:
        print("NOT FOUND at source line:", b, file=sys.stderr)
    seen, uniq = set(), []
    for e in E:
        key = (e["latex"], e["display"])
        if key in seen:
            continue
        seen.add(key)
        uniq.append(e)
    json.dump({"source": "Paigares 0.3 (/home/user/kladde), MIT licence, Copyright (c) 2026 Paigares contributors",
               "entries": uniq}, open(out, "w"), ensure_ascii=False, indent=1)
    print(f"{len(E)} entries, {len(uniq)} unique (latex, display), {len(bad)} not found at their line, {sum(e['derived'] for e in uniq)} derived from regex assertions")
