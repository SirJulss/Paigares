//! Native and wasm32 give identical output: the digest of the whole pipeline over generated
//! strokes equals the values in `tests/golden/pipeline-digests.txt` on this build, and
//! `packages/ink/src/wasm/determinism.test.ts` holds the wasm32 build to the same file.
//!
//! A change of a digest means that stored strokes would look different, or that an eraser or
//! lasso would decide differently, on builds before and after the change. That needs a new
//! render profile, or a deliberate new line here with the reason in the commit.
//! `PAIGARES_BLESS=1 cargo test -p paigares-ink --test determinism` rewrites the file.

use std::fmt::Write as _;
use std::path::PathBuf;

use paigares_ink::selftest::digest;

/// Seed and rounds per line; 24 strokes per round.
const CASES: [(u32, u32); 4] = [(1, 40), (2, 40), (20_261_213, 80), (4_294_967_295, 40)];

fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/pipeline-digests.txt")
}

fn render() -> String {
    let mut out = String::from(
        "# seed rounds digest: paigares_ink::selftest::digest, the same on every platform\n",
    );
    for (seed, rounds) in CASES {
        writeln!(out, "{seed} {rounds} {:016x}", digest(seed, rounds)).unwrap();
    }
    out
}

#[test]
fn pipeline_digests_match_the_golden_file() {
    let now = render();
    if std::env::var_os("PAIGARES_BLESS").is_some() {
        std::fs::write(golden(), &now).unwrap();
    }
    let want = std::fs::read_to_string(golden()).unwrap_or_default();
    assert_eq!(
        now, want,
        "the pipeline's output changed; see the top of this file"
    );
}
