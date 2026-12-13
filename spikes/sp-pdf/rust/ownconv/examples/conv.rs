//! Prints the Typst code for a LaTeX formula: cargo run --example conv -- [--inline] '<latex>'
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let inline = a.iter().any(|x| x == "--inline");
    let src = a.iter().filter(|x| *x != "--inline").cloned().collect::<Vec<_>>().join(" ");
    match ownconv::convert(&src, !inline) {
        Ok(s) => println!("{s}"),
        Err(e) => println!("ERROR: {e}"),
    }
}
