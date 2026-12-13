//! SP-PDF document benchmark: a synthetic 30-page lecture document compiled with the Typst 0.15.1
//! library API (no CLI), formulas converted from LaTeX by the own converter (`ownconv`).
//!
//! Per process: world set-up, cold compile + PDF, then `--iters` warm compiles (no change) and
//! `--iters` compiles after changing one page (alternating two versions of page 15), each followed
//! by PDF export. Prints one JSON object with all timings.
//!
//! Layout `files`: main.typ includes pages/pNN.typ (one file per page). Layout `single`: one file.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::json;
use spike_world::{SpikeWorld, load_fonts};
use typst_layout::PagedDocument;

const PAGES: usize = 30;

struct Args {
    root: PathBuf,
    corpus: PathBuf,
    fonts: Vec<PathBuf>,
    iters: usize,
    layout: String,
    pdf_out: Option<PathBuf>,
    svg_pages: Vec<usize>,
    svg_dir: Option<PathBuf>,
    change_page: usize,
}

fn parse_args() -> Args {
    let mut a = Args {
        root: PathBuf::new(),
        corpus: PathBuf::new(),
        fonts: vec![],
        iters: 5,
        layout: "files".into(),
        pdf_out: None,
        svg_pages: vec![],
        svg_dir: None,
        change_page: 15,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let v = it.next().unwrap_or_else(|| panic!("missing value for {k}"));
        match k.as_str() {
            "--root" => a.root = v.into(),
            "--corpus" => a.corpus = v.into(),
            "--font" => a.fonts.push(v.into()),
            "--iters" => a.iters = v.parse().unwrap(),
            "--layout" => a.layout = v,
            "--pdf-out" => a.pdf_out = Some(v.into()),
            "--svg-pages" => a.svg_pages = v.split(',').map(|x| x.parse().unwrap()).collect(),
            "--svg-dir" => a.svg_dir = Some(v.into()),
            "--change-page" => a.change_page = v.parse().unwrap(),
            _ => panic!("unknown argument {k}"),
        }
    }
    a
}

/// Formulas from the own corpus part, converted once (as the app would cache them per block).
struct Formulas {
    inline: Vec<String>,
    display: Vec<String>,
    aligned: Vec<String>,
    cases: Vec<String>,
    matrices: Vec<String>,
}

fn load_formulas(path: &PathBuf) -> (Formulas, f64, usize) {
    let text = std::fs::read_to_string(path).unwrap();
    let mut f = Formulas { inline: vec![], display: vec![], aligned: vec![], cases: vec![], matrices: vec![] };
    let t0 = Instant::now();
    let mut n = 0;
    for line in text.lines() {
        let r: serde_json::Value = serde_json::from_str(line).unwrap();
        if r["part"] != "own" || r["katex_ok"] != true {
            continue;
        }
        let latex = r["latex"].as_str().unwrap();
        let display = r["display"].as_bool().unwrap();
        let Ok(code) = ownconv::convert(latex, display) else { continue };
        n += 1;
        if !display {
            f.inline.push(code);
        } else if latex.contains("aligned") || latex.contains("align*") {
            f.aligned.push(code);
        } else if latex.contains("cases") {
            f.cases.push(code);
        } else if latex.contains("matrix") || latex.contains("array") {
            f.matrices.push(code);
        } else {
            f.display.push(code);
        }
    }
    (f, t0.elapsed().as_secs_f64() * 1e3, n)
}

const TEMPLATE: &str = r##"// Template shared by all pages (written for the SP-PDF spike, MIT).
#import "/ownconv-prelude.typ": *
#let thm-counter = counter("thm")
#let thmbox(kind, title: none, body) = block(width: 100%, inset: (left: 0.9em, y: 0.35em), stroke: (left: 0.7pt + luma(120)), breakable: true)[
  #thm-counter.step()
  #strong[#kind #context thm-counter.display()]#if title != none [ (#title)]. #body
]
#let definition = thmbox.with("Definition")
#let satz = thmbox.with("Satz")
#let lemma = thmbox.with("Lemma")
#let beispiel = thmbox.with("Beispiel")
#let beweis(body) = block(width: 100%)[_Beweis._ #body #h(1fr) $square$]
#let booktabs(columns: auto, align: auto, header: (), ..rows) = table(
  columns: columns, align: align, stroke: none, inset: (x: 0.5em, y: 0.3em),
  table.hline(stroke: 0.08em),
  table.header(..header.map(h => strong(h))),
  table.hline(stroke: 0.05em),
  ..rows.pos().flatten(),
  table.hline(stroke: 0.08em),
)
"##;

const MAIN_PREAMBLE: &str = r##"#set document(title: "Vorlesungsmitschrift (SP-PDF Benchmark)", author: "Paigares")
#set page(paper: "a4", margin: (x: 2.2cm, y: 2.4cm), numbering: "1", number-align: center)
#set text(font: "New Computer Modern", size: 10.5pt, lang: "de")
#set par(justify: true, leading: 0.62em, spacing: 0.9em)
#set heading(numbering: "1.1")
#show heading: set block(above: 1.1em, below: 0.6em)
#show math.equation: set text(font: "New Computer Modern Math")
#show raw: set text(font: "Atkinson Hyperlegible Mono", size: 8.6pt)
#show raw.where(block: true): block.with(fill: luma(246), inset: 0.6em, radius: 2pt, width: 100%)
#set figure(gap: 0.5em)
#show figure.caption: set text(size: 9pt)
"##;

const WORDS: &[&str] = &[
    "Automat", "Zustand", "Übergang", "Eingabe", "Alphabet", "Sprache", "Grammatik", "Ableitung", "Menge",
    "Relation", "Abbildung", "Matrix", "Vektor", "Determinante", "Basis", "Kern", "Rang", "Gleichung",
    "Lösung", "Kosten", "Erlös", "Gewinn", "Zins", "Projekt", "Vorgang", "Puffer", "Laufzeit", "Schleife",
    "Rekursion", "Funktion", "Schaltung", "Gatter", "Minterm", "Normalform", "Beweis", "Induktion",
    "Beispiel", "Annahme", "Folgerung", "Struktur", "Eigenschaft", "Bedingung", "Ergebnis", "Verfahren",
];
const VERBS: &[&str] = &[
    "beschreibt", "liefert", "erfüllt", "enthält", "bestimmt", "zeigt", "verwendet", "ergibt", "definiert",
    "verbindet", "überführt", "berechnet",
];

/// Deterministic pseudo-random generator (xorshift) so every run builds the same document.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[(self.next() % v.len() as u64) as usize]
    }
}

fn sentence(rng: &mut Rng, f: &Formulas, with_math: bool) -> String {
    let mut s = format!(
        "Der {} {} die {} des {}",
        rng.pick(WORDS),
        rng.pick(VERBS),
        rng.pick(WORDS),
        rng.pick(WORDS)
    );
    if with_math {
        let _ = write!(s, ", wobei ${}$ gilt", rng.pick(&f.inline).trim());
    }
    let _ = write!(s, " und {} damit eine {} der {}.", rng.pick(VERBS), rng.pick(WORDS), rng.pick(WORDS));
    s
}

fn paragraph(rng: &mut Rng, f: &Formulas, n: usize) -> String {
    (0..n).map(|i| sentence(rng, f, i % 2 == 1)).collect::<Vec<_>>().join(" ")
}

const CODE_JAVA: &str = "public final class Automat {\n    private final Map<State, Map<Character, State>> delta = new HashMap<>();\n\n    public boolean accepts(String w) {\n        State q = start;\n        for (char a : w.toCharArray()) {\n            q = delta.getOrDefault(q, Map.of()).get(a);\n            if (q == null) return false;\n        }\n        return accepting.contains(q);\n    }\n}";
const CODE_JS: &str = "export function gauss(a) {\n  const n = a.length;\n  for (let k = 0; k < n; k++) {\n    const p = a[k][k];\n    for (let i = k + 1; i < n; i++) {\n      const f = a[i][k] / p;\n      for (let j = k; j <= n; j++) a[i][j] -= f * a[k][j];\n    }\n  }\n  return a;\n}";
const CODE_HTML: &str = "<!doctype html>\n<html lang=\"de\">\n  <head>\n    <meta charset=\"utf-8\">\n    <link rel=\"stylesheet\" href=\"style.css\">\n  </head>\n  <body>\n    <main class=\"grid\">\n      <h1>Webengineering</h1>\n    </main>\n  </body>\n</html>";
const CODE_CSS: &str = ".grid {\n  display: grid;\n  grid-template-columns: repeat(12, 1fr);\n  gap: 20px;\n  max-width: 1200px;\n}\n\n@media (max-width: 600px) {\n  .grid { grid-template-columns: 1fr; }\n}";

fn typst_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn page(i: usize, f: &Formulas, variant: u64) -> String {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (i as u64 * 7919 + variant * 104_729));
    let mut s = String::new();
    s.push_str("#import \"/lecture.typ\": *\n");
    if i % 3 == 1 {
        let _ = writeln!(s, "= {} und {}", rng.pick(WORDS), rng.pick(WORDS));
    }
    let _ = writeln!(s, "== {} der {} (Seite {i})", rng.pick(WORDS), rng.pick(WORDS));
    let _ = writeln!(s, "{}\n", paragraph(&mut rng, f, 4));
    let kind = ["definition", "satz", "lemma", "beispiel"][i % 4];
    let _ = writeln!(s, "#{kind}(title: [{}])[{} $ {} $]\n", rng.pick(WORDS), paragraph(&mut rng, f, 1), rng.pick(&f.display).trim());
    if kind == "satz" || kind == "lemma" {
        let _ = writeln!(s, "#beweis[{} $ {} $]\n", paragraph(&mut rng, f, 2), rng.pick(&f.aligned).trim());
    } else {
        let _ = writeln!(s, "Es folgt die Umformung\n$ {} $\n", rng.pick(&f.aligned).trim());
    }
    let _ = writeln!(s, "{}\n", paragraph(&mut rng, f, 3));
    match i % 3 {
        0 => {
            // booktabs-style table
            let _ = writeln!(s, "#figure(booktabs(columns: 4, align: (left, right, right, right), header: ([Monat], [Menge], [Erlös], [Gewinn]),");
            for m in ["Januar", "Februar", "März", "April", "Mai"] {
                let q = 100 + rng.next() % 900;
                let _ = writeln!(s, "  ([{m}], [{q}], [{},00 €], [{},50 €]),", q * 12, q * 3);
            }
            let _ = writeln!(s, "), caption: [Deckungsbeitrag pro Monat (Seite {i})])\n");
        }
        1 => {
            let (lang, code) = [("java", CODE_JAVA), ("js", CODE_JS), ("html", CODE_HTML), ("css", CODE_CSS)][(i / 3) % 4];
            let _ = writeln!(s, "#raw(lang: \"{lang}\", block: true, {})\n", typst_str(code));
        }
        _ => {
            let d = ["dfa", "flow", "uml", "kmap"][(i / 3) % 4];
            let _ = writeln!(s, "#figure(image(\"/diagrams/{d}.svg\", width: 55%), caption: [Skizze {d} (Seite {i})])\n");
        }
    }
    let _ = writeln!(s, "$ {} $\n", if i % 2 == 0 { rng.pick(&f.cases) } else { rng.pick(&f.matrices) }.trim());
    let _ = writeln!(s, "{}", paragraph(&mut rng, f, 2));
    s
}

fn main_files() -> String {
    let mut s = String::from(MAIN_PREAMBLE);
    s.push_str("#outline(depth: 1)\n#pagebreak()\n");
    for i in 1..=PAGES - 1 {
        let _ = writeln!(s, "#include \"/pages/p{i:02}.typ\"\n#pagebreak(weak: true)");
    }
    s
}

fn main_single(pages: &[String]) -> String {
    let mut s = String::from(MAIN_PREAMBLE);
    s.push_str("#import \"/lecture.typ\": *\n#outline(depth: 1)\n#pagebreak()\n");
    for (i, p) in pages.iter().enumerate() {
        let body: String = p.lines().filter(|l| !l.starts_with("#import \"/lecture.typ\"")).collect::<Vec<_>>().join("\n");
        let _ = writeln!(s, "// page {}\n{body}\n#pagebreak(weak: true)", i + 1);
    }
    s
}

fn diagrams() -> Vec<(&'static str, String)> {
    let font = "font-family=\"New Computer Modern\" font-size=\"14\"";
    let dfa = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="420" height="160" viewBox="0 0 420 160">
<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L10,5 L0,10 z"/></marker></defs>
<g fill="none" stroke="black" stroke-width="1.4">
<circle cx="80" cy="80" r="26"/><circle cx="210" cy="80" r="26"/><circle cx="340" cy="80" r="26"/><circle cx="340" cy="80" r="21"/>
<path d="M20,80 L52,80" marker-end="url(#a)"/><path d="M106,80 L182,80" marker-end="url(#a)"/><path d="M236,80 L312,80" marker-end="url(#a)"/>
<path d="M195,57 C185,15 235,15 225,57" marker-end="url(#a)"/><path d="M325,103 C300,150 120,150 95,103" marker-end="url(#a)"/></g>
<g {font} text-anchor="middle"><text x="80" y="85" font-style="italic">q0</text><text x="210" y="85" font-style="italic">q1</text><text x="340" y="85" font-style="italic">q2</text>
<text x="144" y="72">a</text><text x="274" y="72">b</text><text x="210" y="20">a</text><text x="210" y="150">b</text></g></svg>"#
    );
    let flow = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="260" viewBox="0 0 300 260">
<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0,0 L10,5 L0,10 z"/></marker></defs>
<g fill="none" stroke="black" stroke-width="1.3"><rect x="90" y="10" width="120" height="36" rx="18"/><path d="M150,46 L150,76" marker-end="url(#a)"/>
<path d="M150,78 L215,118 L150,158 L85,118 Z"/><path d="M150,158 L150,196" marker-end="url(#a)"/><rect x="90" y="198" width="120" height="40"/>
<path d="M215,118 L270,118 L270,28 L212,28" marker-end="url(#a)"/></g>
<g {font} text-anchor="middle"><text x="150" y="33">Start</text><text x="150" y="123">i &lt; n ?</text><text x="150" y="223">Ausgabe</text><text x="240" y="110">nein</text></g></svg>"#
    );
    let uml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="190" viewBox="0 0 300 190">
<g fill="none" stroke="black" stroke-width="1.3"><rect x="40" y="10" width="220" height="170"/><path d="M40,46 L260,46"/><path d="M40,110 L260,110"/></g>
<g {font}><text x="150" y="34" text-anchor="middle" font-weight="bold">Konto</text><text x="52" y="70">- inhaber: String</text><text x="52" y="94">- saldo: double</text>
<text x="52" y="134">+ einzahlen(b: double)</text><text x="52" y="158">+ getSaldo(): double</text></g></svg>"#
    );
    let mut kmap = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="280" height="240" viewBox="0 0 280 240"><g fill="none" stroke="black" stroke-width="1.2">"#,
    );
    for r in 0..=4 {
        let _ = write!(kmap, r#"<path d="M70,{y} L270,{y}"/>"#, y = 40 + r * 48);
    }
    for c in 0..=4 {
        let _ = write!(kmap, r#"<path d="M{x},40 L{x},232"/>"#, x = 70 + c * 50);
    }
    let _ = write!(kmap, r#"</g><g {font} text-anchor="middle">"#);
    let vals = [[1, 0, 0, 1], [0, 1, 1, 0], [0, 1, 1, 0], [1, 0, 0, 1]];
    for (r, row) in vals.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            let _ = write!(kmap, r#"<text x="{}" y="{}">{v}</text>"#, 95 + c * 50, 70 + r * 48);
        }
    }
    for (c, l) in ["00", "01", "11", "10"].iter().enumerate() {
        let _ = write!(kmap, r#"<text x="{}" y="30">{l}</text><text x="40" y="{}">{l}</text>"#, 95 + c * 50, 70 + c * 48);
    }
    kmap.push_str("</g></svg>");
    vec![("dfa", dfa), ("flow", flow), ("uml", uml), ("kmap", kmap)]
}

fn compile(world: &SpikeWorld) -> (f64, PagedDocument, usize) {
    let t = Instant::now();
    let res = typst::compile::<PagedDocument>(world);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let doc = match res.output {
        Ok(d) => d,
        Err(errs) => {
            for e in errs.iter().take(5) {
                eprintln!("error: {} {:?}", e.message, e.hints.iter().map(|h| h.v.to_string()).collect::<Vec<_>>());
            }
            panic!("document failed to compile");
        }
    };
    (ms, doc, res.warnings.len())
}

fn pdf(doc: &PagedDocument) -> (f64, Vec<u8>) {
    let t = Instant::now();
    let bytes = typst_pdf::pdf(doc, &typst_pdf::PdfOptions::default()).expect("pdf export");
    (t.elapsed().as_secs_f64() * 1e3, bytes)
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

fn main() {
    let args = parse_args();
    let t_proc = Instant::now();

    let (formulas, conv_ms, n_conv) = load_formulas(&args.corpus);

    let t0 = Instant::now();
    let fonts = load_fonts(&args.fonts);
    let world = SpikeWorld::new(args.root.clone(), None, fonts, "/main.typ");
    let world_ms = t0.elapsed().as_secs_f64() * 1e3;

    world.set_source_fresh("/ownconv-prelude.typ", ownconv::PRELUDE);
    world.set_source_fresh("/lecture.typ", TEMPLATE);
    for (name, svg) in diagrams() {
        world.set_source_fresh(&format!("/diagrams/{name}.svg"), &svg);
    }
    let pages: Vec<String> = (1..=PAGES - 1).map(|i| page(i, &formulas, 0)).collect();
    let change = args.change_page.clamp(1, PAGES - 1);
    // Every iteration gets a version of the page that was never compiled before (a real edit), so
    // comemo cannot answer it from its cache; the other 28 page files stay as they are.
    let edits: Vec<String> = (0..args.iters).map(|k| page(change, &formulas, k as u64 + 1)).collect();
    let single = args.layout == "single";
    if single {
        world.set_source("/main.typ", &main_single(&pages));
    } else {
        world.set_source("/main.typ", &main_files());
        for (i, p) in pages.iter().enumerate() {
            world.set_source(&format!("/pages/p{:02}.typ", i + 1), p);
        }
    }

    // Cold: first compile and first PDF in this process.
    let (cold_compile, doc, warnings) = compile(&world);
    let (cold_pdf, bytes) = pdf(&doc);
    let n_pages = doc.pages().len();
    if let Some(p) = &args.pdf_out {
        std::fs::write(p, &bytes).unwrap();
    }
    if let Some(dir) = &args.svg_dir {
        std::fs::create_dir_all(dir).unwrap();
        for &pg in &args.svg_pages {
            if let Some(page) = doc.pages().get(pg - 1) {
                std::fs::write(dir.join(format!("page-{pg:02}.svg")), typst_svg::svg(page, &Default::default())).unwrap();
            }
        }
    }
    typst::comemo::evict(10);

    // Warm: unchanged sources.
    let mut warm_c = vec![];
    let mut warm_p = vec![];
    for _ in 0..args.iters {
        let (c, d, _) = compile(&world);
        let (p, _) = pdf(&d);
        warm_c.push(c);
        warm_p.push(p);
        typst::comemo::evict(10);
    }

    // One changed page: a new version of page `change` per iteration.
    let mut chg_c = vec![];
    let mut chg_p = vec![];
    for text in &edits {
        if single {
            let mut ps = pages.clone();
            ps[change - 1] = text.clone();
            world.set_source("/main.typ", &main_single(&ps));
        } else {
            world.set_source(&format!("/pages/p{change:02}.typ"), text);
        }
        let (c, d, _) = compile(&world);
        let (p, _) = pdf(&d);
        assert_eq!(d.pages().len(), n_pages, "page count changed");
        chg_c.push(c);
        chg_p.push(p);
        typst::comemo::evict(10);
    }
    let tot = |c: &[f64], p: &[f64]| c.iter().zip(p).map(|(a, b)| a + b).collect::<Vec<f64>>();
    let mut warm_t = tot(&warm_c, &warm_p);
    let mut chg_t = tot(&chg_c, &chg_p);
    let out = json!({
        "layout": args.layout,
        "pages": n_pages,
        "pdf_bytes": bytes.len(),
        "warnings": warnings,
        "formulas_converted": n_conv,
        "ownconv_all_formulas_ms": conv_ms,
        "world_setup_ms": world_ms,
        "cold_compile_ms": cold_compile,
        "cold_pdf_ms": cold_pdf,
        "cold_total_ms": cold_compile + cold_pdf,
        "warm_compile_ms": warm_c,
        "warm_pdf_ms": warm_p,
        "warm_total_median_ms": median(&mut warm_t),
        "change_compile_ms": chg_c,
        "change_pdf_ms": chg_p,
        "change_total_median_ms": median(&mut chg_t),
        "process_ms": t_proc.elapsed().as_secs_f64() * 1e3,
    });
    println!("{out}");
}
