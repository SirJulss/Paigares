//! Mutation smoke test for the own converter (not a coverage-guided fuzzer).
//! Usage: fuzzlite <corpus.jsonl> <iterations> <seed>
//! Mutates KaTeX-accepted corpus formulas (delete, insert, duplicate, swap, inject TeX/Typst
//! syntax) and checks: no panic, and every `#` in the output begins one of the code forms the
//! converter itself writes (#h(, #none, #true, #left, #right, #text(, #pg..., #box(...), so input
//! can never reach Typst code mode.
use std::io::BufRead;
use std::panic::{AssertUnwindSafe, catch_unwind};

const ALLOWED: &[&str] = &[
    "#h(", "#none", "#true", "#left", "#right", "#text(", "#pgarray(", "#pgaligned(", "#pgboxed(", "#pgrule(", "#pghide(",
    "#pglap(", "#box(", "#strike(", "#scale(", "#(100%", "#(stroke:", "#(", "#1em", "#0.1em", "#1.2em", "#1.8em", "#2.4em", "#3em",
    "#100%",
];
const INJECT: &[&str] = &[
    "#", "#import \"x\"", "$", "\\", "{", "}", "&", "\\\\", "^", "_", "\"", "//", "/*", "*/", "#read(\"/etc/passwd\")", "\\begin{array}{c|c}",
    "\\end{array}", "\\left(", "\\right)", "\\def\\x#1{#1#1}\\x", "\\newcommand{\\y}[1]{\\y{#1}}\\y{a}", "\\text{#eval}", "\\verb|#x|", "@", "`",
    "\u{0}", "\u{202e}", "\\color{#ff0000}", "\\rule{1em}{2em}", "\\hspace{-1e9em}", "%",
];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let iters: usize = a[2].parse().unwrap();
    let mut rng = Rng(a[3].parse::<u64>().unwrap() | 1);
    let mut seeds = Vec::new();
    for line in std::io::BufReader::new(std::fs::File::open(&a[1]).unwrap()).lines() {
        let line = line.unwrap();
        if line.contains("\"katex_ok\":true") {
            let start = line.find("\"latex\":").unwrap() + 8;
            let v: String = line[start..].to_string();
            // crude JSON string extraction is enough here: parse with a tiny unescaper
            let mut s = String::new();
            let mut it = v.chars().skip(1);
            while let Some(c) = it.next() {
                match c {
                    '"' => break,
                    '\\' => match it.next() {
                        Some('n') => s.push('\n'),
                        Some('t') => s.push('\t'),
                        Some('u') => {
                            let h: String = it.by_ref().take(4).collect();
                            s.push(char::from_u32(u32::from_str_radix(&h, 16).unwrap_or(63)).unwrap_or('?'));
                        }
                        Some(o) => s.push(o),
                        None => break,
                    },
                    c => s.push(c),
                }
            }
            seeds.push(s);
        }
    }
    let (mut ok, mut errs, mut panics, mut bad_hash) = (0usize, 0usize, 0usize, 0usize);
    let mut examples = Vec::new();
    let mut slowest = (0.0f64, String::new());
    for _ in 0..iters {
        let mut s: Vec<char> = seeds[rng.below(seeds.len())].chars().collect();
        for _ in 0..1 + rng.below(4) {
            let pos = rng.below(s.len() + 1);
            match rng.below(5) {
                0 if !s.is_empty() => {
                    s.remove(pos.min(s.len() - 1));
                }
                1 => {
                    let ins: Vec<char> = INJECT[rng.below(INJECT.len())].chars().collect();
                    s.splice(pos..pos, ins);
                }
                2 if !s.is_empty() => {
                    let end = (pos + rng.below(12)).min(s.len());
                    let piece: Vec<char> = s[pos.min(end)..end].to_vec();
                    s.splice(pos.min(end)..pos.min(end), piece);
                }
                3 if s.len() > 1 => {
                    let p = pos.min(s.len() - 2);
                    s.swap(p, p + 1);
                }
                _ => {
                    let c = char::from_u32(32 + rng.below(95) as u32).unwrap();
                    s.insert(pos, c);
                }
            }
        }
        let input: String = s.into_iter().collect();
        let display = rng.below(2) == 0;
        let t = std::time::Instant::now();
        let result = catch_unwind(AssertUnwindSafe(|| ownconv::convert(&input, display)));
        let ms = t.elapsed().as_secs_f64() * 1e3;
        if ms > slowest.0 {
            slowest = (ms, input.clone());
        }
        match result {
            Err(_) => {
                panics += 1;
                if examples.len() < 5 {
                    examples.push(format!("PANIC {input:?}"));
                }
            }
            Ok(Err(_)) => errs += 1,
            Ok(Ok(out)) => {
                ok += 1;
                // Walk the output outside Typst string literals; every `#` there must start a form
                // the converter writes itself (an allowed name, a number, or a parenthesised value).
                let b: Vec<char> = out.chars().collect();
                let (mut i, mut in_str) = (0usize, false);
                while i < b.len() {
                    let c = b[i];
                    if in_str {
                        if c == '\\' {
                            i += 2;
                            continue;
                        }
                        if c == '"' {
                            in_str = false;
                        }
                    } else if c == '\\' {
                        i += 2;
                        continue;
                    } else if c == '"' {
                        in_str = true;
                    } else if c == '#' {
                        let rest: String = b[i..].iter().take(16).collect();
                        let next = b.get(i + 1).copied().unwrap_or(' ');
                        if !(next.is_ascii_digit() || next == '(' || ALLOWED.iter().any(|a| rest.starts_with(a))) {
                            bad_hash += 1;
                            if examples.len() < 5 {
                                examples.push(format!("BAD # in {out:?} from {input:?}"));
                            }
                            break;
                        }
                    }
                    i += 1;
                }
            }
        }
    }
    println!("{{\"iterations\": {iters}, \"converted\": {ok}, \"rejected\": {errs}, \"panics\": {panics}, \"outputs_with_unexpected_hash\": {bad_hash}, \"slowest_ms\": {:.3}}}", slowest.0);
    eprintln!("slowest input ({:.3} ms): {:?}", slowest.0, slowest.1.chars().take(200).collect::<String>());
    for e in examples {
        eprintln!("{e}");
    }
}
