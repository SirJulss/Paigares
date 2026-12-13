//! LaTeX/KaTeX math symbol commands mapped to Unicode characters (MIT, written for SP-PDF).
//! Emitting Unicode instead of Typst symbol names keeps the output independent of Typst's
//! symbol renames between versions (the main failure class of MiTeX 0.2.4 on Typst 0.15).

/// Returns the Unicode text for a symbol command (without the backslash).
pub fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        // Greek lowercase
        "alpha" => "α", "beta" => "β", "gamma" => "γ", "delta" => "δ", "epsilon" => "ϵ",
        "varepsilon" => "ε", "zeta" => "ζ", "eta" => "η", "theta" => "θ", "vartheta" => "ϑ",
        "iota" => "ι", "kappa" => "κ", "varkappa" => "ϰ", "lambda" => "λ", "mu" => "μ", "nu" => "ν",
        "xi" => "ξ", "omicron" => "ο", "pi" => "π", "varpi" => "ϖ", "rho" => "ρ", "varrho" => "ϱ",
        "sigma" => "σ", "varsigma" => "ς", "tau" => "τ", "upsilon" => "υ", "phi" => "ϕ",
        "varphi" => "φ", "chi" => "χ", "psi" => "ψ", "omega" => "ω", "digamma" => "ϝ",
        "thetasym" => "ϑ",
        // Greek uppercase
        "Gamma" => "Γ", "Delta" => "Δ", "Theta" => "Θ", "Lambda" => "Λ", "Xi" => "Ξ", "Pi" => "Π",
        "Sigma" => "Σ", "Upsilon" => "Υ", "Phi" => "Φ", "Psi" => "Ψ", "Omega" => "Ω",
        // Hebrew and letter-like
        "aleph" => "ℵ", "alef" => "ℵ", "alefsym" => "ℵ", "beth" => "ℶ", "gimel" => "ℷ", "daleth" => "ℸ",
        "hbar" => "ℏ", "hslash" => "ℏ", "ell" => "ℓ", "wp" => "℘", "weierp" => "℘", "Re" => "ℜ",
        "real" => "ℜ", "Im" => "ℑ", "image" => "ℑ", "partial" => "∂", "nabla" => "∇", "infty" => "∞",
        "infin" => "∞", "eth" => "ð", "imath" => "ı", "jmath" => "ȷ", "mho" => "℧", "Finv" => "Ⅎ",
        "Game" => "⅁", "complement" => "∁", "Bbbk" => "𝕜",
        // Binary operators
        "pm" => "±", "plusmn" => "±", "mp" => "∓", "times" => "×", "div" => "÷", "cdot" => "⋅",
        "cdotp" => "⋅", "sdot" => "⋅", "ast" => "∗", "star" => "⋆", "circ" => "∘", "bullet" => "∙",
        "bull" => "∙", "oplus" => "⊕", "ominus" => "⊖", "otimes" => "⊗", "oslash" => "⊘", "odot" => "⊙",
        "circledast" => "⊛", "circledcirc" => "⊚", "circleddash" => "⊝", "boxplus" => "⊞",
        "boxminus" => "⊟", "boxtimes" => "⊠", "boxdot" => "⊡", "cup" => "∪", "cap" => "∩",
        "Cup" => "⋓", "Cap" => "⋒", "sqcup" => "⊔", "sqcap" => "⊓", "vee" => "∨", "lor" => "∨",
        "wedge" => "∧", "land" => "∧", "and" => "∧", "setminus" => "∖", "smallsetminus" => "∖",
        "wr" => "≀", "amalg" => "⨿", "uplus" => "⊎", "dagger" => "†", "dag" => "†", "ddagger" => "‡",
        "ddag" => "‡", "Dagger" => "‡", "lhd" => "⊲", "rhd" => "⊳", "unlhd" => "⊴", "unrhd" => "⊵",
        "bigcirc" => "◯", "diamond" => "⋄", "triangleleft" => "◃", "triangleright" => "▹",
        "bigtriangleup" => "△", "bigtriangledown" => "▽", "dotplus" => "∔", "divideontimes" => "⋇",
        "ltimes" => "⋉", "rtimes" => "⋊", "leftthreetimes" => "⋋", "rightthreetimes" => "⋌",
        "curlywedge" => "⋏", "curlyvee" => "⋎", "barwedge" => "⊼", "veebar" => "⊻",
        "doublebarwedge" => "⩞", "centerdot" => "⋅", "intercal" => "⊺", "minuso" => "⦵",
        // Relations
        "leq" => "≤", "le" => "≤", "geq" => "≥", "ge" => "≥", "neq" => "≠", "ne" => "≠",
        "equiv" => "≡", "approx" => "≈", "sim" => "∼", "simeq" => "≃", "cong" => "≅", "propto" => "∝",
        "varpropto" => "∝", "prec" => "≺", "succ" => "≻", "preceq" => "⪯", "succeq" => "⪰",
        "ll" => "≪", "gg" => "≫", "lll" => "⋘", "ggg" => "⋙", "subset" => "⊂", "supset" => "⊃",
        "sub" => "⊂", "subseteq" => "⊆", "sube" => "⊆", "supseteq" => "⊇", "supe" => "⊇",
        "subsetneq" => "⊊", "supsetneq" => "⊋", "subseteqq" => "⫅", "supseteqq" => "⫆",
        "Subset" => "⋐", "Supset" => "⋑", "sqsubset" => "⊏", "sqsupset" => "⊐", "sqsubseteq" => "⊑",
        "sqsupseteq" => "⊒", "in" => "∈", "isin" => "∈", "ni" => "∋", "owns" => "∋", "notin" => "∉",
        "notni" => "∌", "vdash" => "⊢", "dashv" => "⊣", "models" => "⊨", "vDash" => "⊨", "Vdash" => "⊩",
        "Vvdash" => "⊪", "perp" => "⊥", "parallel" => "∥", "shortparallel" => "∥", "nparallel" => "∦",
        "mid" => "∣", "shortmid" => "∣", "nmid" => "∤", "bowtie" => "⋈", "Join" => "⋈", "smile" => "⌣",
        "frown" => "⌢", "smallsmile" => "⌣", "smallfrown" => "⌢", "doteq" => "≐", "doteqdot" => "≑",
        "Doteq" => "≑", "asymp" => "≍", "leqslant" => "⩽", "geqslant" => "⩾", "leqq" => "≦", "geqq" => "≧",
        "lesssim" => "≲", "gtrsim" => "≳", "lessapprox" => "⪅", "gtrapprox" => "⪆", "lessgtr" => "≶",
        "gtrless" => "≷", "lesseqgtr" => "⋚", "gtreqless" => "⋛", "triangleq" => "≜", "coloneqq" => "≔",
        "coloneq" => "≔", "eqqcolon" => "≕", "eqcolon" => "≕", "Coloneqq" => "⩴", "approxeq" => "≊",
        "thicksim" => "∼", "thickapprox" => "≈", "backsim" => "∽", "backsimeq" => "⋍", "eqsim" => "≂",
        "risingdotseq" => "≓", "fallingdotseq" => "≒", "circeq" => "≗", "bumpeq" => "≏", "Bumpeq" => "≎",
        "eqcirc" => "≖", "vartriangleleft" => "⊲", "vartriangleright" => "⊳", "trianglelefteq" => "⊴",
        "trianglerighteq" => "⊵", "between" => "≬", "pitchfork" => "⋔", "therefore" => "∴",
        "because" => "∵", "nleq" => "≰", "ngeq" => "≱", "nless" => "≮", "ngtr" => "≯", "nleqslant" => "≰",
        "ngeqslant" => "≱", "lneq" => "⪇", "gneq" => "⪈", "lneqq" => "≨", "gneqq" => "≩",
        "nsubseteq" => "⊈", "nsupseteq" => "⊉", "subsetneqq" => "⫋", "supsetneqq" => "⫌",
        "ncong" => "≇", "nsim" => "≁", "nprec" => "⊀", "nsucc" => "⊁", "npreceq" => "⋠", "nsucceq" => "⋡",
        "nvdash" => "⊬", "nvDash" => "⊭", "nVdash" => "⊮", "nVDash" => "⊯", "ntriangleleft" => "⋪",
        "ntriangleright" => "⋫", "ntrianglelefteq" => "⋬", "ntrianglerighteq" => "⋭",
        "precsim" => "≾", "succsim" => "≿", "precapprox" => "⪷", "succapprox" => "⪸",
        "curlyeqprec" => "⋞", "curlyeqsucc" => "⋟", "preccurlyeq" => "≼", "succcurlyeq" => "≽",
        "blacktriangleleft" => "◀", "blacktriangleright" => "▶", "multimap" => "⊸", "origof" => "⊶",
        "imageof" => "⊷", "eqslantless" => "⪕", "eqslantgtr" => "⪖", "lessdot" => "⋖", "gtrdot" => "⋗",
        // Arrows
        "to" => "→", "rightarrow" => "→", "rarr" => "→", "gets" => "←", "leftarrow" => "←", "larr" => "←",
        "leftrightarrow" => "↔", "lrarr" => "↔", "harr" => "↔", "Rightarrow" => "⇒", "Rarr" => "⇒",
        "rArr" => "⇒", "Leftarrow" => "⇐", "Larr" => "⇐", "lArr" => "⇐", "Leftrightarrow" => "⇔",
        "Lrarr" => "⇔", "Harr" => "⇔", "hArr" => "⇔", "implies" => "⟹", "impliedby" => "⟸", "iff" => "⟺",
        "longrightarrow" => "⟶", "longleftarrow" => "⟵", "longleftrightarrow" => "⟷",
        "Longrightarrow" => "⟹", "Longleftarrow" => "⟸", "Longleftrightarrow" => "⟺",
        "mapsto" => "↦", "longmapsto" => "⟼", "mapsfrom" => "↤", "hookrightarrow" => "↪",
        "hookleftarrow" => "↩", "uparrow" => "↑", "uarr" => "↑", "downarrow" => "↓", "darr" => "↓",
        "updownarrow" => "↕", "Uparrow" => "⇑", "Uarr" => "⇑", "Downarrow" => "⇓", "Darr" => "⇓",
        "Updownarrow" => "⇕", "nearrow" => "↗", "searrow" => "↘", "swarrow" => "↙", "nwarrow" => "↖",
        "leadsto" => "⇝", "rightsquigarrow" => "⇝", "leftrightsquigarrow" => "↭",
        "rightharpoonup" => "⇀", "rightharpoondown" => "⇁", "leftharpoonup" => "↼",
        "leftharpoondown" => "↽", "rightleftharpoons" => "⇌", "leftrightharpoons" => "⇋",
        "twoheadrightarrow" => "↠", "twoheadleftarrow" => "↞", "rightarrowtail" => "↣",
        "leftarrowtail" => "↢", "curvearrowright" => "↷", "curvearrowleft" => "↶",
        "circlearrowright" => "↻", "circlearrowleft" => "↺", "Rrightarrow" => "⇛", "Lleftarrow" => "⇚",
        "upuparrows" => "⇈", "downdownarrows" => "⇊", "rightrightarrows" => "⇉", "leftleftarrows" => "⇇",
        "rightleftarrows" => "⇄", "leftrightarrows" => "⇆", "Lsh" => "↰", "Rsh" => "↱",
        "looparrowright" => "↬", "looparrowleft" => "↫", "nrightarrow" => "↛", "nleftarrow" => "↚",
        "nRightarrow" => "⇏", "nLeftarrow" => "⇍", "nleftrightarrow" => "↮", "nLeftrightarrow" => "⇎",
        "restriction" => "↾", "upharpoonright" => "↾", "downharpoonright" => "⇂", "upharpoonleft" => "↿",
        "downharpoonleft" => "⇃", "dashrightarrow" => "⇢", "dashleftarrow" => "⇠",
        // Big operators
        "sum" => "∑", "prod" => "∏", "coprod" => "∐", "int" => "∫", "iint" => "∬", "iiint" => "∭",
        "oint" => "∮", "oiint" => "∯", "oiiint" => "∰", "smallint" => "∫", "bigcup" => "⋃",
        "bigcap" => "⋂", "bigoplus" => "⨁", "bigotimes" => "⨂", "bigodot" => "⨀", "biguplus" => "⨄",
        "bigsqcup" => "⨆", "bigvee" => "⋁", "bigwedge" => "⋀",
        // Delimiters as plain symbols
        "langle" => "⟨", "rangle" => "⟩", "lang" => "⟨", "rang" => "⟩", "lceil" => "⌈", "rceil" => "⌉",
        "lfloor" => "⌊", "rfloor" => "⌋", "lgroup" => "⟮", "rgroup" => "⟯", "lmoustache" => "⎰",
        "rmoustache" => "⎱", "ulcorner" => "⌜", "urcorner" => "⌝", "llcorner" => "⌞", "lrcorner" => "⌟",
        "llbracket" => "⟦", "rrbracket" => "⟧", "lBrace" => "⦃", "rBrace" => "⦄", "lbrace" => "{",
        "rbrace" => "}", "lbrack" => "[", "rbrack" => "]", "lparen" => "(", "rparen" => ")",
        "vert" => "|", "lvert" => "|", "rvert" => "|", "Vert" => "‖", "lVert" => "‖", "rVert" => "‖",
        "backslash" => "\\",
        // Miscellaneous
        "forall" => "∀", "exists" => "∃", "exist" => "∃", "nexists" => "∄", "neg" => "¬", "lnot" => "¬",
        "top" => "⊤", "bot" => "⊥", "emptyset" => "∅", "varnothing" => "∅", "empty" => "∅",
        "prime" => "′", "backprime" => "‵", "angle" => "∠", "measuredangle" => "∡", "sphericalangle" => "∢",
        "clubsuit" => "♣", "clubs" => "♣", "diamondsuit" => "♢", "diamonds" => "♢", "heartsuit" => "♡",
        "hearts" => "♡", "spadesuit" => "♠", "spades" => "♠", "flat" => "♭", "natural" => "♮",
        "sharp" => "♯", "surd" => "√", "checkmark" => "✓", "maltese" => "✠", "degree" => "°",
        "pounds" => "£", "mathsterling" => "£", "yen" => "¥", "copyright" => "©", "circledR" => "®",
        "circledS" => "Ⓢ", "S" => "§", "sect" => "§", "P" => "¶", "lozenge" => "◊", "blacklozenge" => "⧫",
        "bigstar" => "★", "diagup" => "╱", "diagdown" => "╲", "square" => "□", "Box" => "□",
        "blacksquare" => "■", "Diamond" => "◇", "triangle" => "△", "vartriangle" => "△",
        "triangledown" => "▽", "blacktriangle" => "▲", "blacktriangledown" => "▼",
        "cdots" => "⋯", "dotsb" => "⋯", "dotsi" => "⋯", "dotsm" => "⋯", "ldots" => "…", "dots" => "…",
        "dotsc" => "…", "dotso" => "…", "mathellipsis" => "…", "vdots" => "⋮", "ddots" => "⋱",
        "iddots" => "⋰", "ldotp" => ".", "textellipsis" => "…",
        _ => return None,
    })
}

/// Big operators (Typst lays them out with limits in display style, like KaTeX).
pub fn is_big_op(name: &str) -> bool {
    matches!(
        name,
        "sum" | "prod" | "coprod" | "int" | "iint" | "iiint" | "oint" | "oiint" | "oiiint" | "smallint"
            | "bigcup" | "bigcap" | "bigoplus" | "bigotimes" | "bigodot" | "biguplus" | "bigsqcup"
            | "bigvee" | "bigwedge" | "intop"
    )
}

/// Named operators: (shown text, takes limits in display style).
pub fn named_op(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "arcsin" => ("arcsin", false), "arccos" => ("arccos", false), "arctan" => ("arctan", false),
        "arctg" => ("arctg", false), "arcctg" => ("arcctg", false), "arg" => ("arg", false),
        "ch" => ("ch", false), "cos" => ("cos", false), "cosec" => ("cosec", false), "cosh" => ("cosh", false),
        "cot" => ("cot", false), "cotg" => ("cotg", false), "coth" => ("coth", false), "csc" => ("csc", false),
        "ctg" => ("ctg", false), "cth" => ("cth", false), "deg" => ("deg", false), "dim" => ("dim", false),
        "exp" => ("exp", false), "hom" => ("hom", false), "ker" => ("ker", false), "lg" => ("lg", false),
        "ln" => ("ln", false), "log" => ("log", false), "sec" => ("sec", false), "sin" => ("sin", false),
        "sinh" => ("sinh", false), "sh" => ("sh", false), "tan" => ("tan", false), "tanh" => ("tanh", false),
        "tg" => ("tg", false), "th" => ("th", false), "det" => ("det", true), "gcd" => ("gcd", true),
        "inf" => ("inf", true), "lim" => ("lim", true), "liminf" => ("lim inf", true),
        "limsup" => ("lim sup", true), "max" => ("max", true), "min" => ("min", true), "Pr" => ("Pr", true),
        "sup" => ("sup", true), "injlim" => ("inj lim", true), "projlim" => ("proj lim", true),
        "argmax" => ("arg max", true), "argmin" => ("arg min", true),
        _ => return None,
    })
}

/// Precomposed negations for `\not X`.
pub fn negated(sym: &str) -> Option<&'static str> {
    Some(match sym {
        "=" => "≠", "∈" => "∉", "≡" => "≢", "⊂" => "⊄", "⊃" => "⊅", "⊆" => "⊈", "⊇" => "⊉", "∋" => "∌",
        "<" => "≮", ">" => "≯", "≤" => "≰", "≥" => "≱", "∼" => "≁", "≈" => "≉", "≅" => "≇", "∣" => "∤",
        "∥" => "∦", "∃" => "∄", "≃" => "≄", "≺" => "⊀", "≻" => "⊁", "⊢" => "⊬", "⊨" => "⊭",
        _ => return None,
    })
}

/// CSS/xcolor colour names KaTeX accepts that Typst does not name itself, as hex.
pub fn color_hex(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "black" => "#000000", "white" => "#ffffff", "red" => "#ff0000", "green" => "#008000",
        "lime" => "#00ff00", "blue" => "#0000ff", "cyan" => "#00ffff", "aqua" => "#00ffff",
        "magenta" => "#ff00ff", "fuchsia" => "#ff00ff", "yellow" => "#ffff00", "gray" | "grey" => "#808080",
        "lightgray" => "#d3d3d3", "darkgray" => "#a9a9a9", "orange" => "#ffa500", "purple" => "#800080",
        "violet" => "#ee82ee", "teal" => "#008080", "olive" => "#808000", "navy" => "#000080",
        "maroon" => "#800000", "brown" => "#a52a2a", "pink" => "#ffc0cb", "gold" => "#ffd700",
        "silver" => "#c0c0c0", "indigo" => "#4b0082",
        _ => return None,
    })
}

/// KaTeX's colour shortcut macros (\red{..}, \blue{..}, ...) with KaTeX's own values.
pub fn color_macro(name: &str) -> Option<&'static str> {
    Some(match name {
        "red" => "#df0030", "blue" => "#6495ed", "green" => "#28ae7b", "gray" => "#6b6b6b",
        "purple" => "#9d38bd", "orange" => "#ff8c00", "pink" => "#ff00af", "gold" => "#ffd700",
        "teal" => "#01a995", "maroon" => "#ac2d35", "mintA" => "#f5f9e8", "yellow" => "#ffff00",
        _ => return None,
    })
}
