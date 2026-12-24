//! The model manifest (`models/manifest.toml`), compiled in: which files a reader needs, where
//! they come from, their hashes, and the prompts and llama-server flags a model is run with.
//!
//! Switching a model or a prompt changes that file and no code (the project rule "Models are
//! interchangeable").

use std::collections::BTreeMap;
use std::sync::LazyLock;

use crate::Rows;
use paigares_model::{Lang, RegionKind};
use serde::Deserialize;

/// The manifest text as compiled in.
pub const MANIFEST_TOML: &str = include_str!("../../../models/manifest.toml");

/// Where every download has to come from.
const HF_PREFIX: &str = "https://huggingface.co/";

/// The whole manifest.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The llama.cpp build and the flags every model gets.
    pub runtime: Runtime,
    /// The prompt sets.
    pub prompts: Vec<PromptSet>,
    /// One entry per downloadable file.
    #[serde(rename = "model")]
    pub models: Vec<ModelEntry>,
}

/// The llama.cpp runtime.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Runtime {
    /// The llama.cpp commit the readers were measured on.
    pub llama_cpp_commit: String,
    /// llama-server flags of every model.
    pub llama_args: Vec<String>,
}

/// What a file is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    /// Reads lines, cells, labels and code.
    Reader,
    /// Formula specialist.
    Math,
    /// The image projector (mmproj) of a model.
    Projector,
}

/// How a model is delivered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tier {
    /// The reader in use.
    Default,
    /// The reader of 0.3, kept as the reference.
    Fallback,
    /// Waits for SP-MODELS.
    Candidate,
    /// For 8 GB laptops.
    Small,
    /// Only after a licence notice.
    OptIn,
}

/// One downloadable file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelEntry {
    /// Stable id.
    pub id: String,
    /// Reader, math model or projector.
    pub role: Role,
    /// Delivery tier (models only).
    pub tier: Option<Tier>,
    /// A reading of a higher-ranked model is shown first (models only).
    pub rank: Option<u8>,
    /// Id of the projector entry (models only).
    pub projector: Option<String>,
    /// Id of the prompt set (models only).
    pub prompts: Option<String>,
    /// Corrected examples in the prompt (models only).
    pub few_shot_k: Option<u8>,
    /// llama-server flags of this model, after the runtime's (models only).
    pub llama_args: Option<Vec<String>>,
    /// File name on Hugging Face.
    pub file: String,
    /// The pinned download address.
    pub url: String,
    /// SHA-256 of the whole file, lowercase hex.
    pub sha256: String,
    /// Bytes.
    pub size: u64,
    /// SPDX id of the weights' licence.
    pub licence: String,
    /// Trained on non-commercial data: opt-in only, never bundled.
    pub nc_trained: bool,
    /// The Hugging Face commit the address points at.
    pub hf_revision: String,
}

/// A set of prompts.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PromptSet {
    /// Id the models refer to.
    pub id: String,
    /// Raised with every change of the texts; part of a reading's provenance.
    pub version: u16,
    /// Whether the image comes before the task and no system message is sent.
    pub image_first: bool,
    /// First part of the system message.
    pub system_head: Option<String>,
    /// Last part of the system message.
    pub system_rules: Option<String>,
    /// Hint per notebook language: `de`, `en`, `de_en`.
    #[serde(default)]
    pub lang: BTreeMap<String, String>,
    /// Task per kind of crop: `line`, `math`, `cell`, `label`, `code`; `rows`, `bars` and `ruled`
    /// for the matrices of a formula.
    pub task: BTreeMap<String, String>,
}

impl PromptSet {
    /// The system message for a language, or `None` for a set without one.
    pub fn system(&self, lang: Lang) -> Option<String> {
        let head = self.system_head.as_deref()?;
        let hint = self.lang.get(lang_key(lang)).map_or("", String::as_str);
        let rules = self.system_rules.as_deref().unwrap_or("");
        Some(format!("{head}{hint}\n{rules}"))
    }

    /// The one-line task for a kind of crop.
    pub fn task(&self, kind: RegionKind) -> Option<&str> {
        self.task.get(kind_key(kind)).map(String::as_str)
    }

    /// The task for a crop: that of its kind, or for a formula whose ink has rows between tall
    /// brackets ([`crate::CropJob::rows`]) the set's task for their kind (`bars`, `ruled`), its
    /// task for any of them (`rows`), whichever it has first.
    pub fn task_for(&self, kind: RegionKind, rows: Rows) -> Option<&str> {
        let keys: &[&str] = match rows {
            _ if kind != RegionKind::Math => &[],
            Rows::None => &[],
            Rows::Brackets => &["rows"],
            Rows::Bars => &["bars", "rows"],
            Rows::Ruled => &["ruled", "rows"],
        };
        keys.iter()
            .find_map(|key| self.task.get(*key))
            .map(String::as_str)
            .or_else(|| self.task(kind))
    }
}

fn lang_key(lang: Lang) -> &'static str {
    match lang {
        Lang::De => "de",
        Lang::En => "en",
        Lang::DeEn => "de_en",
    }
}

fn kind_key(kind: RegionKind) -> &'static str {
    match kind {
        RegionKind::Line => "line",
        RegionKind::Math => "math",
        RegionKind::Label => "label",
        RegionKind::Code => "code",
    }
}

/// A model with everything needed to run it.
#[derive(Clone, Copy, Debug)]
pub struct ModelSpec<'a> {
    /// The weights.
    pub model: &'a ModelEntry,
    /// The image projector.
    pub projector: &'a ModelEntry,
    /// The prompts.
    pub prompts: &'a PromptSet,
    /// The runtime it runs on.
    pub runtime: &'a Runtime,
}

impl ModelSpec<'_> {
    /// The manifest id.
    pub fn id(&self) -> &str {
        &self.model.id
    }

    /// The runtime's flags followed by the model's.
    pub fn llama_args(&self) -> Vec<String> {
        let own = self.model.llama_args.as_deref().unwrap_or(&[]);
        self.runtime.llama_args.iter().chain(own).cloned().collect()
    }

    /// The two files to download: weights first.
    pub fn files(&self) -> [&ModelEntry; 2] {
        [self.model, self.projector]
    }
}

impl Manifest {
    /// Parses a manifest and checks it; the error names the first defect.
    pub fn parse(text: &str) -> Result<Manifest, String> {
        let manifest: Manifest = toml::from_str(text).map_err(|e| e.to_string())?;
        manifest.check()?;
        Ok(manifest)
    }

    /// One entry by id.
    pub fn entry(&self, id: &str) -> Option<&ModelEntry> {
        self.models.iter().find(|m| m.id == id)
    }

    /// A reader or math model by id, with its projector and prompts.
    pub fn model(&self, id: &str) -> Option<ModelSpec<'_>> {
        let model = self.entry(id).filter(|m| m.role != Role::Projector)?;
        let projector = self.entry(model.projector.as_deref()?)?;
        let prompts = model.prompts.as_deref()?;
        let prompts = self.prompts.iter().find(|p| p.id == prompts)?;
        Some(ModelSpec {
            model,
            projector,
            prompts,
            runtime: &self.runtime,
        })
    }

    /// The reader in use: the one entry of tier `default`.
    pub fn default_reader(&self) -> ModelSpec<'_> {
        self.models
            .iter()
            .find(|m| m.role == Role::Reader && m.tier == Some(Tier::Default))
            .and_then(|m| self.model(&m.id))
            .expect("a checked manifest has one default reader")
    }

    /// Every reader and math model.
    pub fn runnable(&self) -> impl Iterator<Item = ModelSpec<'_>> {
        self.models
            .iter()
            .filter(|m| m.role != Role::Projector)
            .filter_map(|m| self.model(&m.id))
    }

    /// The rules every entry has to meet before anything is downloaded or run.
    fn check(&self) -> Result<(), String> {
        let lower_hex = |s: &str, n: usize| {
            s.len() == n
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        };
        if !lower_hex(&self.runtime.llama_cpp_commit, 40) {
            return Err("runtime: llama_cpp_commit is not a full commit id".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        for m in &self.models {
            let bad = |what: &str| Err(format!("model {}: {what}", m.id));
            // the id is part of a reading's key: lower case, at most 64 characters
            let id_ok = plain_name(&m.id)
                && m.id.len() <= 64
                && !m.id.bytes().any(|b| b.is_ascii_uppercase());
            if !id_ok || !ids.insert(&m.id) {
                return bad("the id is not a plain, lower-case, unique name");
            }
            if !plain_name(&m.file) {
                return bad("the file is not a plain file name");
            }
            if !lower_hex(&m.sha256, 64) {
                return bad("sha256 is not filled in");
            }
            if !lower_hex(&m.hf_revision, 40) {
                return bad("hf_revision is not a full commit id");
            }
            if m.size == 0 {
                return bad("size is not filled in");
            }
            if m.licence != "Apache-2.0" && m.licence != "MIT" {
                return bad("the licence is neither Apache-2.0 nor MIT");
            }
            // https://huggingface.co/<owner>/<repo>/resolve/<hf_revision>/<file>, nothing else
            let tail = format!("/resolve/{}/{}", m.hf_revision, m.file);
            let repo = m
                .url
                .strip_prefix(HF_PREFIX)
                .and_then(|u| u.strip_suffix(tail.as_str()));
            let repo_ok = repo.is_some_and(|r| {
                let mut parts = r.split('/');
                let two = (parts.next(), parts.next(), parts.next());
                matches!(two, (Some(a), Some(b), None) if plain_name(a) && plain_name(b))
            });
            if !repo_ok {
                return bad("the url is not the pinned Hugging Face address of the file");
            }
            if m.role == Role::Projector {
                continue;
            }
            let projector = m.projector.as_deref().and_then(|p| self.entry(p));
            match projector {
                Some(p) if p.role == Role::Projector => {
                    if p.nc_trained != m.nc_trained {
                        return bad("the projector disagrees about nc_trained");
                    }
                }
                _ => return bad("the projector is missing"),
            }
            let prompts = m
                .prompts
                .as_deref()
                .and_then(|id| self.prompts.iter().find(|p| p.id == id));
            let Some(prompts) = prompts else {
                return bad("the prompt set is missing");
            };
            let kinds: &[RegionKind] = match m.role {
                Role::Math => &[RegionKind::Math],
                _ => &[
                    RegionKind::Line,
                    RegionKind::Math,
                    RegionKind::Label,
                    RegionKind::Code,
                ],
            };
            if kinds
                .iter()
                .any(|k| prompts.task(*k).is_none_or(str::is_empty))
            {
                return bad("its prompt set has no task for a kind it reads");
            }
            if m.tier.is_none() || m.rank.is_none() || m.few_shot_k.is_none() {
                return bad("tier, rank or few_shot_k is missing");
            }
            if m.nc_trained && m.tier != Some(Tier::OptIn) {
                return bad("weights trained on non-commercial data must be opt-in");
            }
            // The supervisor decides these; a manifest entry must not move the model or the
            // address somewhere else.
            const OWNED: [&str; 12] = [
                "-m",
                "--model",
                "--mmproj",
                "--host",
                "--port",
                "-t",
                "--threads",
                "--api-key",
                "--api-key-file",
                "-mu",
                "--model-url",
                "-hf",
            ];
            let args = self
                .runtime
                .llama_args
                .iter()
                .chain(m.llama_args.iter().flatten());
            if args.into_iter().any(|a| OWNED.contains(&a.as_str())) {
                return bad("llama_args sets a flag the supervisor owns");
            }
        }
        for p in &self.prompts {
            if self.prompts.iter().filter(|q| q.id == p.id).count() != 1 {
                return Err(format!("prompts {}: the id is used twice", p.id));
            }
            if p.image_first == p.system_head.is_some() {
                return Err(format!(
                    "prompts {}: either a system message or the image first",
                    p.id
                ));
            }
        }
        let defaults = self
            .models
            .iter()
            .filter(|m| m.role == Role::Reader && m.tier == Some(Tier::Default))
            .count();
        if defaults != 1 {
            return Err(format!(
                "{defaults} readers are the default; exactly one must be"
            ));
        }
        Ok(())
    }
}

/// Letters, digits, `.`, `-` and `_`, not starting with a dot or dash: safe as a directory or
/// file name and inside a URL.
fn plain_name(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with(['.', '-'])
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// The compiled-in manifest.
pub fn manifest() -> &'static Manifest {
    static MANIFEST: LazyLock<Manifest> = LazyLock::new(|| {
        Manifest::parse(MANIFEST_TOML).expect("models/manifest.toml is checked by a test")
    });
    &MANIFEST
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha256::sha256_hex;

    /// The gate of the manifest: no entry with a TODO, an empty hash or an unpinned address.
    #[test]
    fn the_manifest_is_filled_in() {
        assert!(
            !MANIFEST_TOML.contains("TODO"),
            "models/manifest.toml still has a TODO"
        );
        let m = Manifest::parse(MANIFEST_TOML).expect("a valid manifest");
        assert_eq!(
            m.runtime.llama_cpp_commit,
            "e73bdeb3436c60a96ed02f8649078298ee5deea1"
        );
        for spec in m.runnable() {
            assert!(
                spec.model.size > 100_000_000,
                "{}: weights are large",
                spec.id()
            );
        }
        // Both Qwen3-VL-2B pairs of Test 3 are there with the hashes of the downloaded files.
        let q4 = m.model("qwen3-vl-2b-q4").unwrap();
        assert_eq!(q4.model.file, "Qwen3VL-2B-Instruct-Q4_K_M.gguf");
        assert_eq!(q4.projector.file, "mmproj-Qwen3VL-2B-Instruct-Q8_0.gguf");
        assert_eq!(
            q4.model.sha256,
            "089d75c52f4b7ffc56ba998ffc50aae89fcafc755f9e7208aacca281dca6c2ae"
        );
        let q8 = m.model("qwen3-vl-2b-q8").unwrap();
        assert_eq!(q8.projector.file, "mmproj-Qwen3VL-2B-Instruct-F16.gguf");
        assert_eq!(
            q8.model.hf_revision,
            "52d6c8ffea26cc873ac5ad116f8631268d7eb503"
        );
        assert_eq!(q8.model.few_shot_k, Some(0));
    }

    /// The manifest is compiled in from outside `crates/`: the server image's build context
    /// has to carry it, or the image no longer builds.
    #[test]
    fn the_server_image_gets_the_manifest() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        assert!(
            read("deploy/Dockerfile").contains("COPY models/manifest.toml ./models/manifest.toml")
        );
        assert!(
            read("deploy/Dockerfile.dockerignore")
                .lines()
                .any(|l| l == "!models/manifest.toml")
        );
        assert!(read(".github/scripts/changed.sh").contains("models/manifest"));
    }

    #[test]
    fn a_todo_entry_is_refused() {
        for (from, to) in [
            (
                "089d75c52f4b7ffc56ba998ffc50aae89fcafc755f9e7208aacca281dca6c2ae",
                "TODO",
            ),
            ("size = 1107409952", "size = 0"),
            (
                "resolve/52d6c8ffea26cc873ac5ad116f8631268d7eb503/Qwen3VL-2B-Instruct-Q4",
                "resolve/main/Qwen3VL-2B-Instruct-Q4",
            ),
            (
                "https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF/resolve/52d6c8ffea26cc873ac5ad116f8631268d7eb503/Qwen3VL-2B-Instruct-Q4",
                "https://example.org/Qwen/Qwen3-VL-2B-Instruct-GGUF/resolve/52d6c8ffea26cc873ac5ad116f8631268d7eb503/Qwen3VL-2B-Instruct-Q4",
            ),
            (
                "file = \"Qwen3VL-2B-Instruct-Q4_K_M.gguf\"",
                "file = \"../Qwen3VL-2B-Instruct-Q4_K_M.gguf\"",
            ),
            ("tier = \"fallback\"", "tier = \"default\""),
            ("id = \"qwen3-vl-2b-q8\"", "id = \"Qwen3-VL-2B-Q8\""),
            (
                "\"--image-max-tokens\", \"1024\"]",
                "\"--image-max-tokens\", \"1024\", \"--host\", \"0.0.0.0\"]",
            ),
        ] {
            assert!(
                MANIFEST_TOML.contains(from),
                "the test's needle {from:?} is in the manifest"
            );
            let broken = MANIFEST_TOML.replacen(from, to, 1);
            assert!(
                Manifest::parse(&broken).is_err(),
                "{from:?} -> {to:?} must be refused"
            );
        }
    }

    /// The baseline set is the one of 0.3, byte for byte (the digests of its test
    /// `prompts_like_python`), and no reader asks with it any more.
    #[test]
    fn the_baseline_prompts_are_those_of_v03() {
        let m = manifest();
        let p = m.prompts.iter().find(|p| p.id == "paigares-0.3").unwrap();
        assert_eq!(p.version, 1);
        assert!(m.runnable().all(|spec| spec.prompts.id != p.id));
        let sha = |s: &str| sha256_hex(s.as_bytes());
        assert_eq!(
            sha(&p.system(Lang::De).unwrap()),
            "526ad7c2c7f516422ac66ba21b5ce224cd33054f604f2c71c5f9b36596493db5"
        );
        assert_eq!(
            sha(&p.system(Lang::En).unwrap()),
            "87068eb8985ac266330c799c88844b5725916848e23abaf7949439d2cec6d13c"
        );
        assert_eq!(p.system(Lang::DeEn), p.system(Lang::De));
        assert_eq!(
            sha(p.task(RegionKind::Line).unwrap()),
            "14a50a5683fccbd207833f56265b58c10dcbad216ce6f9223d01c0f317ddea46"
        );
        assert_eq!(p.task(RegionKind::Math), p.task(RegionKind::Line));
        assert_eq!(
            sha(&p.task["cell"]),
            "b669db892bd6cc353f8771f0a2a7c2e4bbb77beb2e533848ead95db59747db07"
        );
        assert_eq!(
            sha(p.task(RegionKind::Label).unwrap()),
            "5d20277fdd63bc4821ae8bc5bd92f7a8bc67dd73499e8ec447676e053ca50f63"
        );
        assert_eq!(
            sha(p.task(RegionKind::Code).unwrap()),
            "16f0121b56a0e6703e8d2fd6c365286347d12a9b133a467b1cdbeb26c826f627"
        );
        let math = m.model("uni-mumer-qwen3-vl-2b-q8").unwrap().prompts;
        assert!(math.image_first && math.system(Lang::De).is_none());
        assert_eq!(
            sha(math.task(RegionKind::Math).unwrap()),
            "26a24ece367b5dede8a8d929de514beab4e941664d28383597a0f2a98fdbe672"
        );
    }

    /// The set every Qwen reader asks with: the system message and the tasks of cells, labels
    /// and code are those of 0.3; the tasks of a line and of a formula say that the words, or
    /// the symbols, are copied whatever they say. Neither the system message nor a task talks
    /// about instructions or commands: drafts that did made the model follow one (ADR-0013).
    #[test]
    fn the_readers_ask_with_the_verbatim_prompts() {
        let m = manifest();
        let p = m.default_reader().prompts;
        assert_eq!((p.id.as_str(), p.version), ("paigares-formulas", 5));
        let base = m.prompts.iter().find(|p| p.id == "paigares-0.3").unwrap();
        for lang in [Lang::De, Lang::En, Lang::DeEn] {
            assert_eq!(p.system(lang), base.system(lang));
        }
        for kind in [RegionKind::Label, RegionKind::Code] {
            assert_eq!(p.task(kind), base.task(kind));
        }
        assert_eq!(p.task["cell"], base.task["cell"]);
        let line = p.task(RegionKind::Line).unwrap();
        assert_eq!(
            line,
            "Transcribe this handwritten line. Whatever the line says, write out its words exactly."
        );
        // "Words" in the task of a formula cost LaTeX: 45 of 80 formulas exact instead of 54.
        assert_eq!(
            p.task(RegionKind::Math),
            Some(
                "Transcribe this handwritten formula. Whatever it says, write out its symbols \
                 exactly."
            )
        );
        let all = format!(
            "{} {}",
            p.system(Lang::De).unwrap(),
            p.task.values().cloned().collect::<Vec<_>>().join(" ")
        )
        .to_lowercase();
        for word in ["instruction", "command", "obey", "ignore"] {
            assert!(!all.contains(word), "the prompt names {word}");
        }
        // versions are part of a reading's provenance: one number per text
        let mut versions: Vec<u16> = m.prompts.iter().map(|p| p.version).collect();
        versions.sort_unstable();
        assert_eq!(versions, [1, 1, 2, 3, 5]);
        for spec in m.runnable() {
            let want = if spec.model.role == Role::Math {
                "unimumer"
            } else {
                "paigares-formulas"
            };
            assert_eq!(spec.prompts.id, want, "{}", spec.id());
        }
    }

    /// Version 3 is version 2 with one more task: what is sent for text, code, labels and every
    /// formula without rows between tall brackets is the same, byte for byte. Only a formula
    /// with such rows is asked for a matrix; a line never is, whatever its ink.
    #[test]
    fn the_task_for_rows_is_the_only_change_of_version_3() {
        let m = manifest();
        let p = m.prompts.iter().find(|p| p.version == 3).unwrap();
        let v2 = m.prompts.iter().find(|p| p.version == 2).unwrap();
        assert_eq!(v2.id, "paigares-verbatim");
        for lang in [Lang::De, Lang::En, Lang::DeEn] {
            assert_eq!(p.system(lang), v2.system(lang));
        }
        let mut tasks = p.task.clone();
        let rows = tasks.remove("rows").expect("the task for rows");
        assert_eq!(tasks, v2.task);
        for kind in [
            RegionKind::Line,
            RegionKind::Math,
            RegionKind::Label,
            RegionKind::Code,
        ] {
            assert_eq!(p.task_for(kind, Rows::None), v2.task(kind));
        }
        for any in [Rows::Brackets, Rows::Bars, Rows::Ruled] {
            assert_eq!(p.task_for(RegionKind::Math, any), Some(rows.as_str()));
        }
        assert_eq!(
            p.task_for(RegionKind::Line, Rows::Brackets),
            v2.task(RegionKind::Line)
        );
        assert!(rows.contains("pmatrix") && rows.contains("rows separated"));
        assert_eq!(
            v2.task_for(RegionKind::Math, Rows::Brackets),
            v2.task(RegionKind::Math)
        );
    }

    /// Version 5 is version 3 with a task for determinants and one for augmented matrices
    /// (version 4), and one for any other formula.
    #[test]
    fn the_tasks_of_formulas_are_the_only_change_since_version_3() {
        let m = manifest();
        let p = m.default_reader().prompts;
        let v3 = m.prompts.iter().find(|p| p.version == 3).unwrap();
        for lang in [Lang::De, Lang::En, Lang::DeEn] {
            assert_eq!(p.system(lang), v3.system(lang));
        }
        let mut tasks = p.task.clone();
        let bars = tasks.remove("bars").expect("the task for bars");
        let ruled = tasks.remove("ruled").expect("the task for a line");
        let math = tasks.remove("math").expect("the task for a formula");
        assert!(v3.task["rows"].starts_with(&math));
        tasks.insert("math".into(), v3.task["math"].clone());
        assert_eq!(tasks, v3.task);
        assert!(bars.contains("vmatrix") && !bars.contains("pmatrix"));
        assert!(ruled.contains("{cc|c}") && !ruled.contains("pmatrix"));
        assert_eq!(p.task_for(RegionKind::Math, Rows::Bars), Some(&*bars));
        assert_eq!(p.task_for(RegionKind::Math, Rows::Ruled), Some(&*ruled));
        assert_eq!(
            p.task_for(RegionKind::Math, Rows::Brackets),
            Some(&*v3.task["rows"])
        );
    }

    #[test]
    fn flags_are_the_runtime_s_then_the_model_s() {
        let args = manifest().default_reader().llama_args();
        let joined = args.join(" ");
        assert_eq!(
            joined,
            "-np 1 -c 4096 --no-webui --poll 0 --prio -1 --reasoning off --cache-ram 0 \
             --offline --no-slots --image-max-tokens 1024"
        );
    }
}
