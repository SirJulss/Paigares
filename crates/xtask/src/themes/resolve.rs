//! Resolves one theme variant: slots to tokens (layer 2 to 3), the contrast gate, and the repairs.
//!
//! Repair order (plan, Designsystem; ux-design §8.1):
//! 1. A derived tint (`mix(a, b, t, min)`, for example accent-soft) that is the background of a
//!    failing pair first gets a smaller share `t`, down to `min`. No palette colour changes.
//! 2. The token the pair belongs to takes the next palette step from its list.
//! 3. Only then its OKLCH lightness moves (hue kept, chroma reduced only to stay inside sRGB), in
//!    steps of 0.001, as little as the pair needs. Every move is logged with its ΔL; a variant with
//!    a move above 0.02 is "angepasst" / "adjusted", and a move above 0.08 needs the owner's decision
//!    in themes/gate.toml.
//!
//! Inks and highlighters are house colours. On light paper the resolver picks the highlighter
//! opacity per colour; on dark paper it moves the tint's lightness for that theme's paper.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use super::colour::{
    Rgb8, Vision, contrast, delta_e, lightness, mix, multiply, relative_luminance, with_lightness,
};
use super::data::{Family, HIGHLIGHTERS, INKS, Kind, Spec, Themes, Tone, VariantDef, default_spec};
use super::expr::Expr;

/// Size of one lightness step, in OKLab L.
pub const SHIFT_STEP: f64 = 0.001;
/// Largest lightness move the resolver tries (0.3 in OKLab L).
pub const MAX_SHIFT_STEPS: u32 = 300;
/// A move above this marks the variant "angepasst" / "adjusted" (plan, Designsystem).
pub const ADJUSTED_DELTA_L: f64 = 0.02;
/// A move above this needs the owner's decision (plan, Designsystem).
pub const APPROVAL_DELTA_L: f64 = 0.08;
/// Highlighter opacity on light paper before the gate asks for another (plan, Designsystem).
pub const HIGHLIGHTER_ALPHA: f64 = 0.35;

/// Tokens that may take palette steps but never a lightness shift.
const NO_SHIFT: [&str; 1] = ["paper"];

/// The rows of the contrast gate (plan, Designsystem; ux-design §8.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Row {
    Text,
    OnFill,
    Graphic,
    Ink,
    Band,
    Rule,
    Edge,
    Syntax,
    Paper,
    Cvd,
}

impl Row {
    pub const ALL: [Row; 10] = [
        Row::Text,
        Row::OnFill,
        Row::Graphic,
        Row::Ink,
        Row::Band,
        Row::Rule,
        Row::Edge,
        Row::Syntax,
        Row::Paper,
        Row::Cvd,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Row::Text => "text",
            Row::OnFill => "on-fill",
            Row::Graphic => "graphic",
            Row::Ink => "ink",
            Row::Band => "band",
            Row::Rule => "rule",
            Row::Edge => "edge",
            Row::Syntax => "syntax",
            Row::Paper => "paper",
            Row::Cvd => "cvd",
        }
    }

    pub fn rule(self) -> &'static str {
        match self {
            Row::Text => {
                "Text, muted text, links, accent as text (on bg, surface, raised, accent-soft, selection, banners, paper)"
            }
            Row::OnFill => "Text on accent (also hover and pressed) and on danger",
            Row::Graphic => {
                "Borders, focus, status icons, lasso, uncertainty marks, axes against their backgrounds and paper"
            }
            Row::Ink => {
                "Each of the 7 inks and legacy teal on the paper, on #ffffff (light) and on every highlighter band or tint"
            }
            Row::Band => "Highlighter band or tint against the paper (and #ffffff)",
            Row::Rule => {
                "Grid rules against paper: minor 1.15-1.35, major 1.4-1.8, margin 1.4-2.0, dots 1.5-2.0"
            }
            Row::Edge => "Paper edge against the desk",
            Row::Syntax => "Syntax colours on the code background",
            Row::Paper => "Theme paper luminance: light Y >= 0.76, dark Y <= 0.035",
            Row::Cvd => {
                "Default pens (ink, blue, red, yellow marker) pairwise, with normal vision and under protanopia, deuteranopia, tritanopia"
            }
        }
    }

    pub fn threshold(self) -> &'static str {
        match self {
            Row::Text | Row::OnFill | Row::Ink | Row::Syntax => ">= 4.5:1",
            Row::Graphic => ">= 3:1",
            Row::Band => ">= 1.3:1",
            Row::Rule => "<= 2.0:1",
            Row::Edge => ">= 1.5:1",
            Row::Paper => "Y >= 0.76 / <= 0.035",
            Row::Cvd => "ΔE >= 8",
        }
    }
}

/// A resolved token value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Rgb(Rgb8),
    Rgba(Rgb8, f64),
    Css(String),
}

/// One evaluated gate check.
#[derive(Clone, Debug)]
pub struct CheckOut {
    pub row: Row,
    pub fg: String,
    pub bg: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub pass: bool,
    /// The pair cannot pass together with a stricter row; see themes/gate.toml.
    pub waived: bool,
}

impl CheckOut {
    /// Distance to the nearest bound, relative to it; negative when failing.
    pub fn margin(&self) -> f64 {
        let below = if self.min > 0.0 {
            (self.value - self.min) / self.min
        } else {
            f64::INFINITY
        };
        let above = if self.max.is_finite() {
            (self.max - self.value) / self.max
        } else {
            f64::INFINITY
        };
        below.min(above)
    }

    /// The pair in words, for reports.
    pub fn pair(&self) -> String {
        match self.row {
            Row::Paper => "paper luminance Y".to_owned(),
            Row::Cvd => format!("{} with {}", self.fg, self.bg),
            _ => format!("{} on {}", self.fg, self.bg),
        }
    }
}

/// What the resolver changed, for the log, themes.json and the README.
#[derive(Clone, Debug)]
pub enum Change {
    /// A later palette step replaced the first one.
    Step {
        token: String,
        from: String,
        to: String,
    },
    /// A palette colour moved in OKLCH lightness.
    Lightness {
        token: String,
        slot: String,
        from: Rgb8,
        to: Rgb8,
        delta_l: f64,
    },
    /// A derived tint got a smaller share.
    Softened { token: String, from: f64, to: f64 },
    /// A highlighter on light paper got another opacity.
    Alpha {
        highlighter: String,
        from: f64,
        to: f64,
    },
    /// A highlighter tint on dark paper moved in lightness for this theme's paper.
    Tint {
        highlighter: String,
        from: Rgb8,
        to: Rgb8,
        delta_l: f64,
    },
}

/// A highlighter as the canvas draws it in this variant.
#[derive(Clone, Debug)]
pub struct HighlighterOut {
    pub id: String,
    pub colour: Rgb8,
    pub alpha: f64,
    /// The band as it appears on the paper, and on #ffffff for light paper.
    pub bands: Vec<(String, Rgb8)>,
}

/// The resolved variant.
#[derive(Clone, Debug)]
pub struct VariantOut {
    pub id: String,
    pub family: String,
    pub tone: Tone,
    pub name_de: String,
    pub name_en: String,
    pub values: Vec<(String, Value)>,
    pub highlighters: Vec<HighlighterOut>,
    pub changes: Vec<Change>,
    pub checks: Vec<CheckOut>,
    pub adjusted: bool,
    pub band_relaxed: bool,
}

impl VariantOut {
    #[cfg(test)]
    pub fn value(&self, token: &str) -> Option<&Value> {
        self.values.iter().find(|(n, _)| n == token).map(|(_, v)| v)
    }

    /// Lightness moves above `limit` on theme colours (`tints` adds highlighter tints).
    pub fn moves_above(&self, limit: f64, tints: bool) -> Vec<(String, f64)> {
        self.changes
            .iter()
            .filter_map(|c| match c {
                Change::Lightness { token, delta_l, .. } if *delta_l > limit => {
                    Some((token.clone(), *delta_l))
                }
                Change::Tint {
                    highlighter,
                    delta_l,
                    ..
                } if tints && *delta_l > limit => Some((format!("hl-{highlighter}"), *delta_l)),
                _ => None,
            })
            .collect()
    }
}

// ---- checks -------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Test {
    Contrast {
        fg: String,
        bg: String,
        min: f64,
        max: f64,
    },
    PaperLuminance,
}

#[derive(Clone, Debug)]
struct Check {
    row: Row,
    test: Test,
    /// The token whose source the resolver repairs when this check fails.
    subject: Option<String>,
}

#[derive(Clone, Copy)]
enum Subject<'a> {
    Fg,
    Bg,
    Token(&'a str),
    None,
}

fn core_checks() -> Vec<Check> {
    let mut out = Vec::new();
    let mut add =
        |row: Row, fgs: &[&str], bgs: &[&str], min: f64, max: f64, subject: Subject<'_>| {
            for fg in fgs {
                for bg in bgs {
                    let subject = match subject {
                        Subject::Fg => Some((*fg).to_owned()),
                        Subject::Bg => Some((*bg).to_owned()),
                        Subject::Token(t) => Some(t.to_owned()),
                        Subject::None => None,
                    };
                    out.push(Check {
                        row,
                        test: Test::Contrast {
                            fg: (*fg).to_owned(),
                            bg: (*bg).to_owned(),
                            min,
                            max,
                        },
                        subject,
                    });
                }
            }
        };
    let inf = f64::INFINITY;
    let text_on = ["bg", "surface", "surface-raised", "accent-soft"];
    add(
        Row::Text,
        &["text", "text-muted", "link", "accent"],
        &text_on,
        4.5,
        inf,
        Subject::Fg,
    );
    add(
        Row::Text,
        &["text"],
        &["danger-soft", "warning-soft"],
        4.5,
        inf,
        Subject::None,
    );
    add(
        Row::Text,
        &["text", "pv-text"],
        &["selection"],
        4.5,
        inf,
        Subject::Bg,
    );
    add(
        Row::Text,
        &["pv-text", "pv-muted", "pv-link"],
        &["pv-paper"],
        4.5,
        inf,
        Subject::Fg,
    );
    add(
        Row::Text,
        &["pv-text"],
        &["search-hit"],
        4.5,
        inf,
        Subject::None,
    );
    add(
        Row::OnFill,
        &["text-on-accent"],
        &["accent", "accent-hover", "accent-pressed"],
        4.5,
        inf,
        Subject::Token("accent"),
    );
    add(
        Row::OnFill,
        &["text-on-danger"],
        &["danger"],
        4.5,
        inf,
        Subject::Bg,
    );
    add(
        Row::Graphic,
        &["border-strong"],
        &["bg", "surface", "surface-raised"],
        3.0,
        inf,
        Subject::Fg,
    );
    add(
        Row::Graphic,
        &["focus"],
        &["bg", "surface", "surface-raised", "desk", "paper"],
        3.0,
        inf,
        Subject::Fg,
    );
    add(
        Row::Graphic,
        &["danger", "warning", "success"],
        &["bg", "surface", "surface-raised"],
        3.0,
        inf,
        Subject::Fg,
    );
    add(
        Row::Graphic,
        &["danger"],
        &["danger-soft"],
        3.0,
        inf,
        Subject::Fg,
    );
    add(
        Row::Graphic,
        &["warning"],
        &["warning-soft"],
        3.0,
        inf,
        Subject::Fg,
    );
    let on_paper = [
        "lasso",
        "confidence-low",
        "confidence-bad",
        "block-outline",
        "dg-muted",
        "pv-rule",
    ];
    add(
        Row::Graphic,
        &on_paper,
        &["pv-paper"],
        3.0,
        inf,
        Subject::Fg,
    );
    add(
        Row::Rule,
        &["rule-minor"],
        &["paper"],
        1.15,
        1.35,
        Subject::None,
    );
    add(
        Row::Rule,
        &["rule-major"],
        &["paper"],
        1.4,
        1.8,
        Subject::None,
    );
    add(
        Row::Rule,
        &["rule-margin"],
        &["paper"],
        1.4,
        2.0,
        Subject::None,
    );
    add(
        Row::Rule,
        &["rule-dot"],
        &["paper"],
        1.5,
        2.0,
        Subject::None,
    );
    add(Row::Edge, &["paper-edge"], &["desk"], 1.5, inf, Subject::Fg);
    let syntax = [
        "syn-keyword",
        "syn-string",
        "syn-number",
        "syn-comment",
        "syn-function",
        "syn-type",
        "syn-operator",
    ];
    add(Row::Syntax, &syntax, &["pv-code-bg"], 4.5, inf, Subject::Fg);
    out.push(Check {
        row: Row::Paper,
        test: Test::PaperLuminance,
        subject: Some("paper".to_owned()),
    });
    out
}

/// Light papers need Y >= 0.76 and dark papers Y <= 0.035 (plan, Designsystem).
fn paper_bounds(tone: Tone) -> (f64, f64) {
    match tone {
        Tone::Light => (0.76, f64::INFINITY),
        Tone::Dark => (0.0, 0.035),
    }
}

// ---- evaluation ---------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Shift {
    dir: i8,
    steps: u32,
    colour: Rgb8,
}

#[derive(Clone, Copy, Debug, Default)]
struct Choice {
    step: usize,
    shift: Option<Shift>,
}

type Cache = HashMap<String, Value>;

struct Ctx<'a> {
    themes: &'a Themes,
    variant: &'a VariantDef,
    set: &'a BTreeMap<String, Rgb8>,
    tone: Tone,
    order: Vec<String>,
    specs: BTreeMap<String, Spec>,
    choice: BTreeMap<String, Choice>,
    soft: BTreeMap<String, f64>,
    toward_memo: RefCell<HashMap<(Rgb8, Rgb8, u64), Rgb8>>,
}

impl<'a> Ctx<'a> {
    fn new(
        themes: &'a Themes,
        family: &'a Family,
        variant: &'a VariantDef,
    ) -> Result<Self, String> {
        let set = &family.sets[&variant.set];
        let mut specs = BTreeMap::new();
        let mut order = Vec::new();
        for def in &themes.tokens {
            let spec = match variant
                .tokens
                .get(&def.name)
                .or_else(|| family.tokens.get(&def.name))
            {
                Some(s) => s.clone(),
                None => default_spec(def, variant.tone)?
                    .ok_or_else(|| format!("{}: token {} has no value", variant.id, def.name))?,
            };
            let fits = match (&spec, def.kind) {
                (Spec::Css(_), Kind::Css) | (Spec::Steps(_), Kind::Colour) => true,
                (Spec::Expr(Expr::Alpha { .. }), kind) => kind == Kind::Alpha,
                (Spec::Expr(_), Kind::Colour) => true,
                _ => false,
            };
            if !fits {
                return Err(format!(
                    "{}: token {} gets a value that does not fit its kind {:?}",
                    variant.id, def.name, def.kind
                ));
            }
            order.push(def.name.clone());
            specs.insert(def.name.clone(), spec);
        }
        Ok(Ctx {
            themes,
            variant,
            set,
            tone: variant.tone,
            order,
            specs,
            choice: BTreeMap::new(),
            soft: BTreeMap::new(),
            toward_memo: RefCell::new(HashMap::new()),
        })
    }

    fn name(&self, name: &str) -> Result<Rgb8, String> {
        let target = self.variant.slots.get(name).map_or(name, String::as_str);
        self.set.get(target).copied().ok_or_else(|| {
            format!(
                "{}: {name:?} is neither a colour of set {} nor a slot of the variant",
                self.variant.id, self.variant.set
            )
        })
    }

    fn steps(&self, token: &str) -> Option<&[String]> {
        match self.specs.get(token) {
            Some(Spec::Steps(names)) => Some(names),
            _ => None,
        }
    }

    /// `(t, min)` of a derived tint the resolver may soften.
    fn soft_spec(&self, token: &str) -> Option<(f64, f64)> {
        match self.specs.get(token) {
            Some(Spec::Expr(Expr::Mix {
                t, min: Some(min), ..
            })) => Some((*t, *min)),
            _ => None,
        }
    }

    /// Follows plain token references (`@x`) to the token that owns the colour.
    fn source(&self, token: &str) -> String {
        let mut current = token.to_owned();
        for _ in 0..32 {
            match self.specs.get(&current) {
                Some(Spec::Expr(Expr::Token(next))) => current = next.clone(),
                _ => break,
            }
        }
        current
    }

    fn toward(&self, a: Rgb8, b: Rgb8, ratio: f64) -> Rgb8 {
        let key = (a, b, ratio.to_bits());
        if let Some(c) = self.toward_memo.borrow().get(&key) {
            return *c;
        }
        let mut found = b;
        for k in 1..=1000 {
            let c = mix(a, b, f64::from(k) / 1000.0);
            if contrast(c, a) >= ratio {
                found = c;
                break;
            }
        }
        self.toward_memo.borrow_mut().insert(key, found);
        found
    }

    fn expr(&self, e: &Expr, cache: &mut Cache, stack: &mut Vec<String>) -> Result<Rgb8, String> {
        Ok(match e {
            Expr::Name(n) => self.name(n)?,
            Expr::Token(t) => match self.value(t, cache, stack)? {
                Value::Rgb(c) => c,
                _ => return Err(format!("{}: @{t} is not an opaque colour", self.variant.id)),
            },
            Expr::Neutral(c) => *c,
            Expr::Mix { a, b, t, .. } => {
                mix(self.expr(a, cache, stack)?, self.expr(b, cache, stack)?, *t)
            }
            Expr::Toward { a, b, ratio } => {
                let (a, b) = (self.expr(a, cache, stack)?, self.expr(b, cache, stack)?);
                self.toward(a, b, *ratio)
            }
            Expr::Alpha { .. } => {
                return Err(format!(
                    "{}: alpha() only works as a whole token value",
                    self.variant.id
                ));
            }
            Expr::Ink(id) => self
                .themes
                .house
                .ink(self.tone, id)
                .ok_or_else(|| format!("{}: unknown ink {id}", self.variant.id))?,
            Expr::Highlighter(id) => self
                .themes
                .house
                .highlighter(self.tone, id)
                .ok_or_else(|| format!("{}: unknown highlighter {id}", self.variant.id))?,
            Expr::Swatch(id) => self
                .themes
                .house
                .highlighter(Tone::Light, id)
                .ok_or_else(|| format!("{}: unknown highlighter {id}", self.variant.id))?,
        })
    }

    fn value(
        &self,
        token: &str,
        cache: &mut Cache,
        stack: &mut Vec<String>,
    ) -> Result<Value, String> {
        if let Some(v) = cache.get(token) {
            return Ok(v.clone());
        }
        if stack.iter().any(|t| t == token) {
            return Err(format!(
                "{}: token cycle {} -> {token}",
                self.variant.id,
                stack.join(" -> ")
            ));
        }
        let spec = self
            .specs
            .get(token)
            .ok_or_else(|| format!("{}: unknown token @{token}", self.variant.id))?;
        stack.push(token.to_owned());
        let choice = self.choice.get(token).copied().unwrap_or_default();
        let value = match (choice.shift, spec) {
            (Some(shift), _) => Ok(Value::Rgb(shift.colour)),
            (None, Spec::Steps(names)) => self.name(&names[choice.step]).map(Value::Rgb),
            (None, Spec::Css(css)) => Ok(Value::Css(css.clone())),
            (None, Spec::Expr(Expr::Alpha { a, alpha })) => {
                self.expr(a, cache, stack).map(|c| Value::Rgba(c, *alpha))
            }
            (
                None,
                Spec::Expr(Expr::Mix {
                    a,
                    b,
                    t,
                    min: Some(_),
                }),
            ) => {
                let t = self.soft.get(token).copied().unwrap_or(*t);
                Ok(Value::Rgb(mix(
                    self.expr(a, cache, stack)?,
                    self.expr(b, cache, stack)?,
                    t,
                )))
            }
            (None, Spec::Expr(e)) => self.expr(e, cache, stack).map(Value::Rgb),
        };
        stack.pop();
        let value = value?;
        cache.insert(token.to_owned(), value.clone());
        Ok(value)
    }

    fn rgb(&self, token: &str, cache: &mut Cache) -> Result<Rgb8, String> {
        match self.value(token, cache, &mut Vec::new())? {
            Value::Rgb(c) => Ok(c),
            _ => Err(format!(
                "{}: {token} is not an opaque colour",
                self.variant.id
            )),
        }
    }

    /// `(value, pass)` of a check with the current choices.
    fn measure(&self, check: &Check, cache: &mut Cache) -> Result<(f64, bool), String> {
        Ok(match &check.test {
            Test::Contrast { fg, bg, min, max } => {
                let value = contrast(self.rgb(fg, cache)?, self.rgb(bg, cache)?);
                (value, value >= *min && value <= *max)
            }
            Test::PaperLuminance => {
                let y = relative_luminance(self.rgb("paper", cache)?);
                let (lo, hi) = paper_bounds(self.tone);
                (y, (lo..=hi).contains(&y))
            }
        })
    }

    fn passes_all(&self, checks: &[&Check]) -> Result<bool, String> {
        let mut cache = Cache::new();
        for check in checks {
            if !self.measure(check, &mut cache)?.1 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // ---- repairs --------------------------------------------------------------------------------

    /// Next palette step, else the smallest lightness move of any step, for token `s`.
    fn repair(&mut self, s: &str, checks: &[Check]) -> Result<bool, String> {
        let Some(names) = self.steps(s).map(<[String]>::to_vec) else {
            return Ok(false);
        };
        let owned: Vec<&Check> = checks
            .iter()
            .filter(|c| c.subject.as_deref().is_some_and(|x| self.source(x) == s))
            .collect();
        let current = self.choice.get(s).copied().unwrap_or_default();
        if current.shift.is_none() {
            for step in current.step..names.len() {
                self.choice
                    .insert(s.to_owned(), Choice { step, shift: None });
                if self.passes_all(&owned)? {
                    return Ok(true);
                }
            }
            if NO_SHIFT.contains(&s) {
                self.choice.insert(s.to_owned(), current);
                return Ok(false);
            }
        }
        let mut best: Option<(f64, usize, Shift)> = None;
        let candidates: Vec<usize> = if current.shift.is_some() {
            vec![current.step]
        } else {
            (0..names.len()).collect()
        };
        for step in candidates {
            let base = self.name(&names[step])?;
            let l0 = lightness(base);
            let dirs: Vec<i8> = match current.shift {
                Some(shift) => vec![shift.dir],
                None => vec![1, -1],
            };
            for dir in dirs {
                let first = current.shift.map_or(1, |shift| shift.steps + 1);
                for k in first..=MAX_SHIFT_STEPS {
                    let colour =
                        with_lightness(base, l0 + f64::from(dir) * f64::from(k) * SHIFT_STEP);
                    self.choice.insert(
                        s.to_owned(),
                        Choice {
                            step,
                            shift: Some(Shift {
                                dir,
                                steps: k,
                                colour,
                            }),
                        },
                    );
                    if self.passes_all(&owned)? {
                        let dl = (lightness(colour) - l0).abs();
                        if best.is_none_or(|(b, _, _)| dl < b - 1e-12) {
                            best = Some((
                                dl,
                                step,
                                Shift {
                                    dir,
                                    steps: k,
                                    colour,
                                },
                            ));
                        }
                        break;
                    }
                }
            }
        }
        match best {
            Some((_, step, shift)) => {
                self.choice.insert(
                    s.to_owned(),
                    Choice {
                        step,
                        shift: Some(shift),
                    },
                );
                Ok(true)
            }
            None => {
                self.choice.insert(s.to_owned(), current);
                Ok(false)
            }
        }
    }

    /// Lowers the share of a derived tint by 0.01 if it may go lower.
    fn soften(&mut self, token: &str) -> bool {
        let Some((t, min)) = self.soft_spec(token) else {
            return false;
        };
        let current = self.soft.get(token).copied().unwrap_or(t);
        if current <= min + 1e-9 {
            return false;
        }
        let next = ((current - 0.01) * 100.0).round() / 100.0;
        self.soft.insert(token.to_owned(), next.max(min));
        true
    }

    /// Repeats repairs until every core check passes. Moves are monotone, so this terminates.
    fn settle(&mut self, checks: &[Check]) -> Result<(), String> {
        for _ in 0..2000 {
            let mut cache = Cache::new();
            let mut failing = Vec::new();
            for (i, check) in checks.iter().enumerate() {
                if !self.measure(check, &mut cache)?.1 {
                    failing.push(i);
                }
            }
            if failing.is_empty() {
                return Ok(());
            }
            // Step 1 first, for every failing pair: soften derived tints before any palette colour
            // moves, so a shift is only as large as the softest allowed tint requires.
            let mut progressed = false;
            let mut tints: Vec<&str> = Vec::new();
            for &i in &failing {
                if let Test::Contrast { bg, .. } = &checks[i].test
                    && !tints.contains(&bg.as_str())
                {
                    tints.push(bg);
                }
            }
            for bg in tints {
                progressed |= self.soften(bg);
            }
            if progressed {
                continue;
            }
            for i in failing {
                let check = &checks[i];
                if self.measure(check, &mut Cache::new())?.1 {
                    continue;
                }
                if let Some(subject) = &check.subject {
                    let s = self.source(subject);
                    if self.repair(&s, checks)? {
                        progressed = true;
                    }
                }
            }
            if !progressed {
                let mut cache = Cache::new();
                let mut lines = Vec::new();
                for check in checks {
                    let (value, pass) = self.measure(check, &mut cache)?;
                    if !pass {
                        lines.push(describe(check, value));
                    }
                }
                return Err(format!(
                    "{}: the gate fails and no palette step or lightness move fixes it:\n  {}",
                    self.variant.id,
                    lines.join("\n  ")
                ));
            }
        }
        Err(format!("{}: the resolver did not settle", self.variant.id))
    }

    fn changes(&self) -> Result<Vec<Change>, String> {
        let mut out = Vec::new();
        for token in &self.order {
            if let (Some(choice), Some(names)) = (self.choice.get(token), self.steps(token)) {
                if choice.step > 0 {
                    out.push(Change::Step {
                        token: token.clone(),
                        from: names[0].clone(),
                        to: names[choice.step].clone(),
                    });
                }
                if let Some(shift) = choice.shift {
                    let from = self.name(&names[choice.step])?;
                    out.push(Change::Lightness {
                        token: token.clone(),
                        slot: names[choice.step].clone(),
                        from,
                        to: shift.colour,
                        delta_l: (lightness(shift.colour) - lightness(from)).abs(),
                    });
                }
            }
            if let (Some(to), Some((from, _))) = (self.soft.get(token), self.soft_spec(token))
                && (to - from).abs() > 1e-9
            {
                out.push(Change::Softened {
                    token: token.clone(),
                    from,
                    to: *to,
                });
            }
        }
        Ok(out)
    }
}

fn describe(check: &Check, value: f64) -> String {
    match &check.test {
        Test::Contrast { fg, bg, min, max } if max.is_finite() => {
            format!(
                "[{}] {fg} on {bg}: {value:.2}:1, needs {min}..{max}",
                check.row.id()
            )
        }
        Test::Contrast { fg, bg, min, .. } => format!(
            "[{}] {fg} on {bg}: {value:.2}:1, needs >= {min}",
            check.row.id()
        ),
        Test::PaperLuminance => format!("[paper] paper luminance Y {value:.4} is out of bounds"),
    }
}

// ---- inks and highlighters ----------------------------------------------------------------------

const BAND_MIN: f64 = 1.3;
const INK_MIN: f64 = 4.5;
const CVD_MIN: f64 = 8.0;
const GRAPHIC_MIN: f64 = 3.0;

/// Highlighter opacity on light paper: the smallest alpha from 0.35 up that gives every band
/// 1.3:1 while every ink keeps 4.5:1 on it; if no alpha does both, the largest alpha that keeps the
/// inks (the band row is then relaxed and needs a decision in gate.toml).
fn light_alpha(papers: &[Rgb8], base: Rgb8, inks: &[Rgb8]) -> Option<(f64, bool)> {
    let inks_ok = |a: f64| {
        papers.iter().all(|p| {
            inks.iter()
                .all(|i| contrast(*i, multiply(*p, base, a)) >= INK_MIN)
        })
    };
    let band_ok = |a: f64| {
        papers
            .iter()
            .all(|p| contrast(multiply(*p, base, a), *p) >= BAND_MIN)
    };
    for k in 35..=95 {
        let a = f64::from(k) / 100.0;
        if !inks_ok(a) {
            break;
        }
        if band_ok(a) {
            return Some((a, false));
        }
    }
    (5..=95)
        .rev()
        .map(|k| f64::from(k) / 100.0)
        .find(|a| inks_ok(*a))
        .map(|a| (a, true))
}

/// Highlighter tint on dark paper: unchanged if it passes, otherwise the smallest lightness move
/// (either way) that gives 1.3:1 against the paper with every ink at 4.5:1 on the tint.
fn dark_tint(paper: Rgb8, tint: Rgb8, inks: &[Rgb8]) -> Option<Rgb8> {
    let ok =
        |t: Rgb8| contrast(t, paper) >= BAND_MIN && inks.iter().all(|i| contrast(*i, t) >= INK_MIN);
    if ok(tint) {
        return Some(tint);
    }
    let l0 = lightness(tint);
    let mut best: Option<(f64, Rgb8)> = None;
    for dir in [1.0, -1.0] {
        for k in 1..=MAX_SHIFT_STEPS {
            let t = with_lightness(tint, l0 + dir * f64::from(k) * SHIFT_STEP);
            if ok(t) {
                let dl = (lightness(t) - l0).abs();
                if best.is_none_or(|(b, _)| dl < b) {
                    best = Some((dl, t));
                }
                break;
            }
        }
    }
    best.map(|(_, t)| t)
}

/// A check with a lower bound only.
fn at_least(row: Row, fg: String, bg: String, value: f64, min: f64) -> CheckOut {
    CheckOut {
        row,
        fg,
        bg,
        value,
        min,
        max: f64::INFINITY,
        pass: value >= min,
        waived: false,
    }
}

struct InkResult {
    highlighters: Vec<HighlighterOut>,
    changes: Vec<Change>,
    checks: Vec<CheckOut>,
    relaxed: bool,
}

fn ink_stage(ctx: &mut Ctx<'_>) -> Result<InkResult, String> {
    let mut cache = Cache::new();
    let paper = ctx.rgb("paper", &mut cache)?;
    let mut inks = Vec::new();
    for (id, _) in INKS {
        inks.push((
            format!("ink-{id}"),
            ctx.rgb(&format!("ink-{id}"), &mut cache)?,
        ));
    }
    let ink_colours: Vec<Rgb8> = inks.iter().map(|(_, c)| *c).collect();
    let papers: Vec<(String, Rgb8)> = match ctx.tone {
        Tone::Light => vec![
            ("paper".to_owned(), paper),
            ("#ffffff".to_owned(), Rgb8::WHITE),
        ],
        Tone::Dark => vec![("paper".to_owned(), paper)],
    };
    let mut result = InkResult {
        highlighters: Vec::new(),
        changes: Vec::new(),
        checks: Vec::new(),
        relaxed: false,
    };
    for (label, p) in &papers {
        for (name, ink) in &inks {
            result.checks.push(at_least(
                Row::Ink,
                name.clone(),
                label.clone(),
                contrast(*ink, *p),
                INK_MIN,
            ));
        }
    }
    for (id, _) in HIGHLIGHTERS {
        let token = format!("hl-{id}");
        let colour = ctx.rgb(&token, &mut Cache::new())?;
        match ctx.tone {
            Tone::Light => {
                let surfaces: Vec<Rgb8> = papers.iter().map(|(_, p)| *p).collect();
                let (alpha, relaxed) =
                    light_alpha(&surfaces, colour, &ink_colours).ok_or_else(|| {
                        format!(
                            "{}: no opacity of the {id} highlighter keeps every ink at 4.5:1",
                            ctx.variant.id
                        )
                    })?;
                result.relaxed |= relaxed;
                if (alpha - HIGHLIGHTER_ALPHA).abs() > 1e-9 {
                    result.changes.push(Change::Alpha {
                        highlighter: id.to_owned(),
                        from: HIGHLIGHTER_ALPHA,
                        to: alpha,
                    });
                }
                let mut bands = Vec::new();
                for (label, p) in &papers {
                    let band = multiply(*p, colour, alpha);
                    let bg = format!("{token} band on {label}");
                    result.checks.push(CheckOut {
                        waived: relaxed,
                        ..at_least(
                            Row::Band,
                            format!("{token} band"),
                            label.clone(),
                            contrast(band, *p),
                            BAND_MIN,
                        )
                    });
                    for (name, ink) in &inks {
                        result.checks.push(at_least(
                            Row::Ink,
                            name.clone(),
                            bg.clone(),
                            contrast(*ink, band),
                            INK_MIN,
                        ));
                    }
                    bands.push((label.clone(), band));
                }
                result.highlighters.push(HighlighterOut {
                    id: id.to_owned(),
                    colour,
                    alpha,
                    bands,
                });
            }
            Tone::Dark => {
                let tint = dark_tint(paper, colour, &ink_colours).ok_or_else(|| {
                    format!(
                        "{}: no lightness of the {id} highlighter tint passes on this paper",
                        ctx.variant.id
                    )
                })?;
                if tint != colour {
                    ctx.choice.insert(
                        token.clone(),
                        Choice {
                            step: 0,
                            shift: Some(Shift {
                                dir: 0,
                                steps: 0,
                                colour: tint,
                            }),
                        },
                    );
                    result.changes.push(Change::Tint {
                        highlighter: id.to_owned(),
                        from: colour,
                        to: tint,
                        delta_l: (lightness(tint) - lightness(colour)).abs(),
                    });
                }
                result.checks.push(at_least(
                    Row::Band,
                    format!("{token} tint"),
                    "paper".to_owned(),
                    contrast(tint, paper),
                    BAND_MIN,
                ));
                for (name, ink) in &inks {
                    result.checks.push(at_least(
                        Row::Ink,
                        name.clone(),
                        format!("{token} tint"),
                        contrast(*ink, tint),
                        INK_MIN,
                    ));
                }
                result.highlighters.push(HighlighterOut {
                    id: id.to_owned(),
                    colour: tint,
                    alpha: 1.0,
                    bands: vec![("paper".to_owned(), tint)],
                });
            }
        }
    }
    // Swatches (owner decision E8): the bright base colour in pickers, a non-text graphic. It
    // needs 3:1 against the surface it sits on, or its border-strong ring does (PenEditor and the
    // settings rows draw every dot with that ring).
    for bg in ["surface", "surface-raised"] {
        let surface = ctx.rgb(bg, &mut cache)?;
        let ring = contrast(ctx.rgb("border-strong", &mut cache)?, surface);
        for (id, _) in HIGHLIGHTERS {
            let token = format!("hl-{id}-swatch");
            let own = contrast(ctx.rgb(&token, &mut cache)?, surface);
            let (fg, value) = if own >= GRAPHIC_MIN {
                (token, own)
            } else {
                (format!("{token} (border-strong ring)"), ring)
            };
            result.checks.push(at_least(
                Row::Graphic,
                fg,
                bg.to_owned(),
                value,
                GRAPHIC_MIN,
            ));
        }
    }
    // Default pens: Füller (ink), Marker (yellow), Blau, Rot (ux-design, decisions at a glance).
    let yellow = result
        .highlighters
        .iter()
        .find(|h| h.id == "yellow")
        .map(|h| h.bands[0].1)
        .ok_or("no yellow highlighter")?;
    let presets = [
        ("ink-ink", ctx.rgb("ink-ink", &mut cache)?),
        ("ink-blue", ctx.rgb("ink-blue", &mut cache)?),
        ("ink-red", ctx.rgb("ink-red", &mut cache)?),
        ("hl-yellow band", yellow),
    ];
    for vision in Vision::ALL {
        let mut worst: Option<(f64, String)> = None;
        for i in 0..presets.len() {
            for j in i + 1..presets.len() {
                let d = delta_e(presets[i].1, presets[j].1, vision);
                if worst.as_ref().is_none_or(|(w, _)| d < *w) {
                    worst = Some((d, format!("{} / {}", presets[i].0, presets[j].0)));
                }
            }
        }
        if let Some((d, pair)) = worst {
            result.checks.push(at_least(
                Row::Cvd,
                pair,
                vision.name().to_owned(),
                d,
                CVD_MIN,
            ));
        }
    }
    Ok(result)
}

/// Resolves a variant and runs every gate row on it.
pub fn resolve(
    themes: &Themes,
    family: &Family,
    variant: &VariantDef,
) -> Result<VariantOut, String> {
    let mut ctx = Ctx::new(themes, family, variant)?;
    let checks = core_checks();
    ctx.settle(&checks)?;
    let mut changes = ctx.changes()?;
    let ink = ink_stage(&mut ctx)?;
    changes.extend(ink.changes);

    let mut out_checks = Vec::new();
    let mut cache = Cache::new();
    for check in &checks {
        let (value, pass) = ctx.measure(check, &mut cache)?;
        let (fg, bg, min, max) = match &check.test {
            Test::Contrast { fg, bg, min, max } => (fg.clone(), bg.clone(), *min, *max),
            Test::PaperLuminance => {
                let (lo, hi) = paper_bounds(ctx.tone);
                ("paper".to_owned(), "Y".to_owned(), lo, hi)
            }
        };
        out_checks.push(CheckOut {
            row: check.row,
            fg,
            bg,
            value,
            min,
            max,
            pass,
            waived: false,
        });
    }
    out_checks.extend(ink.checks);

    let mut values = Vec::new();
    for token in &ctx.order {
        values.push((
            token.clone(),
            ctx.value(token, &mut cache, &mut Vec::new())?,
        ));
    }
    let adjusted = changes
        .iter()
        .any(|c| matches!(c, Change::Lightness { delta_l, .. } if *delta_l > ADJUSTED_DELTA_L));
    Ok(VariantOut {
        id: variant.id.clone(),
        family: family.id.clone(),
        tone: variant.tone,
        name_de: variant.name_de.clone(),
        name_en: variant.name_en.clone(),
        values,
        highlighters: ink.highlighters,
        changes,
        checks: out_checks,
        adjusted,
        band_relaxed: ink.relaxed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(hex: &str) -> Rgb8 {
        Rgb8::parse(hex).unwrap()
    }

    #[test]
    fn light_alpha_reaches_the_band_on_white_paper_and_relaxes_on_darker_paper() {
        let inks: Vec<Rgb8> = [
            "#1b1f2a", "#1d4fb8", "#b3261e", "#146c3c", "#9c4a00", "#6a35a8", "#0b6670", "#5b6270",
        ]
        .map(c)
        .to_vec();
        // House paper: the yellow band needs a stronger alpha than 0.35, and gets one.
        let (alpha, relaxed) =
            light_alpha(&[c("#fffdf8"), Rgb8::WHITE], c("#ffd83d"), &inks).unwrap();
        assert!(!relaxed && alpha > HIGHLIGHTER_ALPHA);
        assert!(contrast(multiply(c("#fffdf8"), c("#ffd83d"), alpha), c("#fffdf8")) >= BAND_MIN);
        // A paper at Y 0.82 cannot hold a 1.3:1 band with the grey ink at 4.5:1.
        let (alpha, relaxed) =
            light_alpha(&[c("#f2ecbc"), Rgb8::WHITE], c("#ff8fc6"), &inks).unwrap();
        assert!(relaxed);
        assert!(
            inks.iter()
                .all(|i| contrast(*i, multiply(c("#f2ecbc"), c("#ff8fc6"), alpha)) >= INK_MIN)
        );
    }

    #[test]
    fn dark_tint_keeps_passing_tints_and_moves_failing_ones() {
        let inks: Vec<Rgb8> = [
            "#ebe9e4", "#8fb5ff", "#ff958c", "#7ed79c", "#f2ab63", "#c9a9ff", "#6fd3da", "#a9afb9",
        ]
        .map(c)
        .to_vec();
        assert_eq!(
            dark_tint(c("#1f2125"), c("#494003"), &inks),
            Some(c("#494003"))
        );
        let moved = dark_tint(c("#2e3440"), c("#494003"), &inks).unwrap();
        assert_ne!(moved, c("#494003"));
        assert!(contrast(moved, c("#2e3440")) >= BAND_MIN);
        assert!(inks.iter().all(|i| contrast(*i, moved) >= INK_MIN));
    }

    #[test]
    fn rows_have_ids_and_thresholds() {
        let ids: std::collections::BTreeSet<&str> = Row::ALL.iter().map(|r| r.id()).collect();
        assert_eq!(ids.len(), Row::ALL.len());
        assert!(
            Row::ALL
                .iter()
                .all(|r| !r.rule().is_empty() && !r.threshold().is_empty())
        );
        assert_eq!(
            core_checks()
                .iter()
                .filter(|c| c.row == Row::Syntax)
                .count(),
            7
        );
    }
}
