//! SP-PDF size probe. Usage: sizeprobe <input.txt> <output> [font dir]
//! Without features it only copies its input (the "app without a PDF engine" baseline). With
//! `typst` it typesets the input lines (each line a LaTeX formula when a converter is enabled) into
//! a PDF, so the linker keeps the whole PDF path.

#[cfg(feature = "typst")]
mod pdf {
    use spike_world::SpikeWorld;
    use typst_layout::PagedDocument;

    #[cfg(feature = "fonts")]
    const FONTS: &[&[u8]] = &[
        include_bytes!("../../../fonts/typst-assets-0.15.1/NewCM10-Regular.otf"),
        include_bytes!("../../../fonts/typst-assets-0.15.1/NewCM10-Bold.otf"),
        include_bytes!("../../../fonts/typst-assets-0.15.1/NewCM10-Italic.otf"),
        include_bytes!("../../../fonts/typst-assets-0.15.1/NewCM10-BoldItalic.otf"),
        include_bytes!("../../../fonts/typst-assets-0.15.1/NewCMMath-Regular.otf"),
        include_bytes!("../../../fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Regular.otf"),
        include_bytes!("../../../fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Bold.otf"),
        include_bytes!("../../../fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-Italic.otf"),
        include_bytes!("../../../fonts/atkinson-hyperlegible-mono/AtkinsonHyperlegibleMono-BoldItalic.otf"),
    ];

    #[cfg(feature = "mitex")]
    const MITEX_SCOPE: &[(&str, &str)] = &[
        ("/mitex/mod.typ", include_str!("../../../typst-root/mitex-scope-clean/mod.typ")),
        ("/mitex/prelude.typ", include_str!("../../../typst-root/mitex-scope-clean/prelude.typ")),
        ("/mitex/latex/standard.typ", include_str!("../../../typst-root/mitex-scope-clean/latex/standard.typ")),
        ("/xarrow-shim.typ", include_str!("../../../typst-root/xarrow-shim.typ")),
    ];

    fn tstr(s: &str) -> String {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
    }

    pub fn run(input: &str, out: &str, font_dir: Option<&str>) {
        #[cfg(feature = "fonts")]
        let fonts = {
            let _ = font_dir;
            spike_world::fonts_from_static(FONTS)
        };
        #[cfg(not(feature = "fonts"))]
        let fonts = {
            let dir = font_dir.expect("font directory argument");
            let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "otf")).collect();
            paths.sort();
            spike_world::load_fonts(&paths)
        };
        let world = SpikeWorld::new(".".into(), None, fonts, "/main.typ");
        let mut doc = String::from(
            "#set text(font: \"New Computer Modern\")\n#show math.equation: set text(font: \"New Computer Modern Math\")\n#show raw: set text(font: \"Atkinson Hyperlegible Mono\")\n",
        );
        #[cfg(feature = "ownconv")]
        {
            world.set_source("/ownconv-prelude.typ", ownconv::PRELUDE);
            doc.push_str("#import \"/ownconv-prelude.typ\": *\n");
        }
        #[cfg(feature = "mitex")]
        {
            for (p, t) in MITEX_SCOPE {
                world.set_source(p, t);
            }
            doc.push_str("#import \"/mitex/mod.typ\": mitex-scope\n");
        }
        for line in input.lines() {
            #[cfg(feature = "ownconv")]
            if let Ok(c) = ownconv::convert(line, true) {
                doc.push_str(&format!("$ {c} $\n"));
                continue;
            }
            #[cfg(feature = "mitex")]
            if let Ok(c) = mitex::convert_math(line, None) {
                doc.push_str(&format!("#math.equation(block: true, eval({}, mode: \"math\", scope: mitex-scope))\n", tstr(&c)));
                continue;
            }
            doc.push_str(&format!("#raw({})\n\n", tstr(line)));
        }
        world.set_source("/main.typ", &doc);
        let res = typst::compile::<PagedDocument>(&world);
        let document = res.output.expect("compile");
        let bytes = typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default()).expect("pdf");
        std::fs::write(out, &bytes).unwrap();
        #[cfg(feature = "svg")]
        std::fs::write(format!("{out}.svg"), typst_svg::svg(&document.pages()[0], &Default::default())).unwrap();
        eprintln!("{} pages, {} bytes", document.pages().len(), bytes.len());
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let input = std::fs::read_to_string(&a[1]).expect("input file");
    #[cfg(feature = "typst")]
    pdf::run(&input, &a[2], a.get(3).map(String::as_str));
    #[cfg(not(feature = "typst"))]
    {
        let out: String = input.lines().map(|l| format!("{}\n", l.trim_end())).collect();
        std::fs::write(&a[2], out).unwrap();
    }
}
