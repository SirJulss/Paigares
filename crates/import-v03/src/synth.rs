//! Synthetic 0.3 folders for the import tests: deterministic, with every tool and colour of
//! 0.3, pressure, PDF backgrounds, removed pages, both trash folders, the German folder names,
//! a notebook from before one file per page, and the broken cases the report must name. Never
//! real notes: the "handwriting" is wobbly lines from a fixed seed.
//!
//! [`write`] with `large: false` gives the set committed under
//! `crates/import-v03/tests/fixtures/v03/` (a test keeps the two equal; set
//! `PAIGARES_UPDATE_FIXTURES=1` to rewrite it). `large: true` adds a notebook with a stroke of
//! 70,000 points, which is too big to commit and is generated where a test needs it.
//!
//! What is where (notebook index in the import order, page index in the notebook):
//!
//! | # | folder | what |
//! |---|---|---|
//! | 0 | `broken-pages` | page file missing, page not JSON, background PDF missing, background invalid; ties with `thi` on `modified` |
//! | 1 | `thi` | all tools and colours, pressure, ids negative and repeated, a dot, points without pressure, a colour and a width outside 0.3, PDF backgrounds (portrait and landscape page of one PDF), an empty page, two removed pages |
//! | 2 | `algo` | German names (`kaestchen`, `.geloescht`), endless paper, a page with other paper, a title with a control character, an empty stroke and one off the page |
//! | 3 | `long` | (large only) a stroke of 70,000 points |
//! | 3 or 4 | `legacy` | pages inside `notebook.json`, one without id and one with a repeated id |
//! | next | `zzz-broken` | `notebook.json` is not JSON |
//! | next | `.papierkorb/lin-…`, `.trash/ana-…` | notebooks in the trash |

use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Value, json};

/// A linear congruential generator, as 0.3's `tools/synth.mjs`.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(self.0) / 4_294_967_296.0
    }

    fn jitter(&mut self, a: f64) -> f64 {
        (self.next() * 2.0 - 1.0) * a
    }
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    libm::round(v * f) / f
}

/// A wobbly line from `(x, y)` over `len` units at `angle`, with pressure rising and falling.
fn line(rng: &mut Rng, x: f64, y: f64, len: f64, angle: f64, n: usize) -> Vec<Value> {
    (0..n)
        .map(|i| {
            let t = i as f64 / (n.max(2) - 1) as f64;
            let px = x + libm::cos(angle) * len * t + rng.jitter(0.4);
            let py = y + libm::sin(angle) * len * t + rng.jitter(0.4) + libm::sin(t * 9.0) * 1.5;
            let p = 0.3 + 0.6 * libm::sin(t * std::f64::consts::PI);
            json!([round(px, 1), round(py, 1), round(p, 2)])
        })
        .collect()
}

fn stroke(id: i64, pts: Vec<Value>, t: u64, extra: Value) -> Value {
    let mut s = json!({"id": id, "pts": pts, "t": t});
    if let (Some(o), Value::Object(e)) = (s.as_object_mut(), extra) {
        o.extend(e);
    }
    s
}

/// A PDF with one page per `(width, height)` in points, each with a framed rectangle: enough
/// for a background, nothing in it is text.
pub fn tiny_pdf(pages: &[(u32, u32)]) -> Vec<u8> {
    let n = pages.len();
    let mut objects: Vec<String> = Vec::new();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + 2 * i)).collect();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {n} >>",
        kids.join(" ")
    ));
    for (i, (w, h)) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents {} 0 R >>",
            4 + 2 * i
        ));
        let content = format!("0.6 g 20 20 {} {} re f", w - 40, h - 40);
        objects.push(format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ));
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    out
}

/// 0.3 names a PDF by the first 20 hex digits of its SHA-256; the synthetic set takes them
/// from BLAKE3, which only has to look the same.
fn pdf_name(bytes: &[u8]) -> String {
    format!("{}.pdf", &paigares_model::Hash::of(bytes).to_string()[..20])
}

fn put(path: &Path, value: &Value) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, serde_json::to_vec(value).map_err(io::Error::other)?)
}

fn meta(title: &str, modified: &str, settings: Value, order: &[&str]) -> Value {
    json!({
        "version": 1,
        "title": title,
        "created": "2026-10-05T09:00:00+0200",
        "modified": modified,
        "rev": 3,
        "settings": settings,
        "nextId": 500,
        "order": order,
    })
}

const T0: u64 = 1_791_000_000_000;

/// Writes the synthetic 0.3 folder into `root` (which should be empty).
pub fn write(root: &Path, large: bool) -> io::Result<()> {
    let mut rng = Rng(20_261_215);
    let grid = json!({"lang": "de", "tableStyle": "booktabs", "pixel": false, "paper": "grid", "format": "a4", "color": "#2453b8"});

    // --- thi: tools, colours, pressure, backgrounds, removed pages.
    let thi = root.join("thi");
    let pdf = tiny_pdf(&[(595, 842), (842, 595)]);
    let name = pdf_name(&pdf);
    fs::create_dir_all(thi.join("files"))?;
    fs::write(thi.join("files").join(&name), &pdf)?;
    put(
        &thi.join("notebook.json"),
        &meta(
            "Theoretische Informatik",
            "2026-12-12T19:15:38+0100",
            grid.clone(),
            &["p1", "p2", "p3", "p4"],
        ),
    )?;
    let mut strokes = Vec::new();
    let mut id = 1;
    let inks = [
        None,
        Some("#2453b8"),
        Some("#c22f2f"),
        Some("#1f8a4c"),
        Some("#d9731a"),
        Some("#7a3db0"),
        Some("#0f8a96"),
        Some("#7b8390"),
    ];
    let mut y = 60.0;
    for tool in [None, Some("ball"), Some("pencil")] {
        for (c, colour) in inks.iter().enumerate() {
            let mut extra = serde_json::Map::new();
            if let Some(t) = tool {
                extra.insert("tool".into(), json!(t));
            }
            if let Some(c) = colour {
                extra.insert("color".into(), json!(c));
            }
            if c % 3 == 1 {
                extra.insert("width".into(), json!(([1.4, 2.0, 2.4][c / 3])));
            }
            let pts = line(&mut rng, 60.0 + 110.0 * c as f64, y, 90.0, 0.2, 24);
            strokes.push(stroke(id, pts, T0 + id as u64 * 700, Value::Object(extra)));
            id += 1;
        }
        y += 60.0;
    }
    for (c, colour) in ["#f5d33f", "#86df7a", "#74c3f2", "#f48fbf", "#f7ae5e"]
        .iter()
        .enumerate()
    {
        let pts = line(&mut rng, 60.0 + 170.0 * c as f64, y, 150.0, 0.0, 12);
        let extra = json!({"tool": "marker", "color": colour, "width": ([10, 16, 26][c % 3])});
        strokes.push(stroke(id, pts, T0 + id as u64 * 700, extra));
        id += 1;
    }
    // Ink over a marker band: the order matters for the picture.
    let over = line(&mut rng, 70.0, y, 300.0, 0.0, 40);
    strokes.push(stroke(id, over, T0 + id as u64 * 700, json!({})));
    id += 1;
    y += 80.0;
    // A content-hash id (negative), the same id twice, a dot, points without pressure.
    let pts = line(&mut rng, 60.0, y, 200.0, -0.3, 30);
    strokes.push(stroke(-8_812_345_678, pts, T0 + 50_000, json!({})));
    for k in 0..2 {
        let pts = line(&mut rng, 300.0 + 120.0 * f64::from(k), y, 80.0, 0.5, 16);
        strokes.push(stroke(77, pts, T0 + 51_000, json!({"tool": "ball"})));
    }
    strokes.push(stroke(
        id,
        vec![json!([700.0, y, 0.8])],
        T0 + 52_000,
        json!({}),
    ));
    id += 1;
    strokes.push(stroke(
        id,
        vec![
            json!([750.0, y]),
            json!([790.0, y + 10.0]),
            json!([830.0, y]),
        ],
        T0 + 53_000,
        json!({}),
    ));
    id += 1;
    y += 70.0;
    // A colour 0.3 never offered and a width that is not one (0).
    let pts = line(&mut rng, 60.0, y, 250.0, 0.0, 20);
    strokes.push(stroke(id, pts, T0 + 54_000, json!({"color": "#000000"})));
    id += 1;
    let pts = line(&mut rng, 400.0, y, 250.0, 0.0, 20);
    strokes.push(stroke(
        id,
        pts,
        T0 + 55_000,
        json!({"tool": "ball", "width": 0}),
    ));
    id += 1;
    // A pasted copy: an old `t`, a new id, drawn last.
    let pts = line(&mut rng, 60.0, y + 60.0, 250.0, 0.1, 20);
    strokes.push(stroke(id, pts, T0 + 1_400, json!({"color": "#c22f2f"})));
    id += 1;
    let pages = thi.join("pages");
    put(
        &pages.join("p1.json"),
        &json!({"id": "p1", "title": "", "format": "a4", "paper": "grid", "strokes": strokes, "results": {}, "overrides": {}, "unitTypes": []}),
    )?;
    let mut on_pdf = Vec::new();
    for k in 0..6 {
        let pts = line(
            &mut rng,
            100.0,
            200.0 + 90.0 * f64::from(k),
            500.0,
            0.05,
            50,
        );
        on_pdf.push(stroke(
            id,
            pts,
            T0 + 60_000 + k as u64,
            json!({"color": "#c22f2f"}),
        ));
        id += 1;
    }
    put(
        &pages.join("p2.json"),
        &json!({"id": "p2", "format": "a4", "paper": "blank", "latex": false, "bg": {"file": name, "page": 1, "w": 595, "h": 842}, "bgIndex": [{"t": "Pumping-Lemma für reguläre Sprachen", "bb": [40.4, 60, 555, 84]}, {"t": " ", "bb": [0, 0, 1, 1]}, {"bb": [1, 2, 3, 4]}], "strokes": on_pdf}),
    )?;
    let pts = line(&mut rng, 100.0, 300.0, 700.0, 0.0, 60);
    put(
        &pages.join("p3.json"),
        &json!({"id": "p3", "format": "a4", "paper": "blank", "bg": {"file": name, "page": 2, "w": 842, "h": 595}, "strokes": [stroke(id, pts, T0 + 61_000, json!({"tool": "marker"}))]}),
    )?;
    id += 1;
    put(
        &pages.join("p4.json"),
        &json!({"id": "p4", "format": "a4", "paper": "grid", "strokes": []}),
    )?;
    for file in ["p9.json", "p9.2.json"] {
        let pts = line(&mut rng, 200.0, 400.0, 300.0, 0.3, 25);
        put(
            &pages.join(".deleted").join(file),
            &json!({"id": "p9", "strokes": [stroke(id, pts, T0 + 70_000, json!({}))]}),
        )?;
        id += 1;
    }

    // --- algo: German names, endless paper, broken strokes.
    let algo = root.join("algo");
    put(
        &algo.join("notebook.json"),
        &meta(
            "Algo\u{7}rithmen",
            "2026-12-10T08:00:00+0100",
            json!({"paper": "kaestchen", "format": "endless"}),
            &["a1", "a2"],
        ),
    )?;
    let mut a1 = Vec::new();
    for k in 0..5 {
        let pts = line(
            &mut rng,
            80.0,
            100.0 + 250.0 * f64::from(k),
            600.0,
            0.02,
            40,
        );
        a1.push(stroke(id, pts, T0 + 80_000, json!({"tool": "pencil"})));
        id += 1;
    }
    a1.push(stroke(id, vec![], T0, json!({})));
    id += 1;
    a1.push(stroke(
        id,
        vec![json!([10.0, 10.0, 0.5]), json!([1.0e9, 10.0, 0.5])],
        T0,
        json!({}),
    ));
    id += 1;
    put(
        &algo.join("pages/a1.json"),
        &json!({"id": "a1", "paper": "kaestchen", "format": "endless", "strokes": a1}),
    )?;
    let pts = line(&mut rng, 80.0, 100.0, 300.0, 0.0, 20);
    put(
        &algo.join("pages/a2.json"),
        &json!({"id": "a2", "paper": "linien", "format": "a4", "strokes": [stroke(id, pts, T0, json!({}))]}),
    )?;
    id += 1;
    let pts = line(&mut rng, 80.0, 100.0, 300.0, 0.0, 20);
    put(
        &algo.join("pages/.geloescht/old.json"),
        &json!({"id": "old", "strokes": [stroke(id, pts, T0, json!({}))]}),
    )?;
    id += 1;

    // --- legacy: pages inside notebook.json.
    let pts = line(&mut rng, 80.0, 100.0, 300.0, 0.0, 20);
    let pts2 = line(&mut rng, 80.0, 200.0, 300.0, 0.0, 20);
    put(
        &root.join("legacy").join("notebook.json"),
        &json!({"version": 1, "title": "Old notebook", "modified": "2026-11-01T10:00:00+0100", "rev": 7, "nextId": 5,
        "settings": {"paper": "punkte"},
        "pages": [
            {"id": "p1", "strokes": [stroke(1, pts, T0, json!({}))]},
            {"title": "no id", "strokes": [stroke(2, pts2, T0, json!({}))]},
            {"id": "p1", "strokes": []}
        ]}),
    )?;

    // --- broken-pages: what the report names as source problems.
    let broken = root.join("broken-pages");
    put(
        &broken.join("notebook.json"),
        &meta(
            "Kaputte Seiten",
            "2026-12-12T19:15:38+0100",
            grid.clone(),
            &["b1", "gone", "b3", "b4"],
        ),
    )?;
    let pts = line(&mut rng, 80.0, 100.0, 300.0, 0.0, 20);
    put(
        &broken.join("pages/b1.json"),
        &json!({"id": "b1", "bg": {"file": "0123456789abcdef0123.pdf", "page": 1, "w": 595, "h": 842}, "strokes": [stroke(1, pts, T0, json!({}))]}),
    )?;
    fs::write(
        broken.join("pages/b3.json"),
        b"{\"id\": \"b3\", \"strokes\": [",
    )?;
    put(
        &broken.join("pages/b4.json"),
        &json!({"id": "b4", "bg": {"file": "../../etc/passwd", "page": 0}, "strokes": []}),
    )?;

    // --- zzz-broken: notebook.json is not JSON.
    fs::create_dir_all(root.join("zzz-broken"))?;
    fs::write(root.join("zzz-broken/notebook.json"), b"not json")?;

    // --- The trash, English and German.
    for (trash, name) in [
        (".trash", "ana-20261101-120000"),
        (".papierkorb", "lin-20261001-090000"),
    ] {
        let dir = root.join(trash).join(name);
        put(
            &dir.join("notebook.json"),
            &meta(
                "Analysis",
                "2026-11-01T12:00:00+0100",
                grid.clone(),
                &["p1"],
            ),
        )?;
        let pts = line(&mut rng, 80.0, 100.0, 300.0, 0.0, 20);
        put(
            &dir.join("pages/p1.json"),
            &json!({"id": "p1", "strokes": [stroke(1, pts, T0, json!({"color": "#1f8a4c"}))]}),
        )?;
    }

    if large {
        let n = 70_000;
        let pts: Vec<Value> = (0..n)
            .map(|i| {
                let a = f64::from(i) * 0.01;
                let r = 50.0 + f64::from(i) * 0.005;
                json!([
                    round(500.0 + r * libm::cos(a), 2),
                    round(700.0 + r * libm::sin(a), 2),
                    0.5
                ])
            })
            .collect();
        let long = root.join("long");
        put(
            &long.join("notebook.json"),
            &meta("Lang", "2026-12-01T10:00:00+0100", grid, &["l1"]),
        )?;
        put(
            &long.join("pages/l1.json"),
            &json!({"id": "l1", "strokes": [stroke(1, pts, T0, json!({}))]}),
        )?;
    }
    let _ = id;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_folder() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(a.path(), false).unwrap();
        write(b.path(), false).unwrap();
        let read = |p: &Path| fs::read(p.join("thi/pages/p1.json")).unwrap();
        assert_eq!(read(a.path()), read(b.path()));
    }

    #[test]
    fn the_pdf_has_its_pages() {
        let pdf = tiny_pdf(&[(595, 842), (842, 595)]);
        let text = String::from_utf8(pdf).unwrap();
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2"));
        assert!(text.contains("/MediaBox [0 0 842 595]"));
    }
}
