use std::fs;
use std::path::Path;

use crate::format::Recording;
use crate::{Error, FORMAT, VERSION};

/// Writes `recording` to `path`, replacing any previous file.
///
/// The write goes to a sibling temporary file and is then renamed, so a failed
/// write leaves the previous recording in place.
pub fn save(path: &Path, recording: &Recording) -> Result<(), Error> {
    for exchange in &recording.exchanges {
        exchange.request.validate()?;
    }
    if recording.format != FORMAT || recording.version != VERSION {
        return Err(Error::Unsupported {
            path: path.to_path_buf(),
            detail: format!(
                "expected format {FORMAT} version {VERSION}, found {} version {}",
                recording.format, recording.version
            ),
        });
    }

    let bytes = serde_json::to_vec_pretty(recording).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;

    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &bytes).map_err(|source| Error::Io {
        path: tmp.clone(),
        source,
    })?;
    if let Err(source) = fs::rename(&tmp, path) {
        if let Err(cleanup) = fs::remove_file(&tmp) {
            return Err(Error::Io {
                path: tmp,
                source: cleanup,
            });
        }
        return Err(Error::Io {
            path: path.to_path_buf(),
            source,
        });
    }
    Ok(())
}

/// Reads a recording and checks that every stored tool link still matches its messages.
pub fn load(path: &Path) -> Result<Recording, Error> {
    let bytes = fs::read(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let recording: Recording = serde_json::from_slice(&bytes).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;
    if recording.format != FORMAT || recording.version != VERSION {
        return Err(Error::Unsupported {
            path: path.to_path_buf(),
            detail: format!(
                "expected format {FORMAT} version {VERSION}, found {} version {}",
                recording.format, recording.version
            ),
        });
    }
    for exchange in &recording.exchanges {
        exchange.request.validate()?;
    }
    Ok(recording)
}
