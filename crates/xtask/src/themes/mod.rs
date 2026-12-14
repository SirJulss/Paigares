//! `cargo xtask themes`: resolves the theme palettes into the semantic tokens, runs the contrast gate
//! and writes `packages/design/generated/themes.css` and `themes.json` (plan, Designsystem).
//!
//! Layers: `themes/<family>/palette.toml` (upstream colours) → `themes/slots/<family>.toml` (the
//! palette's role names mapped to tokens) → `themes/tokens.toml` (the semantic tokens components use).

pub mod colour;
pub mod data;
pub mod emit;
pub mod expr;
pub mod resolve;

use std::fs;
use std::path::{Path, PathBuf};

use data::{Status, Themes};
use resolve::{APPROVAL_DELTA_L, Row, VariantOut};

pub struct Options {
    /// Compare instead of writing; fail when a generated file differs.
    pub check: bool,
    /// Also fail while a decision in themes/gate.toml is pending.
    pub strict: bool,
    /// Print every check.
    pub verbose: bool,
}

/// One gate row over all variants.
pub struct RowSummary {
    pub row: Row,
    pub checks: usize,
    pub waived: usize,
    pub worst: f64,
    pub at: String,
}

/// A decision from themes/gate.toml that the current resolution needs.
pub struct Pending {
    pub variant: String,
    pub what: String,
    pub status: Status,
}

pub struct Summary {
    pub rows: Vec<RowSummary>,
    pub pending: Vec<Pending>,
    pub approved: Vec<Pending>,
    pub errors: Vec<String>,
}

/// Resolves every variant in index order.
pub fn resolve_all(themes: &Themes) -> Result<Vec<VariantOut>, String> {
    let mut out = Vec::new();
    for family in &themes.families {
        for variant in &family.variants {
            out.push(resolve::resolve(themes, family, variant)?);
        }
    }
    Ok(out)
}

/// Shift decisions may record ΔL rounded to three places.
const DECISION_SLACK: f64 = 0.0005;

/// Aggregates the gate rows and matches the needed decisions against themes/gate.toml.
pub fn summarise(themes: &Themes, variants: &[VariantOut]) -> Summary {
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for row in Row::ALL {
        let mut checks = 0;
        let mut waived = 0;
        let mut worst: Option<(f64, f64, String)> = None;
        for v in variants {
            for c in v.checks.iter().filter(|c| c.row == row) {
                checks += 1;
                if c.waived {
                    waived += 1;
                    continue;
                }
                if !c.pass {
                    errors.push(format!(
                        "{}: [{}] {}: {:.3} is outside {}..{}",
                        v.id,
                        row.id(),
                        c.pair(),
                        c.value,
                        c.min,
                        c.max
                    ));
                }
                if worst.as_ref().is_none_or(|(m, _, _)| c.margin() < *m) {
                    worst = Some((c.margin(), c.value, format!("{}: {}", v.id, c.pair())));
                }
            }
        }
        if let Some((_, value, at)) = worst {
            rows.push(RowSummary {
                row,
                checks,
                waived,
                worst: value,
                at,
            });
        }
    }

    let mut pending = Vec::new();
    let mut approved = Vec::new();
    // Largest ΔL each [[shift]] entry covers, or None while unused.
    let mut used_shifts: Vec<Option<f64>> = vec![None; themes.decisions.shifts.len()];
    let mut used_bands = vec![false; themes.decisions.bands.len()];
    let mut record = |variant: &str, what: String, status: Status| {
        let p = Pending {
            variant: variant.to_owned(),
            what,
            status,
        };
        match status {
            Status::Pending => pending.push(p),
            Status::Approved => approved.push(p),
        }
    };
    for v in variants {
        for (token, dl) in v.moves_above(APPROVAL_DELTA_L, true) {
            // A token ending in `*` (syn-*, hl-*) covers every token with that prefix in one decision.
            let covers = |d: &data::ShiftDecision| {
                d.token == token
                    || d.token
                        .strip_suffix('*')
                        .is_some_and(|prefix| token.starts_with(prefix))
            };
            let found = themes
                .decisions
                .shifts
                .iter()
                .position(|d| d.variant == v.id && covers(d));
            match found {
                None => errors.push(format!(
                    "{}: {token} moves by ΔL {dl:.3} (> {APPROVAL_DELTA_L}); this needs the owner's decision: add a [[shift]] entry to themes/gate.toml",
                    v.id
                )),
                Some(i) => {
                    let d = &themes.decisions.shifts[i];
                    if dl > d.delta_l + DECISION_SLACK {
                        errors.push(format!(
                            "{}: {token} now moves by ΔL {dl:.3}, more than the {:.3} recorded in themes/gate.toml",
                            v.id, d.delta_l
                        ));
                    }
                    used_shifts[i] = Some(used_shifts[i].map_or(dl, |m: f64| m.max(dl)));
                }
            }
        }
        for (d, used) in themes.decisions.shifts.iter().zip(&used_shifts) {
            if let (true, Some(dl)) = (d.variant == v.id, used) {
                record(
                    &v.id,
                    format!("{} moves by ΔL {dl:.3}: {}", d.token, d.reason),
                    d.status,
                );
            }
        }
        if v.band_relaxed {
            match themes.decisions.bands.iter().position(|d| d.variant == v.id) {
                None => errors.push(format!(
                    "{}: no highlighter band reaches 1.3:1 on this paper while every ink keeps 4.5:1; add a [[band]] entry to themes/gate.toml",
                    v.id
                )),
                Some(i) => {
                    used_bands[i] = true;
                    let d = &themes.decisions.bands[i];
                    record(&v.id, format!("highlighter bands below 1.3:1: {}", d.reason), d.status);
                }
            }
        }
    }
    for (d, used) in themes.decisions.shifts.iter().zip(used_shifts) {
        if used.is_none() {
            errors.push(format!(
                "themes/gate.toml: the [[shift]] entry for {} {} is no longer needed; remove it",
                d.variant, d.token
            ));
        }
    }
    for (d, used) in themes.decisions.bands.iter().zip(used_bands) {
        if !used {
            errors.push(format!(
                "themes/gate.toml: the [[band]] entry for {} is no longer needed; remove it",
                d.variant
            ));
        }
    }
    Summary {
        rows,
        pending,
        approved,
        errors,
    }
}

fn print_report(variants: &[VariantOut], summary: &Summary, verbose: bool) {
    let adjusted: Vec<&str> = variants
        .iter()
        .filter(|v| v.adjusted)
        .map(|v| v.id.as_str())
        .collect();
    println!(
        "themes: {} variants, {} adjusted ({})",
        variants.len(),
        adjusted.len(),
        adjusted.join(", ")
    );
    if verbose {
        for v in variants {
            println!("\n{} ({})", v.id, v.tone.name());
            for c in &v.changes {
                println!("  change  {c:?}");
            }
            for c in &v.checks {
                let mark = if c.waived {
                    "relaxed"
                } else if c.pass {
                    "ok"
                } else {
                    "FAIL"
                };
                println!("  {mark:<7} [{}] {}: {:.3}", c.row.id(), c.pair(), c.value);
            }
        }
        println!();
    }
    println!("contrast gate:");
    for r in &summary.rows {
        let relaxed = if r.waived > 0 {
            format!(", {} relaxed", r.waived)
        } else {
            String::new()
        };
        println!(
            "  {:<8} {:<22} {:>5} checks{relaxed}, worst {} at {}",
            r.row.id(),
            r.row.threshold(),
            r.checks,
            emit::num(r.worst, if r.row == Row::Paper { 4 } else { 2 }),
            r.at
        );
    }
    if !summary.pending.is_empty() {
        println!("decisions pending in themes/gate.toml (pass now, fail with --strict):");
        for p in &summary.pending {
            println!("  {}: {}", p.variant, p.what);
        }
    }
}

/// The files `themes` writes, with their new content.
pub fn outputs(
    root: &Path,
    themes: &Themes,
    variants: &[VariantOut],
    summary: &Summary,
) -> Result<Vec<(PathBuf, String)>, String> {
    let design = root.join("packages/design");
    let readme_path = design.join("README.md");
    let readme =
        fs::read_to_string(&readme_path).map_err(|e| format!("{}: {e}", readme_path.display()))?;
    Ok(vec![
        (
            design.join("generated/themes.css"),
            emit::css(themes, variants),
        ),
        (
            design.join("generated/themes.json"),
            emit::json(themes, variants, summary),
        ),
        (
            readme_path,
            emit::splice_readme(&readme, &emit::readme_section(variants, summary))?,
        ),
    ])
}

pub fn run(root: &Path, opts: &Options) -> Result<(), String> {
    let themes = data::load(&root.join("themes"))?;
    let variants = resolve_all(&themes)?;
    let summary = summarise(&themes, &variants);
    print_report(&variants, &summary, opts.verbose);
    if !summary.errors.is_empty() {
        return Err(format!(
            "the contrast gate failed:\n  {}",
            summary.errors.join("\n  ")
        ));
    }
    let files = outputs(root, &themes, &variants, &summary)?;
    if opts.check {
        let stale: Vec<String> = files
            .iter()
            .filter(|(path, content)| {
                fs::read_to_string(path).ok().as_deref() != Some(content.as_str())
            })
            .map(|(path, _)| {
                path.strip_prefix(root)
                    .unwrap_or(path)
                    .display()
                    .to_string()
            })
            .collect();
        if !stale.is_empty() {
            return Err(format!(
                "out of date: {}; run `cargo xtask themes`",
                stale.join(", ")
            ));
        }
        println!("generated files are up to date");
    } else {
        for (path, content) in &files {
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            if fs::read_to_string(path).ok().as_deref() != Some(content.as_str()) {
                fs::write(path, content).map_err(|e| format!("{}: {e}", path.display()))?;
                println!(
                    "wrote {}",
                    path.strip_prefix(root).unwrap_or(path).display()
                );
            }
        }
    }
    if opts.strict && !summary.pending.is_empty() {
        return Err(format!(
            "{} decisions are pending in themes/gate.toml (--strict)",
            summary.pending.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The repository's own themes pass the gate, and the committed files match what the resolver
    /// writes (the same as `cargo xtask themes --check`).
    #[test]
    fn repository_themes_pass_the_gate_and_are_up_to_date() {
        let root = root();
        let themes = data::load(&root.join("themes")).unwrap();
        let variants = resolve_all(&themes).unwrap();
        assert_eq!(
            variants.len(),
            19,
            "v1 ships 19 variants (plan, Designsystem)"
        );
        let summary = summarise(&themes, &variants);
        assert!(summary.errors.is_empty(), "{}", summary.errors.join("\n"));
        for (path, content) in outputs(&root, &themes, &variants, &summary).unwrap() {
            let committed = fs::read_to_string(&path).unwrap_or_default();
            assert!(
                committed == content,
                "{} is out of date; run `cargo xtask themes`",
                path.display()
            );
        }
        let json: serde_json::Value =
            serde_json::from_str(&emit::json(&themes, &variants, &summary)).unwrap();
        assert_eq!(json["variants"].as_array().unwrap().len(), 19);
    }

    #[test]
    fn house_theme_keeps_its_documented_values() {
        let themes = data::load(&root().join("themes")).unwrap();
        let variants = resolve_all(&themes).unwrap();
        let get = |id: &str, token: &str| -> String {
            let v = variants.iter().find(|v| v.id == id).unwrap();
            match v.value(token).unwrap() {
                resolve::Value::Rgb(c) => c.hex(),
                other => panic!("{other:?}"),
            }
        };
        // ux-design §8.4
        assert_eq!(get("paigares-light", "paper"), "#fffdf8");
        assert_eq!(get("paigares-light", "accent"), "#2f6f6a");
        assert_eq!(get("paigares-light", "accent-soft"), "#dee7e6");
        assert_eq!(get("paigares-dark", "accent-soft"), "#263436");
        assert_eq!(get("paigares-dark", "paper"), "#1f2125");
        // §8.6: inks per paper tone
        assert_eq!(get("paigares-light", "ink-blue"), "#1d4fb8");
        assert_eq!(get("paigares-dark", "ink-blue"), "#8fb5ff");
        for v in variants.iter().filter(|v| v.family == "paigares") {
            assert!(!v.adjusted, "{} must not need adjustments", v.id);
        }
    }

    /// Owner decision E8 (plan, "Entscheidungen beim Bau"): pickers show the highlighter's bright
    /// base colour, the same on light and dark, while the dark band stays a deep tint. A swatch
    /// is a non-text graphic: it reaches 3:1 on its surface itself or through its ring.
    #[test]
    fn highlighter_swatches_show_the_bright_base_colour_in_every_variant() {
        let themes = data::load(&root().join("themes")).unwrap();
        let variants = resolve_all(&themes).unwrap();
        for v in &variants {
            for (id, _) in data::HIGHLIGHTERS {
                let base = themes.house.highlighter(data::Tone::Light, id).unwrap();
                assert_eq!(
                    rgb(v, &format!("hl-{id}-swatch")),
                    base,
                    "{}: hl-{id}-swatch",
                    v.id
                );
                for bg in ["surface", "surface-raised"] {
                    let check = v
                        .checks
                        .iter()
                        .find(|c| {
                            c.row == resolve::Row::Graphic
                                && c.fg.starts_with(&format!("hl-{id}-swatch"))
                                && c.bg == bg
                        })
                        .unwrap_or_else(|| panic!("{}: no swatch check on {bg}", v.id));
                    assert!(check.pass, "{}: {} on {bg}", v.id, check.fg);
                }
            }
        }
        let css = emit::css(&themes, &variants);
        assert!(css.contains("--hl-yellow-swatch: #ffd83d;"));
    }

    fn rgb(v: &VariantOut, token: &str) -> colour::Rgb8 {
        match v.value(token).unwrap() {
            resolve::Value::Rgb(c) => *c,
            other => panic!("{token}: {other:?}"),
        }
    }

    /// Resolves Catppuccin Mocha with one token replaced by a list of palette steps.
    fn mocha_with(token: &str, steps: &[&str]) -> VariantOut {
        let mut themes = data::load(&root().join("themes")).unwrap();
        let family = themes
            .families
            .iter_mut()
            .find(|f| f.id == "catppuccin")
            .unwrap();
        let variant = family
            .variants
            .iter_mut()
            .find(|v| v.id == "catppuccin-mocha")
            .unwrap();
        variant.tokens.insert(
            token.to_owned(),
            data::Spec::Steps(steps.iter().map(|s| (*s).to_owned()).collect()),
        );
        let family = themes
            .families
            .iter()
            .find(|f| f.id == "catppuccin")
            .unwrap();
        let variant = family
            .variants
            .iter()
            .find(|v| v.id == "catppuccin-mocha")
            .unwrap();
        resolve::resolve(&themes, family, variant).unwrap()
    }

    #[test]
    fn a_palette_step_comes_before_a_lightness_shift() {
        // overlay0 is too dark for secondary text on Mocha; the next step, subtext0, passes.
        let out = mocha_with("text-muted", &["overlay0", "subtext0"]);
        assert!(out.changes.iter().any(|c| matches!(c,
            resolve::Change::Step { token, to, .. } if token == "text-muted" && to == "subtext0")));
        assert!(!out.changes.iter().any(|c| matches!(c,
            resolve::Change::Lightness { token, .. } if token == "text-muted")));
        assert!(!out.adjusted);
    }

    #[test]
    fn a_lightness_shift_is_logged_and_marks_the_variant_adjusted() {
        let out = mocha_with("text-muted", &["overlay0"]);
        let (delta_l, from, to) = out
            .changes
            .iter()
            .find_map(|c| match c {
                resolve::Change::Lightness {
                    token,
                    delta_l,
                    from,
                    to,
                    ..
                } if token == "text-muted" => Some((*delta_l, *from, *to)),
                _ => None,
            })
            .expect("text-muted moved");
        assert!(delta_l > resolve::ADJUSTED_DELTA_L && out.adjusted);
        assert!(
            colour::lightness(to) > colour::lightness(from),
            "a dark theme lightens text"
        );
        for bg in ["bg", "surface", "surface-raised", "accent-soft"] {
            assert!(
                colour::contrast(rgb(&out, "text-muted"), rgb(&out, bg)) >= 4.5,
                "{bg}"
            );
        }
        // As small as the gate allows: one step less would fail somewhere.
        let back = colour::with_lightness(to, colour::lightness(to) - 2.0 * resolve::SHIFT_STEP);
        let worst = ["bg", "surface", "surface-raised", "accent-soft"]
            .iter()
            .map(|bg| colour::contrast(back, rgb(&out, bg)))
            .fold(f64::MAX, f64::min);
        assert!(worst < 4.5, "the shift is larger than needed");
    }

    #[test]
    fn lightness_shifts_keep_the_hue_and_tints_soften_first() {
        let themes = data::load(&root().join("themes")).unwrap();
        for v in resolve_all(&themes).unwrap() {
            for c in &v.changes {
                if let resolve::Change::Lightness {
                    token, from, to, ..
                } = c
                {
                    let (a, b) = (colour::oklch(*from), colour::oklch(*to));
                    if a.chroma > 0.03 && b.chroma > 0.03 {
                        let dh = (a.hue.into_degrees() - b.hue.into_degrees()).rem_euclid(360.0);
                        assert!(
                            dh.min(360.0 - dh) < 3.0,
                            "{}: {token} changed hue by {dh}",
                            v.id
                        );
                    }
                }
                if let resolve::Change::Softened { token, to, .. } = c {
                    assert!(
                        *to >= 0.08 - 1e-9,
                        "{}: {token} softened below its floor",
                        v.id
                    );
                }
            }
        }
    }

    #[test]
    fn missing_and_stale_decisions_fail_the_gate() {
        let mut themes = data::load(&root().join("themes")).unwrap();
        let variants = resolve_all(&themes).unwrap();
        // Drop the decision for Nord's danger colour: the gate must ask for it.
        themes
            .decisions
            .shifts
            .retain(|d| !(d.variant == "nord" && d.token == "danger"));
        let summary = summarise(&themes, &variants);
        assert!(
            summary
                .errors
                .iter()
                .any(|e| e.starts_with("nord: danger") && e.contains("owner's decision")),
            "{:?}",
            summary.errors
        );
        // A decision nobody needs is an error too, so gate.toml stays true.
        themes.decisions.shifts.push(data::ShiftDecision {
            variant: "catppuccin-mocha".into(),
            token: "accent".into(),
            delta_l: 0.1,
            status: data::Status::Pending,
            reason: "test".into(),
        });
        let summary = summarise(&themes, &variants);
        assert!(
            summary
                .errors
                .iter()
                .any(|e| e.contains("catppuccin-mocha accent is no longer needed"))
        );
    }

    #[test]
    fn a_pair_nothing_can_fix_stops_the_resolver() {
        // A light colour as a dark theme's paper: the paper takes no lightness shift, so the
        // luminance row cannot pass and the resolver reports the pair.
        let mut themes = data::load(&root().join("themes")).unwrap();
        let family = themes
            .families
            .iter_mut()
            .find(|f| f.id == "catppuccin")
            .unwrap();
        let variant = family
            .variants
            .iter_mut()
            .find(|v| v.id == "catppuccin-mocha")
            .unwrap();
        variant
            .tokens
            .insert("paper".into(), data::Spec::Steps(vec!["text".into()]));
        let family = themes
            .families
            .iter()
            .find(|f| f.id == "catppuccin")
            .unwrap();
        let variant = family
            .variants
            .iter()
            .find(|v| v.id == "catppuccin-mocha")
            .unwrap();
        let err = resolve::resolve(&themes, family, variant).unwrap_err();
        assert!(err.contains("paper luminance"), "{err}");
    }
}
