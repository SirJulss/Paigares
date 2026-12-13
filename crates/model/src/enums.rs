//! The enums the plan names. Every enum serialises as `snake_case` strings (the action frequency
//! as its letter). Enums that synced data can carry accept unknown values from newer versions as
//! `Unknown` instead of failing, because additive changes never bump the schema.

use serde::{Deserialize, Serialize};

pub use paigares_ink::{HighlighterId, InkId, InputKind, Tool};

/// How often an action is used. The action registry places every control by its frequency:
/// at rest a screen shows only M and L actions; W and R live in menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Frequency {
    /// Several times a minute (switch pen, erase, undo).
    M,
    /// Every lecture (lasso, insert, view menu, back).
    L,
    /// Weekly (export, search on a large screen, hand in).
    W,
    /// Rarely (settings, pairing, trash).
    R,
}

impl Frequency {
    /// Whether a control of this frequency may stay on screen at rest (plan, P3).
    pub const fn visible_at_rest(self) -> bool {
        matches!(self, Frequency::M | Frequency::L)
    }
}

/// The type of a derived block. Blocks are computed by `paigares-geom` and never synced, but a
/// `type` correction names a block type, so newer types arrive as [`BlockType::Unknown`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum BlockType {
    /// A heading.
    Heading,
    /// Running text.
    Paragraph,
    /// A list.
    List,
    /// Text in a drawn frame (`tcolorbox`).
    Frame,
    /// A formula.
    Math,
    /// A chain of transformations (`align*`).
    Derivation,
    /// Definition (amsthm, numbered per section).
    Definition,
    /// Theorem (Satz).
    Theorem,
    /// Lemma.
    Lemma,
    /// Proof, including induction base, hypothesis and step.
    Proof,
    /// Example.
    Example,
    /// Remark.
    Remark,
    /// Matrix or system of equations.
    Matrix,
    /// Table.
    Table,
    /// Truth table.
    TruthTable,
    /// Grammar, regular expression or number-system notation.
    Grammar,
    /// Program code (Java, C, Python, Haskell, SQL, assembler).
    Code,
    /// Pseudocode (`algpseudocode`).
    Pseudocode,
    /// Finite automaton (TikZ `automata`).
    Automaton,
    /// Flowchart.
    Flowchart,
    /// UML class diagram.
    UmlClass,
    /// Tree.
    Tree,
    /// Graph, also Hasse diagrams and BDDs.
    Graph,
    /// Function plot.
    Plot,
    /// Photo, slide or other figure.
    Figure,
    /// Drawing kept as vector ink with its labels read.
    Sketch,
    /// A drawn horizontal rule.
    Rule,
    /// A label inside a diagram.
    Label,
    /// A block type from a newer version of Paigares.
    #[serde(other)]
    Unknown,
}

impl BlockType {
    /// Theorem-like environments, numbered per section.
    pub const fn is_environment(self) -> bool {
        matches!(
            self,
            BlockType::Definition
                | BlockType::Theorem
                | BlockType::Lemma
                | BlockType::Proof
                | BlockType::Example
                | BlockType::Remark
        )
    }

    /// Diagrams: graph JSON with SVG, TikZ and (later) Mermaid renderers.
    pub const fn is_diagram(self) -> bool {
        matches!(
            self,
            BlockType::Automaton
                | BlockType::Flowchart
                | BlockType::UmlClass
                | BlockType::Tree
                | BlockType::Graph
                | BlockType::Plot
        )
    }
}

/// The kind of a section in a course. The data model calls a section "Termin"; the UI always
/// names the kind ("Vorlesung 9", "Blatt 5").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum SectionKind {
    /// Lecture (Vorlesung).
    Lecture,
    /// Tutorial (Übung).
    Tutorial,
    /// Exercise sheet (Übungsblatt) with due date and hand-in.
    Sheet,
    /// Exam (Klausur).
    Exam,
}

/// The paper pattern of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum PaperPattern {
    /// 5 mm grid, the default.
    #[default]
    Grid,
    /// Lined.
    Lined,
    /// Dotted.
    Dotted,
    /// Blank.
    Blank,
}

/// The page format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum PaperFormat {
    /// A4 pages, appended as you write.
    #[default]
    A4,
    /// One endless page.
    Endless,
}

/// A private mark. Marks belong to the person who sets them and live in the private document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum MarkKind {
    /// ★ Wichtig (important).
    Star,
    /// ? Unklar (unclear).
    Question,
    /// ☐ Zu erledigen (to do).
    Todo,
}

/// A person's role in a course, held by the server only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Role {
    /// Besitzer: may share and delete.
    Owner,
    /// Kann bearbeiten.
    Editor,
    /// Kann ansehen.
    Viewer,
}

impl Role {
    /// Whether the role may send updates.
    pub const fn can_write(self) -> bool {
        matches!(self, Role::Owner | Role::Editor)
    }
}

/// What the web UI of the home server offers (`web.mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum WebMode {
    /// Only `/api/v1` for the apps.
    Off,
    /// Read, search and export.
    View,
    /// The full editor.
    Edit,
    /// Edit when the server reads handwriting (mode a), otherwise view. The default.
    #[default]
    Auto,
}

impl WebMode {
    /// The effective mode: resolves `Auto` by whether the server reads handwriting.
    pub const fn resolve(self, recognition: RecognitionMode) -> WebMode {
        match (self, recognition) {
            (WebMode::Auto, RecognitionMode::On) => WebMode::Edit,
            (WebMode::Auto, RecognitionMode::Off) => WebMode::View,
            (mode, _) => mode,
        }
    }
}

/// Whether the home server reads handwriting (`recognition.mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum RecognitionMode {
    /// Mode (b): the server only syncs. The default.
    #[default]
    Off,
    /// Mode (a): the server does everything, including reading.
    On,
}

/// The device setting "Handschrift lesen".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ReadingRoute {
    /// This device, then the home server, then a desktop with models on power.
    #[default]
    Auto,
    /// This device only.
    Device,
    /// The home server only.
    Server,
    /// Nobody reads; blocks wait.
    Off,
}

/// The role a core runs in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum CoreRole {
    /// Inside an app on a device.
    Device,
    /// Inside the home server.
    Hub,
}

/// Hardware a recognition backend runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Accel {
    /// CPU only: one job at a time.
    Cpu,
    /// Vulkan.
    Vulkan,
    /// CUDA.
    Cuda,
    /// Metal.
    Metal,
    /// OpenCL (Android).
    Opencl,
}

/// Optional server features reported in the capabilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Feature {
    /// Courses can be shared with other accounts.
    Sharing,
    /// Presence of other people on a page.
    Presence,
    /// Page versions.
    History,
    /// Server-side search.
    Search,
    /// Server backups.
    Backup,
    /// A feature from a newer server.
    #[serde(other)]
    Unknown,
}

/// The subject profile of a course (Fachprofil). It orders the "+" sheet, steers recognition and
/// sets the default code language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum Subject {
    /// Theoretical computer science.
    Thi,
    /// Algorithms and data structures.
    Algo,
    /// Logic.
    Logic,
    /// Computer architecture.
    Arch,
    /// Operating systems.
    Os,
    /// Databases.
    Db,
    /// Software engineering.
    Se,
    /// Networks.
    Net,
    /// Analysis (calculus).
    Analysis,
    /// Linear algebra.
    Linalg,
    /// Probability and statistics.
    Stoch,
    /// No specific profile.
    #[default]
    General,
    /// A profile from a newer version.
    #[serde(other)]
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json<T: Serialize>(v: &T) -> String {
        serde_json::to_string(v).unwrap()
    }

    #[test]
    fn serde_names() {
        assert_eq!(json(&Frequency::M), "\"M\"");
        assert_eq!(json(&BlockType::UmlClass), "\"uml_class\"");
        assert_eq!(json(&BlockType::TruthTable), "\"truth_table\"");
        assert_eq!(json(&SectionKind::Lecture), "\"lecture\"");
        assert_eq!(json(&InkId::Teal), "\"teal\"");
        assert_eq!(json(&Tool::Highlighter), "\"highlighter\"");
        assert_eq!(json(&WebMode::Auto), "\"auto\"");
    }

    #[test]
    fn unknown_values_from_newer_versions() {
        let b: BlockType = serde_json::from_str("\"karnaugh_map\"").unwrap();
        assert_eq!(b, BlockType::Unknown);
        let f: Feature = serde_json::from_str("\"live_strokes\"").unwrap();
        assert_eq!(f, Feature::Unknown);
    }

    #[test]
    fn frequency_rule() {
        assert!(Frequency::M.visible_at_rest());
        assert!(Frequency::L.visible_at_rest());
        assert!(!Frequency::W.visible_at_rest());
        assert!(!Frequency::R.visible_at_rest());
    }

    #[test]
    fn web_mode_auto_follows_recognition() {
        assert_eq!(WebMode::Auto.resolve(RecognitionMode::On), WebMode::Edit);
        assert_eq!(WebMode::Auto.resolve(RecognitionMode::Off), WebMode::View);
        assert_eq!(WebMode::Edit.resolve(RecognitionMode::Off), WebMode::Edit);
        assert_eq!(WebMode::default(), WebMode::Auto);
        assert_eq!(RecognitionMode::default(), RecognitionMode::Off);
    }

    #[test]
    fn roles_and_blocks() {
        assert!(Role::Editor.can_write());
        assert!(!Role::Viewer.can_write());
        assert!(BlockType::Lemma.is_environment());
        assert!(BlockType::Flowchart.is_diagram());
        assert!(!BlockType::Code.is_diagram());
    }
}
