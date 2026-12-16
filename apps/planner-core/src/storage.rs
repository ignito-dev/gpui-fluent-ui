use std::{
    env,
    error::Error,
    fmt,
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::{Document, ProjectDraft, Settings, model::DocumentData};

/// The JSON format written by this build. Version 1 remains readable.
pub const FORMAT_VERSION: u64 = 2;

/// How many more times a replacement Windows refused is tried: 5, 10, … 60
/// milliseconds apart, 390 in all.
const REPLACE_RETRIES: u32 = 12;

/// Selects which document to read and edit. IDs are local to each document.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceMode {
    /// The multi-user demonstration, including edits made to the sample data.
    #[default]
    Demo,
    /// A single-user planner with its own projects and tasks.
    Personal,
}

/// Two independent documents with shared preferences, saved in one file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Workspace {
    mode: WorkspaceMode,
    demo: Document,
    personal: Document,
    settings: Settings,
}

impl Default for Workspace {
    fn default() -> Self {
        let mut personal = Document::new();
        // Every task needs a project. Create the Inbox only at initialisation
        // so renaming or removing it survives subsequent mode switches.
        personal
            .create_project(ProjectDraft::new("Inbox"))
            .expect("Inbox is a valid first project");
        for name in ["Home", "Work", "Errands"] {
            personal
                .add_tag(name)
                .expect("starter tags are unique and non-empty");
        }
        Self {
            mode: WorkspaceMode::Demo,
            demo: Document::new(),
            personal,
            settings: Settings::default(),
        }
    }
}

impl Workspace {
    /// Starts in demo mode with an empty demo document and default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// The document selected for display and editing.
    pub fn mode(&self) -> WorkspaceMode {
        self.mode
    }

    /// Selects a document without changing its contents or the shared settings.
    pub fn set_mode(&mut self, mode: WorkspaceMode) {
        self.mode = mode;
    }

    /// Reads the active document.
    pub fn document(&self) -> &Document {
        match self.mode {
            WorkspaceMode::Demo => &self.demo,
            WorkspaceMode::Personal => &self.personal,
        }
    }

    /// Edits the active document through its checked operations.
    pub fn document_mut(&mut self) -> &mut Document {
        match self.mode {
            WorkspaceMode::Demo => &mut self.demo,
            WorkspaceMode::Personal => &mut self.personal,
        }
    }

    /// Reads local preferences.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Edits local preferences through their checked operations.
    pub fn settings_mut(&mut self) -> &mut Settings {
        &mut self.settings
    }
}

/// The result of successfully reading a storage path.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoadOutcome {
    /// An existing file was read and validated.
    Loaded(Workspace),
    /// There was no file. The supplied workspace uses [`Workspace::new`].
    Missing(Workspace),
}

impl LoadOutcome {
    /// Returns whether Planner found no file.
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing(_))
    }

    /// Takes the workspace from either outcome.
    pub fn into_workspace(self) -> Workspace {
        match self {
            Self::Loaded(workspace) | Self::Missing(workspace) => workspace,
        }
    }
}

/// A problem reading or writing the local workspace.
#[derive(Debug)]
pub enum StorageError {
    /// The platform did not supply a per-user data directory.
    NoDataDirectory,
    /// The filesystem could not complete an operation.
    Io {
        /// What Planner was trying to do.
        operation: &'static str,
        /// The workspace path.
        path: PathBuf,
        /// The operating system's error.
        source: io::Error,
    },
    /// The file does not contain valid Planner JSON.
    Decode {
        /// The file that could not be read.
        path: PathBuf,
        /// The JSON parsing or decoding error.
        source: serde_json::Error,
    },
    /// The file uses a format version this build cannot open.
    UnsupportedVersion {
        /// The path to the incompatible file.
        path: PathBuf,
        /// The format version found in the file.
        version: u64,
    },
    /// The file decoded, but its document would break a Planner invariant.
    InvalidDocument {
        /// The file containing the problem.
        path: PathBuf,
        /// A description of the inconsistent data.
        problem: String,
    },
    /// Planner could not encode or write the workspace JSON.
    Encode {
        /// The intended workspace path.
        path: PathBuf,
        /// The underlying JSON encoding or write error.
        source: serde_json::Error,
    },
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDataDirectory => formatter.write_str(
                "Planner could not find your data folder. Choose a workspace file or set PLANNER_DATA_FILE",
            ),
            Self::Io { operation, path, source } =>
                write!(formatter, "Could not {operation} “{}”. {source}", path.display()),
            Self::Decode { path, source } =>
                write!(formatter, "Could not read “{}” as a Planner workspace. {source}", path.display()),
            Self::UnsupportedVersion { path, version } if *version > FORMAT_VERSION => write!(
                formatter, "“{}” uses Planner format {version}. Update Planner to open it. This build supports formats 1 to {FORMAT_VERSION}",
                path.display(),
            ),
            Self::UnsupportedVersion { path, version } => write!(
                formatter, "“{}” uses Planner format {version}. This build supports formats 1 to {FORMAT_VERSION}",
                path.display(),
            ),
            Self::InvalidDocument { path, problem } =>
                write!(formatter, "“{}” contains inconsistent Planner data. {problem}", path.display()),
            Self::Encode { path, source } =>
                write!(formatter, "Could not write Planner JSON to “{}”. {source}", path.display()),
        }
    }
}

impl Error for StorageError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Decode { source, .. } | Self::Encode { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Reads and writes one local Planner JSON file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Storage {
    path: PathBuf,
}

impl Storage {
    /// Uses the supplied path as the workspace file.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Chooses the explicit path, then a non-empty `PLANNER_DATA_FILE`, then the user data folder.
    ///
    /// The default file is `Planner/workspace.json` within the platform's per-user data directory.
    pub fn resolve(explicit: Option<&Path>) -> Result<Self, StorageError> {
        choose_path(
            explicit,
            || env::var_os("PLANNER_DATA_FILE").map(PathBuf::from),
            dirs::data_dir,
        )
        .map(Self::at)
    }

    /// The path used for loading and saving.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads and validates the file without changing it.
    ///
    /// Missing files produce a fresh workspace. Version 1 opens in demo mode.
    /// Unknown object fields are tolerated and dropped
    /// when saving. Unsupported format versions and unknown enum values return errors.
    pub fn load(&self) -> Result<LoadOutcome, StorageError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(LoadOutcome::Missing(Workspace::new()));
            }
            Err(error) => return Err(self.io_error("read the workspace file", error)),
        };
        let decode = |source| StorageError::Decode {
            path: self.path.clone(),
            source,
        };
        let header: Header = serde_json::from_slice(&bytes).map_err(decode)?;
        let validate = |data| {
            Document::from_data(data).map_err(|problem| StorageError::InvalidDocument {
                path: self.path.clone(),
                problem,
            })
        };
        let workspace = match header.format_version {
            1 => {
                // Keep all existing edits together. Only a subsequent save
                // upgrades the file, so simply opening it is reversible.
                let file: LegacyWorkspace = serde_json::from_slice(&bytes).map_err(decode)?;
                Workspace {
                    demo: validate(file.document)?,
                    settings: file.settings,
                    ..Workspace::new()
                }
            }
            FORMAT_VERSION => {
                let file: StoredWorkspace<DocumentData, Settings> =
                    serde_json::from_slice(&bytes).map_err(decode)?;
                Workspace {
                    mode: file.mode,
                    demo: validate(file.document)?,
                    personal: validate(file.personal_document)?,
                    settings: file.settings,
                }
            }
            version => {
                return Err(StorageError::UnsupportedVersion {
                    path: self.path.clone(),
                    version,
                });
            }
        };
        Ok(LoadOutcome::Loaded(workspace))
    }

    /// Writes the workspace to a new file and atomically replaces the destination.
    ///
    /// Creates missing parent directories. If multiple writers save concurrently, the last
    /// successful replacement wins.
    pub fn save(&self, workspace: &Workspace) -> Result<(), StorageError> {
        let file = StoredWorkspace {
            format_version: FORMAT_VERSION,
            mode: workspace.mode,
            document: workspace.demo.data(),
            personal_document: workspace.personal.data(),
            settings: &workspace.settings,
        };
        self.save_with(|writer| {
            serde_json::to_writer_pretty(writer, &file).map_err(|source| StorageError::Encode {
                path: self.path.clone(),
                source,
            })
        })
    }

    fn save_with(
        &self,
        write: impl FnOnce(&mut BufWriter<&mut File>) -> Result<(), StorageError>,
    ) -> Result<(), StorageError> {
        let directory = self
            .path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(directory)
            .map_err(|error| self.io_error("create the workspace folder for", error))?;
        let mut temp = NamedTempFile::new_in(directory)
            .map_err(|error| self.io_error("create a temporary file for", error))?;
        {
            let mut writer = BufWriter::new(temp.as_file_mut());
            write(&mut writer)?;
            writer
                .write_all(b"\n")
                .and_then(|()| writer.flush())
                .map_err(|error| self.io_error("flush the temporary file for", error))?;
        }
        temp.as_file()
            .sync_all()
            .map_err(|error| self.io_error("sync the temporary file for", error))?;
        self.replace(temp)
            .map_err(|error| self.io_error("replace the workspace file at", error))
    }

    /// Moves the finished temporary file over the workspace file.
    ///
    /// On Windows a file cannot be replaced while another handle has it open
    /// without sharing deletion: a reader in the middle of [`Storage::load`], a
    /// second save, an indexer or a virus scanner. Those handles are held for
    /// milliseconds, so the replacement is tried again for up to about half a
    /// second before the save is reported as failed. The temporary file is
    /// complete throughout, and the workspace file is the old one or the new
    /// one, never a part of either.
    fn replace(&self, mut temp: NamedTempFile) -> io::Result<()> {
        let mut attempt = 0;
        loop {
            match temp.persist(&self.path) {
                Ok(_) => return Ok(()),
                Err(error)
                    if cfg!(windows)
                        && error.error.kind() == io::ErrorKind::PermissionDenied
                        && attempt < REPLACE_RETRIES =>
                {
                    attempt += 1;
                    thread::sleep(Duration::from_millis(5 * u64::from(attempt)));
                    temp = error.file;
                }
                Err(error) => return Err(error.error),
            }
        }
    }

    fn io_error(&self, operation: &'static str, source: io::Error) -> StorageError {
        StorageError::Io {
            operation,
            path: self.path.clone(),
            source,
        }
    }
}

#[derive(Deserialize)]
struct Header {
    format_version: u64,
}

#[derive(Deserialize)]
struct LegacyWorkspace {
    document: DocumentData,
    settings: Settings,
}

#[derive(Deserialize, Serialize)]
struct StoredWorkspace<D, S> {
    format_version: u64,
    mode: WorkspaceMode,
    document: D,
    personal_document: D,
    settings: S,
}

fn choose_path(
    explicit: Option<&Path>,
    environment: impl FnOnce() -> Option<PathBuf>,
    data_dir: impl FnOnce() -> Option<PathBuf>,
) -> Result<PathBuf, StorageError> {
    explicit
        .map(Path::to_path_buf)
        .or_else(|| environment().filter(|path| !path.as_os_str().is_empty()))
        .or_else(|| data_dir().map(|path| path.join("Planner").join("workspace.json")))
        .ok_or(StorageError::NoDataDirectory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_resolution_prefers_explicit_then_environment_then_user_data() {
        let folder = tempfile::tempdir().unwrap();
        let explicit = folder.path().join("explicit.json");
        let env_path = folder.path().join("environment.json");
        let default = folder.path().join("Planner/workspace.json");

        assert_eq!(
            choose_path(Some(&explicit), || panic!(), || panic!()).unwrap(),
            explicit
        );
        assert_eq!(
            choose_path(None, || Some(env_path.clone()), || panic!()).unwrap(),
            env_path
        );
        assert_eq!(
            choose_path(
                None,
                || Some(PathBuf::new()),
                || Some(folder.path().to_owned())
            )
            .unwrap(),
            default
        );
        assert!(matches!(
            choose_path(None, || None, || None),
            Err(StorageError::NoDataDirectory)
        ));
    }

    #[test]
    fn a_partial_temporary_write_preserves_the_previous_file() {
        let folder = tempfile::tempdir().unwrap();
        let storage = Storage::at(folder.path().join("workspace.json"));
        let workspace = Workspace::new();
        storage.save(&workspace).unwrap();
        let previous = fs::read(storage.path()).unwrap();
        let error = storage
            .save_with(|writer| {
                writer.write_all(b"{\"format_version\":").unwrap();
                writer.flush().unwrap();
                Err(storage.io_error(
                    "write the temporary file for",
                    io::Error::other("injected write failure"),
                ))
            })
            .unwrap_err();
        assert!(error.to_string().contains("injected write failure"));
        assert_eq!(fs::read(storage.path()).unwrap(), previous);
        assert_eq!(storage.load().unwrap(), LoadOutcome::Loaded(workspace));
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}
