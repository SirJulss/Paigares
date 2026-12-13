//! # paigares-export
//!
//! Everything that leaves Paigares as a file (plan "Export", architecture §9):
//! - **One AST.** `assemble(blocks, readings, corrections, items)` builds the document that feeds
//!   both the preview model (KaTeX plus our own SVG) and every writer, so the preview always
//!   equals the export and never waits for TeX.
//! - **Writers:** the LaTeX project (`main.tex`, one file per section, only the packages used;
//!   compiles on Overleaf with pdfLaTeX and LuaLaTeX, no `fontspec`, `minted` or shell escape),
//!   Typst, Markdown and Anki later.
//! - **PDFs:** the study PDF through Typst in-process (a worker thread, 30 s deadline; formulas
//!   Typst rejects become KaTeX SVG and go to the review list), the handwriting PDF through
//!   krilla with slides as vector XObjects (port of 0.3 `inkpdf.js`), the hand-in PDF with the
//!   sheet header. The LaTeX PDF comes only from the sandboxed `latexd` container.
//! - **Diagrams** are graph JSON with SVG, TikZ and (v1.1) Mermaid renderers; `plotexpr` draws
//!   function graphs as SVG and `\addplot`.
//! - Unread ink is exported as vector ink, never dropped.
//!
//! The seams are [`Exporter`] and [`Typesetter`]. The LaTeX escaper in [`latex`] is fuzzed later.

pub mod latex;

use paigares_model::{CancelToken, DocId, SectionId};

/// An export format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    /// A single `.tex` file.
    Tex,
    /// The LaTeX project as a zip (Overleaf).
    TexZip,
    /// Typst source.
    Typst,
    /// Markdown, Obsidian style.
    Markdown,
    /// Anki deck (`.apkg`).
    Anki,
    /// Study PDF: typeset view with outline, diagrams, photos, slides.
    StudyPdf,
    /// Handwriting PDF: ink on paper.
    InkPdf,
    /// Hand-in PDF of an exercise sheet.
    SubmissionPdf,
    /// Archive: readable JSON per page, files and `.tex`; importable again.
    Archive,
}

impl ExportFormat {
    /// The file extension.
    pub const fn extension(self) -> &'static str {
        match self {
            ExportFormat::Tex => "tex",
            ExportFormat::TexZip | ExportFormat::Archive => "zip",
            ExportFormat::Typst => "typ",
            ExportFormat::Markdown => "md",
            ExportFormat::Anki => "apkg",
            ExportFormat::StudyPdf | ExportFormat::InkPdf | ExportFormat::SubmissionPdf => "pdf",
        }
    }

    /// The media type.
    pub const fn mime(self) -> &'static str {
        match self {
            ExportFormat::Tex => "application/x-tex",
            ExportFormat::TexZip | ExportFormat::Archive | ExportFormat::Anki => "application/zip",
            ExportFormat::Typst => "text/vnd.typst",
            ExportFormat::Markdown => "text/markdown",
            ExportFormat::StudyPdf | ExportFormat::InkPdf | ExportFormat::SubmissionPdf => {
                "application/pdf"
            }
        }
    }
}

/// A PDF engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EngineId {
    /// Typst in-process (every app and the server).
    Typst,
    /// Tectonic, the fallback if Typst fails the PDF spike.
    Tectonic,
    /// TeX Live in the `latexd` container (server only).
    TexContainer,
}

/// Paper for PDFs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PaperSize {
    /// A4.
    #[default]
    A4,
    /// US Letter.
    Letter,
    /// The width of a phone screen, one long page.
    Phone,
}

/// What to export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportSource<'a> {
    /// The course.
    pub notebook: DocId,
    /// The sections to include; empty means all.
    pub sections: &'a [SectionId],
}

/// How to export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ExportOptions {
    /// Paper size of PDFs.
    pub paper: PaperSize,
    /// Put the handwriting next to the typeset text.
    pub with_ink: bool,
}

/// Where an exporter writes its files (a zip, a directory, or one file).
pub trait ExportSink {
    /// Writes one file of the export.
    fn file(&mut self, path: &str, bytes: &[u8]) -> std::io::Result<()>;
}

/// What an export produced.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ExportReport {
    /// Files written.
    pub files: u32,
    /// Blocks exported as vector ink because they have no reading yet.
    pub unread_blocks: u32,
    /// Readings not checked by a person ("Erst prüfen" before handing in).
    pub unchecked_readings: u32,
}

/// Errors of an export.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    /// Writing the output failed.
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    /// The job was cancelled.
    #[error("the export was cancelled")]
    Cancelled,
    /// Typesetting failed.
    #[error("typesetting failed: {0}")]
    Typeset(#[from] TypesetError),
}

/// Input of a PDF engine: generated source, never user preambles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypesetDoc {
    /// The generated source (Typst or LaTeX, by engine).
    pub source: String,
}

/// PDF settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PdfOptions {
    /// Paper size.
    pub paper: PaperSize,
}

/// Errors of a PDF engine.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TypesetError {
    /// The engine rejected the source.
    #[error("the engine rejected the document: {0}")]
    Rejected(String),
    /// The engine ran past its deadline (30 s in-process, 60 s in `latexd`).
    #[error("the engine ran out of time")]
    Timeout,
    /// The job was cancelled.
    #[error("typesetting was cancelled")]
    Cancelled,
    /// The engine is not available here.
    #[error("the engine is not available")]
    Unavailable,
}

/// A PDF engine.
pub trait Typesetter: Send + Sync {
    /// Which engine this is.
    fn id(&self) -> EngineId;
    /// Renders a PDF.
    fn render(
        &self,
        doc: &TypesetDoc,
        opt: &PdfOptions,
        cancel: CancelToken,
    ) -> Result<Vec<u8>, TypesetError>;
}

/// A writer for one export format.
pub trait Exporter: Send + Sync {
    /// The format it writes.
    fn format(&self) -> ExportFormat;
    /// Exports `src` into `sink`.
    fn export(
        &self,
        src: &ExportSource<'_>,
        opt: &ExportOptions,
        sink: &mut dyn ExportSink,
    ) -> Result<ExportReport, ExportError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_have_extensions_and_types() {
        assert_eq!(ExportFormat::StudyPdf.extension(), "pdf");
        assert_eq!(ExportFormat::TexZip.mime(), "application/zip");
        assert_eq!(ExportFormat::Typst.extension(), "typ");
    }
}
