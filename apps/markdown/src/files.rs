//! The editor uses LF internally. Remember the original file's conventions.
#[cfg(not(target_family = "wasm"))]
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Encoding {
    pub crlf: bool,
    pub bom: bool,
}

impl Encoding {
    pub const NATIVE: Self = Self {
        crlf: cfg!(windows),
        bom: false,
    };
}

#[cfg(not(target_family = "wasm"))]
pub fn read(path: &Path) -> io::Result<(String, Encoding)> {
    let text = fs::read_to_string(path)?;
    if text.contains('\0') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Expected a UTF-8 text file.",
        ));
    }
    let encoding = Encoding {
        crlf: text.contains("\r\n"),
        bom: text.starts_with('\u{feff}'),
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    Ok((text.replace("\r\n", "\n"), encoding))
}

// Write beside the destination so a failed write leaves the original intact.
#[cfg(not(target_family = "wasm"))]
pub fn write(path: &Path, text: &str, encoding: Encoding) -> io::Result<()> {
    let target = if path.is_symlink() {
        path.canonicalize()?
    } else {
        path.to_owned()
    };
    let mut file = tempfile::NamedTempFile::new_in(target.parent().unwrap_or(Path::new(".")))?;
    if let Ok(metadata) = target.metadata() {
        if metadata.permissions().readonly() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        file.as_file().set_permissions(metadata.permissions())?;
    }
    if encoding.bom {
        file.write_all("\u{feff}".as_bytes())?;
    }
    // Clipboard text can contain CRLF even in an LF document.
    let normalized = text.replace("\r\n", "\n");
    if encoding.crlf {
        file.write_all(normalized.replace('\n', "\r\n").as_bytes())?;
    } else {
        file.write_all(normalized.as_bytes())?;
    }
    file.as_file().sync_all()?;
    file.persist(target)?;
    Ok(())
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn utf8_round_trip_preserves_bom_and_line_breaks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.md");
        for original in ["# Notes\n\n🍃", "\u{feff}# Notes\r\n\r\n🍃\r\n", ""] {
            fs::write(&path, original).unwrap();
            let (text, encoding) = read(&path).unwrap();
            assert!(!text.contains(['\u{feff}', '\r']));
            write(&path, &text, encoding).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
        for binary in [b"\xff", b"\0"] {
            fs::write(&path, binary).unwrap();
            assert_eq!(read(&path).unwrap_err().kind(), io::ErrorKind::InvalidData);
        }
    }
}
