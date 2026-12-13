#set page(width: auto, height: auto, margin: 2pt)
#set text(font: "New Computer Modern")
#show math.equation: set text(font: "New Computer Modern Math")
$ a ∩ b ⊕ c ⟨ x , y ⟩ ∂ f ∑_(i = 1)^n i ∏ ⋃_(i) A_i $
$ stretch(⟶)^(I I - 2 dot I) quad attach(stretch(⟶, size: #(100% + 0.6em)), t: x) $
$ lr(\{ x | x > 0 \}) quad lr(( a/b )) quad lr(. a/b |)_0^1 quad \( a \) \[ b \] \{ c \} $
$ mat(delim: "(", 1, 2, 3; 4, 5, 6; augment: #(vline: 2)) quad scr(L) quad cal(L) quad frak(A) $
$ x < = y quad x <= y quad a \/ b quad a \* b quad a ∗ b quad "text" quad op("rang") $
$ #block(math.display($ a &= b + c \ &= d $)) $
