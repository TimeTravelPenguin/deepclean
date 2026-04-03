use std::{
    fmt, fs, io,
    ops::Add,
    path::{Path, PathBuf},
    time::SystemTime,
};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CargoProjectError {
    #[error("Failed to canonicalize the provided path: {0}")]
    CanonicalizationFailed(#[source] io::Error),
    #[error("The provided path is not a directory: {0}")]
    NotADirectory(PathBuf),
    #[error("The provided directory does not contain a Cargo.toml file: {0}")]
    NotACargoProject(PathBuf),
    #[error("Failed to calculate the size of the project at {0}: {1}")]
    SizeCalculationFailed(PathBuf, #[source] io::Error),
    #[error("Failed to clean the target directory: {0}")]
    CleanFailed(#[source] io::Error),
    #[error("Failed to read metadata for the project at {0}: {1}")]
    MetadataReadFailed(PathBuf, #[source] io::Error),
}

#[derive(Debug, Clone, Copy)]
pub enum Size {
    Bytes(u64),
    KiB(u64),
    MiB(u64),
    GiB(u64),
}

#[allow(nonstandard_style)]
impl Size {
    const KiB_BYTES: u64 = 1024;
    const MiB_BYTES: u64 = Self::KiB_BYTES * 1024;
    const GiB_BYTES: u64 = Self::MiB_BYTES * 1024;

    pub fn from_bytes(bytes: u64) -> Self {
        if bytes >= Self::GiB_BYTES {
            Size::GiB(bytes)
        } else if bytes >= Self::MiB_BYTES {
            Size::MiB(bytes)
        } else if bytes >= Self::KiB_BYTES {
            Size::KiB(bytes)
        } else {
            Size::Bytes(bytes)
        }
    }

    pub fn as_bytes(&self) -> u64 {
        match self {
            Size::Bytes(b) => *b,
            Size::KiB(kib) => *kib,
            Size::MiB(mib) => *mib,
            Size::GiB(gib) => *gib,
        }
    }
}

impl From<u64> for Size {
    fn from(bytes: u64) -> Self {
        Size::from_bytes(bytes)
    }
}

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Size::Bytes(b) => write!(f, "{} B", b),
            Size::KiB(kib) => {
                let size_in_kib = *kib as f64 / Self::KiB_BYTES as f64;
                write!(f, "{:.2} KiB", size_in_kib)
            }
            Size::MiB(mib) => {
                let size_in_mib = *mib as f64 / Self::MiB_BYTES as f64;
                write!(f, "{:.2} MiB", size_in_mib)
            }
            Size::GiB(gib) => {
                let size_in_gib = *gib as f64 / Self::GiB_BYTES as f64;
                write!(f, "{:.2} GiB", size_in_gib)
            }
        }
    }
}

impl Add for Size {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let total_bytes = self.as_bytes() + other.as_bytes();
        Size::from_bytes(total_bytes)
    }
}

#[derive(Debug)]
enum CleanResult {
    DryRunSuccess { removable_bytes: Size },
    NothingToClean,
    SuccessfullyRemoved { bytes_removed: Size },
}

impl CleanResult {
    fn bytes(&self) -> u64 {
        match self {
            CleanResult::DryRunSuccess { removable_bytes } => removable_bytes.as_bytes(),
            CleanResult::NothingToClean => 0,
            CleanResult::SuccessfullyRemoved { bytes_removed } => bytes_removed.as_bytes(),
        }
    }
}

#[derive(Debug)]
pub struct CargoProject {
    path: PathBuf,
    date_created: Option<SystemTime>,
    date_modified: Option<SystemTime>,
    target: Option<PathBuf>,
    size: Size,
}

impl CargoProject {
    pub fn try_new(path: PathBuf) -> Result<Self, CargoProjectError> {
        let path = path
            .canonicalize()
            .map_err(CargoProjectError::CanonicalizationFailed)?;

        if !path.is_dir() {
            return Err(CargoProjectError::NotADirectory(path));
        }

        if !path.join("Cargo.toml").exists() {
            return Err(CargoProjectError::NotACargoProject(path));
        }

        let target = path.join("target");
        let target = if target.exists() && target.is_dir() {
            Some(target)
        } else {
            None
        };

        let size = if let Some(target) = &target {
            fs_extra::dir::get_size(target).map_err(|e| {
                CargoProjectError::SizeCalculationFailed(path.clone(), io::Error::other(e))
            })?
        } else {
            0
        };

        let size = Size::from(size);

        let metadata = fs::metadata(&path).map_err(|e| {
            CargoProjectError::MetadataReadFailed(path.clone(), io::Error::other(e))
        })?;

        let date_created = metadata.created().ok();
        let date_modified = metadata.modified().ok();

        Ok(CargoProject {
            path,
            target,
            size,
            date_created,
            date_modified,
        })
    }

    pub fn is_cargo_project(path: &Path) -> bool {
        if !path.is_dir() || !path.join("Cargo.toml").exists() {
            return false;
        }

        true
    }

    pub fn name(&self) -> Option<String> {
        self.path
            .file_name()
            .and_then(|os_str| os_str.to_str().map(|s| s.to_string()))
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn target(&self) -> Option<&PathBuf> {
        self.target.as_ref()
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn date_created(&self) -> Option<SystemTime> {
        self.date_created
    }

    pub fn date_modified(&self) -> Option<SystemTime> {
        self.date_modified
    }

    pub fn clean(&self, dry_run: bool) -> Result<CleanResult, CargoProjectError> {
        if let Some(target) = &self.target {
            match fs_extra::dir::remove(target) {
                Ok(_) => {
                    if dry_run {
                        Ok(CleanResult::DryRunSuccess {
                            removable_bytes: self.size,
                        })
                    } else {
                        Ok(CleanResult::SuccessfullyRemoved {
                            bytes_removed: self.size,
                        })
                    }
                }
                Err(e) => Err(CargoProjectError::CleanFailed(io::Error::other(e))),
            }
        } else {
            Ok(CleanResult::NothingToClean)
        }
    }
}
