use std::path::PathBuf;

use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{action} {path}: {source}", path = path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("network: {0}")]
    Network(String),
    #[error("the archive could not be opened: {0}")]
    Archive(String),
    #[error("no XCOM 2 mod in this archive")]
    NoMod,
    #[error(transparent)]
    Workshop(#[from] crate::workshop::Problem),
    #[error("cancelled")]
    Cancelled,
    #[error("{0:?} is not a Workshop link or ID")]
    BadLink(String),
    #[error("no XCom2.exe in {}", .0.display())]
    NotAGameFolder(PathBuf),
    #[error("XCOM 2 is running")]
    GameRunning,
    #[error("{0} was not found")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    #[error("the Epic patch does not fit {}: {detail}", if *.of_game { "the game's files" } else { "this Community Highlander" })]
    EpicPatch { of_game: bool, detail: String },
}

impl Error {
    pub fn io(action: &'static str, path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { action, path, source }
    }

    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Io { source, .. } if source.kind() == std::io::ErrorKind::PermissionDenied => {
                ErrorKind::AccessDenied
            }
            Self::Io { .. } => ErrorKind::Io,
            Self::Database(_) | Self::Json(_) => ErrorKind::Internal,
            Self::Network(_) => ErrorKind::Network,
            Self::Archive(_) => ErrorKind::Archive,
            Self::NoMod => ErrorKind::NoMod,
            Self::Workshop(_) => ErrorKind::Workshop,
            Self::Cancelled => ErrorKind::Cancelled,
            Self::BadLink(_) => ErrorKind::BadLink,
            Self::NotAGameFolder(_) => ErrorKind::NotAGameFolder,
            Self::GameRunning => ErrorKind::GameRunning,
            Self::NotFound(_) => ErrorKind::NotFound,
            Self::Invalid(_) => ErrorKind::Invalid,
            Self::EpicPatch { of_game: true, .. } => ErrorKind::EpicPatchGame,
            Self::EpicPatch { of_game: false, .. } => ErrorKind::EpicPatchHighlander,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    AccessDenied,
    Io,
    Internal,
    Network,
    Archive,
    NoMod,
    Workshop,
    Cancelled,
    BadLink,
    NotAGameFolder,
    GameRunning,
    NotFound,
    Invalid,
    EpicPatchGame,
    EpicPatchHighlander,
}

/// An error as the interface receives it: a kind to word the message from, the technical
/// message for the log, and the thing it is about when there is one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorReport {
    pub kind: ErrorKind,
    pub message: String,
    pub subject: Option<String>,
}

impl From<&Error> for ErrorReport {
    fn from(error: &Error) -> Self {
        let subject = match error {
            Error::Io { path, .. } | Error::NotAGameFolder(path) => Some(path.display().to_string()),
            Error::BadLink(entry) | Error::NotFound(entry) | Error::Invalid(entry) => Some(entry.clone()),
            _ => None,
        };
        Self { kind: error.kind(), message: error.to_string(), subject }
    }
}
