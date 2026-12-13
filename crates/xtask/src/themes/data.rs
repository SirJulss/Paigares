//! Loads the theme data under `themes/`:
//! - `index.toml`: the families in picker order and the default variants;
//! - `tokens.toml`: the semantic token registry (layer 3);
//! - `<family>/palette.toml`: upstream colours with source and licence (layer 1);
//! - `slots/<family>.toml`: roles and token map per variant (layer 2 to 3);
//! - `gate.toml`: decisions the gate needs from people.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::colour::Rgb8;
use super::expr::{self, Expr};

/// Ink ids of stroke format v1 (architecture §4.3), in id order. Id 6 (teal) is import-only.
pub const INKS: [(&str, u8); 8] = [
    ("ink", 0),
    ("blue", 1),
    ("red", 2),
    ("green", 3),
    ("orange", 4),
    ("violet", 5),
    ("teal", 6),
    ("grey", 7),
];

/// Highlighter ids of stroke format v1, in id order.
pub const HIGHLIGHTERS: [(&str, u8); 5] = [
    ("yellow", 16),
    ("green", 17),
    ("blue", 18),
    ("pink", 19),
    ("orange", 20),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tone {
    Light,
    Dark,
}

impl Tone {
    pub const BOTH: [Tone; 2] = [Tone::Light, Tone::Dark];

    pub fn name(self) -> &'static str {
        match self {
            Tone::Light => "light",
            Tone::Dark => "dark",
        }
    }

    fn parse(text: &str) -> Result<Tone, String> {
        match text {
            "light" => Ok(Tone::Light),
            "dark" => Ok(Tone::Dark),
            other => Err(format!("tone must be \"light\" or \"dark\", not {other:?}")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Colour,
    Alpha,
    Css,
}

/// One semantic token from `tokens.toml`.
#[derive(Clone, Debug)]
pub struct TokenDef {
    pub name: String,
    pub group: String,
    pub kind: Kind,
    pub paper: bool,
    default: Option<String>,
    light: Option<String>,
    dark: Option<String>,
}

impl TokenDef {
    /// The registry default for a tone: `light` / `dark` before `default`.
    pub fn default_for(&self, tone: Tone) -> Option<&str> {
        let specific = match tone {
            Tone::Light => self.light.as_deref(),
            Tone::Dark => self.dark.as_deref(),
        };
        specific.or(self.default.as_deref())
    }
}

/// How a token gets its colour.
#[derive(Clone, Debug)]
pub enum Spec {
    /// Palette steps (one or more names); the resolver takes the first that passes the gate.
    Steps(Vec<String>),
    /// Any other expression.
    Expr(Expr),
    /// A CSS value passed through unchanged (kind = "css").
    Css(String),
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub url: String,
    pub sha256: String,
    pub purpose: String,
}

/// Provenance of a palette (layer 1).
#[derive(Clone, Debug)]
pub struct Source {
    pub name: String,
    pub licence: String,
    pub licence_file: Option<String>,
    pub repository: String,
    pub version: String,
    pub commit: Option<String>,
    pub origin: Option<String>,
    pub files: Vec<SourceFile>,
}

#[derive(Clone, Debug)]
pub struct VariantDef {
    pub id: String,
    pub set: String,
    pub tone: Tone,
    pub name_de: String,
    pub name_en: String,
    pub slots: BTreeMap<String, String>,
    pub tokens: BTreeMap<String, Spec>,
}

#[derive(Clone, Debug)]
pub struct Family {
    pub id: String,
    pub name: String,
    pub roles: String,
    pub source: Source,
    pub sets: BTreeMap<String, BTreeMap<String, Rgb8>>,
    pub tokens: BTreeMap<String, Spec>,
    pub variants: Vec<VariantDef>,
}

/// The house ink and highlighter sets, per paper tone, in id order.
#[derive(Clone, Debug)]
pub struct House {
    pub ink: BTreeMap<Tone, Vec<(String, Rgb8)>>,
    pub highlighter: BTreeMap<Tone, Vec<(String, Rgb8)>>,
}

impl House {
    pub fn ink(&self, tone: Tone, id: &str) -> Option<Rgb8> {
        self.ink[&tone]
            .iter()
            .find(|(n, _)| n == id)
            .map(|(_, c)| *c)
    }

    pub fn highlighter(&self, tone: Tone, id: &str) -> Option<Rgb8> {
        self.highlighter[&tone]
            .iter()
            .find(|(n, _)| n == id)
            .map(|(_, c)| *c)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Approved,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Approved => "approved",
        }
    }
}

/// A lightness shift above the approval limit, recorded in `gate.toml`.
#[derive(Clone, Debug)]
pub struct ShiftDecision {
    pub variant: String,
    pub token: String,
    pub delta_l: f64,
    pub status: Status,
    pub reason: String,
}

/// A light paper on which no highlighter band can reach 1.3:1 while every ink keeps 4.5:1 on it.
#[derive(Clone, Debug)]
pub struct BandDecision {
    pub variant: String,
    pub status: Status,
    pub reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct Decisions {
    pub shifts: Vec<ShiftDecision>,
    pub bands: Vec<BandDecision>,
}

#[derive(Clone, Debug)]
pub struct Themes {
    pub families: Vec<Family>,
    pub tokens: Vec<TokenDef>,
    pub house: House,
    pub decisions: Decisions,
    pub default_light: String,
    pub default_dark: String,
    /// Variants whose paper tokens serve a forced paper tone (data-paper="light" / "dark").
    pub paper_light: String,
    pub paper_dark: String,
}

impl Themes {
    pub fn token(&self, name: &str) -> Option<&TokenDef> {
        self.tokens.iter().find(|t| t.name == name)
    }
}

// ---- raw TOML shapes ----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct IndexFile {
    families: Vec<String>,
    default_light: String,
    default_dark: String,
    paper_light: String,
    paper_dark: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokensFile {
    schema: u32,
    token: BTreeMap<String, toml::Spanned<TokenEntry>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenEntry {
    group: String,
    kind: String,
    #[serde(default)]
    paper: bool,
    help: String,
    default: Option<String>,
    light: Option<String>,
    dark: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct SourceEntry {
    name: String,
    licence: String,
    licence_file: Option<String>,
    repository: String,
    version: String,
    commit: Option<String>,
    retrieved: Option<String>,
    origin: Option<String>,
    #[serde(default)]
    file: Vec<FileEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileEntry {
    url: String,
    sha256: String,
    #[serde(rename = "use")]
    purpose: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteFile {
    source: SourceEntry,
    set: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    ink: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    highlighter: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotFile {
    family: String,
    name: String,
    palette: String,
    roles: String,
    #[serde(default)]
    tokens: BTreeMap<String, toml::Value>,
    variant: Vec<VariantEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Names {
    de: String,
    en: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantEntry {
    id: String,
    set: String,
    tone: String,
    name: Names,
    #[serde(default)]
    slots: BTreeMap<String, String>,
    #[serde(default)]
    tokens: BTreeMap<String, toml::Value>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct GateFile {
    #[serde(default)]
    shift: Vec<ShiftEntry>,
    #[serde(default)]
    band: Vec<BandEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ShiftEntry {
    variant: String,
    token: String,
    delta_l: f64,
    status: String,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BandEntry {
    variant: String,
    status: String,
    reason: String,
}

// ---- loading ------------------------------------------------------------------------------------

fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn colour(text: &str, at: &str) -> Result<Rgb8, String> {
    Rgb8::parse(text).ok_or_else(|| format!("{at}: {text:?} is not a #rrggbb colour"))
}

fn status(text: &str, at: &str) -> Result<Status, String> {
    match text {
        "pending" => Ok(Status::Pending),
        "approved" => Ok(Status::Approved),
        other => Err(format!(
            "{at}: status must be \"pending\" or \"approved\", not {other:?}"
        )),
    }
}

/// Turns a TOML value from a slot file into a token spec.
fn spec(value: &toml::Value, kind: Kind, at: &str) -> Result<Spec, String> {
    match (value, kind) {
        (toml::Value::String(s), Kind::Css) => Ok(Spec::Css(s.clone())),
        (toml::Value::String(s), _) if expr::is_name(s) => Ok(Spec::Steps(vec![s.clone()])),
        (toml::Value::String(s), _) => expr::parse(s)
            .map(Spec::Expr)
            .map_err(|e| format!("{at}: {e}")),
        (toml::Value::Array(items), Kind::Colour) if !items.is_empty() => items
            .iter()
            .map(|v| match v.as_str() {
                Some(s) if expr::is_name(s) => Ok(s.to_owned()),
                _ => Err(format!(
                    "{at}: a list may only hold palette names, found {v}"
                )),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Spec::Steps),
        _ => Err(format!(
            "{at}: expected an expression or a list of palette names"
        )),
    }
}

/// Parses a registry default for `kind`.
pub fn default_spec(def: &TokenDef, tone: Tone) -> Result<Option<Spec>, String> {
    let at = format!("tokens.toml: {}", def.name);
    def.default_for(tone)
        .map(|text| spec(&toml::Value::String(text.to_owned()), def.kind, &at))
        .transpose()
}

fn load_tokens(path: &Path) -> Result<Vec<TokenDef>, String> {
    let file: TokensFile = read_toml(path)?;
    if file.schema != 1 {
        return Err(format!(
            "{}: unknown schema {}",
            path.display(),
            file.schema
        ));
    }
    let mut entries: Vec<(usize, String, TokenEntry)> = file
        .token
        .into_iter()
        .map(|(name, e)| (e.span().start, name, e.into_inner()))
        .collect();
    // Keep the order of the file: it is the order of themes.css and themes.json.
    entries.sort_by_key(|(at, _, _)| *at);
    entries
        .into_iter()
        .map(|(_, name, e)| {
            let kind = match e.kind.as_str() {
                "colour" => Kind::Colour,
                "alpha" => Kind::Alpha,
                "css" => Kind::Css,
                other => {
                    return Err(format!(
                        "{}: {name}: unknown kind {other:?}",
                        path.display()
                    ));
                }
            };
            if !expr::is_name(&name) || e.help.trim().is_empty() || e.group.trim().is_empty() {
                return Err(format!(
                    "{}: token {name:?} needs a plain name, a group and a help text",
                    path.display()
                ));
            }
            let def = TokenDef {
                name,
                group: e.group,
                kind,
                paper: e.paper,
                default: e.default,
                light: e.light,
                dark: e.dark,
            };
            for tone in Tone::BOTH {
                default_spec(&def, tone)?;
            }
            Ok(def)
        })
        .collect()
}

fn check_source(source: &Source, at: &str) -> Result<(), String> {
    if source.files.is_empty() && source.origin.is_none() {
        return Err(format!("{at}: [source] needs upstream files or an origin"));
    }
    for f in &source.files {
        let hex = f.sha256.len() == 64
            && f.sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
        if !f.url.starts_with("https://") || !hex || f.purpose.trim().is_empty() {
            return Err(format!(
                "{at}: source file {} needs an https URL, a lower-case SHA-256 and a use",
                f.url
            ));
        }
    }
    Ok(())
}

fn load_source(e: SourceEntry) -> Source {
    let _ = e.retrieved;
    Source {
        name: e.name,
        licence: e.licence,
        licence_file: e.licence_file,
        repository: e.repository,
        version: e.version,
        commit: e.commit,
        origin: e.origin,
        files: e
            .file
            .into_iter()
            .map(|f| SourceFile {
                url: f.url,
                sha256: f.sha256,
                purpose: f.purpose,
            })
            .collect(),
    }
}

fn colour_table(
    table: &BTreeMap<String, String>,
    at: &str,
) -> Result<BTreeMap<String, Rgb8>, String> {
    table
        .iter()
        .map(|(k, v)| Ok((k.clone(), colour(v, &format!("{at}.{k}"))?)))
        .collect()
}

fn ordered_set(
    table: Option<&BTreeMap<String, String>>,
    ids: &[(&str, u8)],
    at: &str,
) -> Result<Vec<(String, Rgb8)>, String> {
    let table = table.ok_or_else(|| format!("{at} is missing"))?;
    let want: BTreeSet<&str> = ids.iter().map(|(n, _)| *n).collect();
    let have: BTreeSet<&str> = table.keys().map(String::as_str).collect();
    if want != have {
        return Err(format!("{at} must hold exactly {want:?}, found {have:?}"));
    }
    ids.iter()
        .map(|(n, _)| Ok(((*n).to_owned(), colour(&table[*n], &format!("{at}.{n}"))?)))
        .collect()
}

fn load_family(
    dir: &Path,
    id: &str,
    tokens: &[TokenDef],
) -> Result<(Family, Option<House>), String> {
    let palette_path = dir.join(id).join("palette.toml");
    let palette: PaletteFile = read_toml(&palette_path)?;
    let at = palette_path.display().to_string();
    let sets = palette
        .set
        .iter()
        .map(|(name, table)| {
            Ok((
                name.clone(),
                colour_table(table, &format!("{at}: set.{name}"))?,
            ))
        })
        .collect::<Result<BTreeMap<_, _>, String>>()?;
    let source = load_source(palette.source);
    check_source(&source, &at)?;
    let house = if palette.ink.is_empty() && palette.highlighter.is_empty() {
        None
    } else {
        let mut ink = BTreeMap::new();
        let mut highlighter = BTreeMap::new();
        for tone in Tone::BOTH {
            ink.insert(
                tone,
                ordered_set(
                    palette.ink.get(tone.name()),
                    &INKS,
                    &format!("{at}: ink.{}", tone.name()),
                )?,
            );
            highlighter.insert(
                tone,
                ordered_set(
                    palette.highlighter.get(tone.name()),
                    &HIGHLIGHTERS,
                    &format!("{at}: highlighter.{}", tone.name()),
                )?,
            );
        }
        Some(House { ink, highlighter })
    };

    let slot_path = dir.join("slots").join(format!("{id}.toml"));
    let slots: SlotFile = read_toml(&slot_path)?;
    let at = slot_path.display().to_string();
    if slots.family != id || slots.palette != id {
        return Err(format!("{at}: family and palette must both be {id:?}"));
    }
    let kind_of = |name: &str, at: &str| -> Result<Kind, String> {
        tokens
            .iter()
            .find(|t| t.name == name)
            .map(|t| t.kind)
            .ok_or_else(|| format!("{at}: {name:?} is not a token of tokens.toml"))
    };
    let token_map = |table: &BTreeMap<String, toml::Value>,
                     at: &str|
     -> Result<BTreeMap<String, Spec>, String> {
        table
            .iter()
            .map(|(name, value)| {
                let kind = kind_of(name, at)?;
                Ok((name.clone(), spec(value, kind, &format!("{at}: {name}"))?))
            })
            .collect()
    };
    let family_tokens = token_map(&slots.tokens, &format!("{at}: [tokens]"))?;
    let mut variants = Vec::new();
    for v in slots.variant {
        let vat = format!("{at}: variant {}", v.id);
        let set = sets
            .get(&v.set)
            .ok_or_else(|| format!("{vat}: no set {:?} in {}", v.set, palette_path.display()))?;
        for (role, target) in &v.slots {
            if !set.contains_key(target) {
                return Err(format!(
                    "{vat}: slot {role} points to {target:?}, which is not in set {}",
                    v.set
                ));
            }
        }
        variants.push(VariantDef {
            tone: Tone::parse(&v.tone).map_err(|e| format!("{vat}: {e}"))?,
            tokens: token_map(&v.tokens, &vat)?,
            id: v.id,
            set: v.set,
            name_de: v.name.de,
            name_en: v.name.en,
            slots: v.slots,
        });
    }
    let family = Family {
        id: id.to_owned(),
        name: slots.name,
        roles: slots.roles,
        source,
        sets,
        tokens: family_tokens,
        variants,
    };
    Ok((family, house))
}

fn load_decisions(path: &Path) -> Result<Decisions, String> {
    let file: GateFile = if path.exists() {
        read_toml(path)?
    } else {
        GateFile::default()
    };
    let at = path.display().to_string();
    Ok(Decisions {
        shifts: file
            .shift
            .into_iter()
            .map(|e| {
                Ok(ShiftDecision {
                    status: status(&e.status, &at)?,
                    variant: e.variant,
                    token: e.token,
                    delta_l: e.delta_l,
                    reason: e.reason,
                })
            })
            .collect::<Result<_, String>>()?,
        bands: file
            .band
            .into_iter()
            .map(|e| {
                Ok(BandDecision {
                    status: status(&e.status, &at)?,
                    variant: e.variant,
                    reason: e.reason,
                })
            })
            .collect::<Result<_, String>>()?,
    })
}

/// Loads and validates everything under `dir` (the repository's `themes/`).
pub fn load(dir: &Path) -> Result<Themes, String> {
    let index: IndexFile = read_toml(&dir.join("index.toml"))?;
    let tokens = load_tokens(&dir.join("tokens.toml"))?;
    let mut families = Vec::new();
    let mut house = None;
    for id in &index.families {
        let (family, h) = load_family(dir, id, &tokens)?;
        if let Some(h) = h
            && house.replace(h).is_some()
        {
            return Err("only one palette may define the house inks and highlighters".into());
        }
        families.push(family);
    }
    let house = house
        .ok_or("no palette defines the house inks and highlighters ([ink.*], [highlighter.*])")?;
    let mut ids = BTreeSet::new();
    for f in &families {
        for v in &f.variants {
            if !ids.insert(v.id.clone()) {
                return Err(format!("variant id {} is used twice", v.id));
            }
            for def in &tokens {
                let set = v.tokens.contains_key(&def.name)
                    || f.tokens.contains_key(&def.name)
                    || def.default_for(v.tone).is_some();
                if !set {
                    return Err(format!(
                        "{}: token {} has no value (no default in tokens.toml)",
                        v.id, def.name
                    ));
                }
            }
        }
    }
    let tone_of = |id: &str| {
        families
            .iter()
            .flat_map(|f| &f.variants)
            .find(|v| v.id == id)
            .map(|v| v.tone)
    };
    for (key, id, tone) in [
        ("default-light", &index.default_light, Tone::Light),
        ("default-dark", &index.default_dark, Tone::Dark),
        ("paper-light", &index.paper_light, Tone::Light),
        ("paper-dark", &index.paper_dark, Tone::Dark),
    ] {
        if tone_of(id) != Some(tone) {
            return Err(format!(
                "index.toml: {key} must name an existing {} variant, not {id:?}",
                tone.name()
            ));
        }
    }
    Ok(Themes {
        families,
        tokens,
        house,
        decisions: load_decisions(&dir.join("gate.toml"))?,
        default_light: index.default_light,
        default_dark: index.default_dark,
        paper_light: index.paper_light,
        paper_dark: index.paper_dark,
    })
}
