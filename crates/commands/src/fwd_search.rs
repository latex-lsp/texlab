use std::{path::PathBuf, process::Stdio};

use anyhow::Result;
use base_db::{
    Document, Workspace,
    deps::{self, ProjectRoot},
};
use line_index::LineCol;
use thiserror::Error;
use url::Url;

use crate::placeholders::replace_placeholders;

#[derive(Debug, Error)]
pub enum ForwardSearchError {
    #[error("Forward search is not configured")]
    Unconfigured,

    #[error("Document \"{0}\" does not exist on the local file system")]
    NotLocal(Url),

    #[error("Document \"{0}\" has an invalid file path")]
    InvalidPath(Url),

    #[error("TeX document \"{0}\" not found")]
    TexNotFound(Url),

    #[error("PDF document \"{0}\" not found")]
    PdfNotFound(PathBuf),

    #[error("Unable to launch PDF viewer: {0}")]
    LaunchViewer(#[from] std::io::Error),
}

#[derive(Debug)]
pub struct ForwardSearch {
    program: String,
    args: Vec<String>,
}

impl ForwardSearch {
    /// Uses `position` (line and UTF-8 column) or, without it, the last known
    /// cursor position of the document.
    pub fn new(
        workspace: &Workspace,
        uri: &Url,
        position: Option<LineCol>,
    ) -> Result<Self, ForwardSearchError> {
        log::debug!("[FwdSearch] Preparing forward search: document={uri}, position={position:#?}");
        let synctex_config = workspace
            .config()
            .synctex
            .as_ref()
            .ok_or(ForwardSearchError::Unconfigured)?;

        log::debug!("[FwdSearch] synctex_config={:?}", synctex_config);

        let child = workspace
            .lookup(uri)
            .ok_or_else(|| ForwardSearchError::TexNotFound(uri.clone()))?;

        let parent = deps::parents(workspace, child)
            .into_iter()
            .next()
            .unwrap_or(child);

        log::debug!("[FwdSearch] root_document={}", parent.uri,);

        let pdf_path = Self::find_pdf(workspace, parent)?;
        let pdf_path = pdf_path.to_string_lossy().into_owned();
        let tex_path = child
            .path
            .as_deref()
            .ok_or_else(|| ForwardSearchError::InvalidPath(child.uri.clone()))?;
        let tex_path = tex_path.to_string_lossy().into_owned();

        let position = position.unwrap_or(child.cursor);
        let line = (position.line + 1).to_string();
        // One-based UTF-8 (byte) column, so viewers can find the word at the cursor.
        let column = (position.col + 1).to_string();

        let program = synctex_config.program.clone();
        let args = replace_placeholders(
            &synctex_config.args,
            &[
                ('f', &tex_path),
                ('p', &pdf_path),
                ('l', &line),
                ('c', &column),
            ],
        );

        Ok(Self { program, args })
    }

    fn find_pdf(workspace: &Workspace, document: &Document) -> Result<PathBuf, ForwardSearchError> {
        let Some(document_dir) = &document.dir else {
            return Err(ForwardSearchError::NotLocal(document.uri.clone()));
        };

        let root = ProjectRoot::walk_and_find(workspace, document_dir);

        log::debug!("[FwdSearch] root={root:#?}");

        let pdf_dir = root
            .pdf_dir
            .to_file_path()
            .map_err(|()| ForwardSearchError::InvalidPath(document.uri.clone()))?;

        let pdf_name_override = workspace.config().build.output_filename.clone();
        log::debug!("[FwdSearch] pdf_name_override={pdf_name_override:?}");

        let pdf_name = pdf_name_override
            .or_else(|| {
                let stem = document.path.as_ref()?.file_stem()?;
                Some(format!("{}.pdf", stem.to_string_lossy()))
            })
            .ok_or_else(|| ForwardSearchError::InvalidPath(document.uri.clone()))?;

        let pdf_path = pdf_dir.join(pdf_name);
        let pdf_exists = pdf_path.exists();

        log::debug!("[FwdSearch] pdf_path={pdf_path:?}, pdf_exists={pdf_exists}");
        if !pdf_exists {
            return Err(ForwardSearchError::PdfNotFound(pdf_path));
        }

        Ok(pdf_path)
    }
}

impl ForwardSearch {
    pub fn run(self) -> Result<(), ForwardSearchError> {
        log::debug!(
            "[FwdSearch] Executing command: {} {:?}",
            self.program,
            self.args
        );

        std::process::Command::new(self.program)
            .args(self.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use base_db::{Config, Owner, SynctexConfig, Workspace};
    use distro::Language;
    use line_index::LineCol;
    use url::Url;

    use super::ForwardSearch;

    fn setup() -> (tempfile::TempDir, Workspace, Url) {
        let dir = tempfile::tempdir().unwrap();
        let tex_path = dir.path().join("main.tex");
        std::fs::write(&tex_path, "").unwrap();
        std::fs::write(dir.path().join("main.pdf"), "").unwrap();

        let uri = Url::from_file_path(&tex_path).unwrap();
        let mut workspace = Workspace::default();
        workspace.set_config(Config {
            synctex: Some(SynctexConfig {
                program: String::from("viewer"),
                args: vec![String::from("%l:%c:%f"), String::from("%p")],
            }),
            ..Config::default()
        });

        workspace.open(
            uri.clone(),
            String::from("\\documentclass{article}\n\\begin{document}\nfoo bar\n"),
            Language::Tex,
            Owner::Client,
            LineCol { line: 2, col: 4 },
        );

        (dir, workspace, uri)
    }

    #[test]
    fn test_column_from_position() {
        let (dir, workspace, uri) = setup();
        let command =
            ForwardSearch::new(&workspace, &uri, Some(LineCol { line: 1, col: 7 })).unwrap();

        let tex_path = dir.path().join("main.tex");
        assert_eq!(command.args[0], format!("2:8:{}", tex_path.display()));
    }

    #[test]
    fn test_column_from_cursor() {
        let (dir, workspace, uri) = setup();
        let command = ForwardSearch::new(&workspace, &uri, None).unwrap();

        let tex_path = dir.path().join("main.tex");
        let pdf_path = dir.path().join("main.pdf");
        assert_eq!(command.args[0], format!("3:5:{}", tex_path.display()));
        assert_eq!(command.args[1], pdf_path.display().to_string());
    }
}
