//! Compiles one Typst file (path inside the project root) and prints diagnostics; writes page 1 as SVG.
//! Usage: tcheck <root> <vpath> <out.svg> <font files...>
use spike_world::{SpikeWorld, load_fonts};
use typst_layout::PagedDocument;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let fonts = load_fonts(&a[4..]);
    let world = SpikeWorld::new(a[1].clone().into(), None, fonts, &a[2]);
    let res = typst::compile::<PagedDocument>(&world);
    for w in &res.warnings {
        println!("warning: {} {:?}", w.message, w.hints.iter().map(|h| h.v.to_string()).collect::<Vec<_>>());
    }
    match res.output {
        Ok(doc) => {
            println!("ok: {} pages", doc.pages().len());
            std::fs::write(&a[3], typst_svg::svg(&doc.pages()[0], &Default::default())).unwrap();
        }
        Err(errs) => {
            for e in errs {
                let range = typst::WorldExt::range(&world, e.span);
                let snippet = range.and_then(|r| {
                    let src = typst::World::source(&world, world.main_id()).ok()?;
                    src.text().get(r).map(str::to_string)
                });
                println!("error: {} at {:?} {:?}", e.message, snippet, e.hints.iter().map(|h| h.v.to_string()).collect::<Vec<_>>());
            }
        }
    }
}
