//! The enums the plan names. Every enum serialises as `snake_case` strings (the action frequency
//! as its letter). Enums that synced data can carry accept unknown values from newer versions as
//! `Unknown` instead of failing, because additive changes never bump the schema.

use serde::{Deserialize, Serialize};

pub use paigares_ink::{HighlighterId, InkId, InputKind, Tool};

/// How often an action is used. The action registry places every control by its frequency:
/// at rest a screen shows only M and L actions; W and R live in menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum CoreRole {
    /// Inside an app on a device.
    Device,
    /// Inside the home server.
    Hub,
}

/// Hardware a recognition backend runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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

/// What kind of crop a region is read as. The code ([`RegionKind::code`]) is part of the region
/// input hash, so a value never changes its number. The enum is closed on purpose: a reading
/// with a kind this build does not know is a reading of a newer format version
/// ([`crate::reading::ReadingV1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[repr(u8)]
pub enum RegionKind {
    /// A line of text.
    Line = 0,
    /// A formula.
    Math = 1,
    /// A label inside a diagram.
    Label = 2,
    /// A line or block of code.
    Code = 3,
}

impl RegionKind {
    /// The byte the region hash takes.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// The language a region is read in: the course's `lang` (architecture §4.2). Its code
/// ([`Lang::code`]) is part of the region input hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[repr(u8)]
pub enum Lang {
    /// German.
    #[serde(rename = "de")]
    De = 0,
    /// English.
    #[serde(rename = "en")]
    En = 1,
    /// German and English mixed.
    #[serde(rename = "de+en")]
    DeEn = 2,
}

impl Lang {
    /// The byte the region hash takes.
    pub const fn code(self) -> u8 {
        self as u8
    }
}

/// An export format. Test 3 offers the study PDF, the handwriting PDF, PNG images and the LaTeX
/// project (`docs/screens/export.md`); the others follow with their features.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ExportFormat {
    /// A single `.tex` file.
    Tex,
    /// The LaTeX project as a zip (Overleaf): `main.tex` and one file per lecture.
    TexZip,
    /// Typst source.
    Typst,
    /// Markdown, Obsidian style.
    Markdown,
    /// Anki deck (`.apkg`).
    Anki,
    /// Study PDF (Lern-PDF): the typeset view with outline, diagrams, photos, slides; unread and
    /// unchecked blocks as vector ink.
    #[default]
    StudyPdf,
    /// Handwriting PDF: ink on its paper, slides underneath.
    InkPdf,
    /// Images: each page as the handwriting PDF draws it, one PNG per page at 200 dpi; several
    /// pages come as one zip.
    Png,
    /// Hand-in PDF of an exercise sheet.
    SubmissionPdf,
    /// Archive: readable JSON per page, files and `.tex`; importable again.
    Archive,
}

impl ExportFormat {
    /// The file extension of one exported file. Several PNG pages travel as a zip
    /// ([`ExportFormat::file_extension`]).
    pub const fn extension(self) -> &'static str {
        match self {
            ExportFormat::Tex => "tex",
            ExportFormat::TexZip | ExportFormat::Archive => "zip",
            ExportFormat::Typst => "typ",
            ExportFormat::Markdown => "md",
            ExportFormat::Anki => "apkg",
            ExportFormat::Png => "png",
            ExportFormat::StudyPdf | ExportFormat::InkPdf | ExportFormat::SubmissionPdf => "pdf",
        }
    }

    /// The extension of the file an export of `pages` pages writes: `zip` for more than one
    /// PNG, otherwise [`ExportFormat::extension`].
    pub const fn file_extension(self, pages: u32) -> &'static str {
        match self {
            ExportFormat::Png if pages > 1 => "zip",
            other => other.extension(),
        }
    }

    /// The media type of one exported file.
    pub const fn mime(self) -> &'static str {
        match self {
            ExportFormat::Tex => "application/x-tex",
            ExportFormat::TexZip | ExportFormat::Archive | ExportFormat::Anki => "application/zip",
            ExportFormat::Typst => "text/vnd.typst",
            ExportFormat::Markdown => "text/markdown",
            ExportFormat::Png => "image/png",
            ExportFormat::StudyPdf | ExportFormat::InkPdf | ExportFormat::SubmissionPdf => {
                "application/pdf"
            }
        }
    }

    /// Whether the format shows readings: unchecked ones then appear as handwriting, and the
    /// export surface warns about them.
    pub const fn is_typeset(self) -> bool {
        !matches!(
            self,
            ExportFormat::InkPdf | ExportFormat::Png | ExportFormat::Archive
        )
    }
}

/// The Reinschrift panel of the editor (`docs/screens/latex-panel.md`): the plan's views
/// Handschrift, Beides and Reinschrift. A device setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TypesetView {
    /// Not chosen yet: the UI starts from the plan's table (Handschrift on a tablet held
    /// upright, Beides from 840 dp).
    #[default]
    Auto,
    /// Handschrift: the panel is closed.
    Closed,
    /// Beides: the panel is open beside the page.
    Open,
    /// Reinschrift: the panel in Vollbild.
    Full,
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
        assert_eq!(json(&RegionKind::Math), "\"math\"");
        assert_eq!(json(&Lang::DeEn), "\"de+en\"");
        assert_eq!(json(&ExportFormat::StudyPdf), "\"study_pdf\"");
        assert_eq!(json(&ExportFormat::TexZip), "\"tex_zip\"");
        assert_eq!(json(&TypesetView::Full), "\"full\"");
    }

    #[test]
    fn unknown_values_from_newer_versions() {
        let b: BlockType = serde_json::from_str("\"karnaugh_map\"").unwrap();
        assert_eq!(b, BlockType::Unknown);
        let f: Feature = serde_json::from_str("\"live_strokes\"").unwrap();
        assert_eq!(f, Feature::Unknown);
    }

    /// The codes feed the region hash: they are fixed for good.
    #[test]
    fn region_codes_never_change() {
        let kinds = [
            RegionKind::Line,
            RegionKind::Math,
            RegionKind::Label,
            RegionKind::Code,
        ];
        assert_eq!(kinds.map(RegionKind::code), [0, 1, 2, 3]);
        assert_eq!([Lang::De, Lang::En, Lang::DeEn].map(Lang::code), [0, 1, 2]);
        assert!(serde_json::from_str::<RegionKind>("\"chart\"").is_err());
    }

    #[test]
    fn export_formats() {
        assert_eq!(ExportFormat::default(), ExportFormat::StudyPdf);
        assert_eq!(ExportFormat::StudyPdf.extension(), "pdf");
        assert_eq!(ExportFormat::TexZip.mime(), "application/zip");
        assert_eq!(ExportFormat::Typst.extension(), "typ");
        assert_eq!(ExportFormat::Png.file_extension(1), "png");
        assert_eq!(ExportFormat::Png.file_extension(3), "zip");
        assert_eq!(ExportFormat::InkPdf.file_extension(3), "pdf");
        assert_eq!(ExportFormat::Png.mime(), "image/png");
        assert!(ExportFormat::StudyPdf.is_typeset() && ExportFormat::TexZip.is_typeset());
        assert!(!ExportFormat::Png.is_typeset() && !ExportFormat::InkPdf.is_typeset());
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
