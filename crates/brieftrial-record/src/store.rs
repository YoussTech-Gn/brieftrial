use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::format::{AgentConfiguration, Exchange, GenerationParameters, Recording};
use crate::{Error, FORMAT, MIN_VERSION, VERSION};

/// Version-1 file: exchanges only. The run metadata fields did not exist yet.
#[derive(Deserialize)]
struct RecordingV1 {
    format: String,
    version: u32,
    exchanges: Vec<Exchange>,
}

/// Writes `recording` to `path`, replacing any previous file.
///
/// A version-1 recording is written back as version 2, so a later load sees
/// the run metadata fields. The write goes to a sibling temporary file and is
/// then renamed, so a failed write leaves the previous recording in place.
pub fn save(path: &Path, recording: &Recording) -> Result<(), Error> {
    for exchange in &recording.exchanges {
        exchange.request.validate()?;
    }
    if recording.format != FORMAT || !supported_version(recording.version) {
        return Err(Error::Unsupported {
            path: path.to_path_buf(),
            detail: format!(
                "expected format {FORMAT} version {MIN_VERSION} or {VERSION}, found {} version {}",
                recording.format, recording.version
            ),
        });
    }

    let mut stored = recording.clone();
    stored.version = VERSION;
    let bytes = serde_json::to_vec_pretty(&stored).map_err(|source| Error::Json {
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
///
/// Version 1 files still load. Their missing run metadata becomes empty, and
/// the model identifier is taken from the first exchange when one exists.
pub fn load(path: &Path) -> Result<Recording, Error> {
    let bytes = fs::read(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let header: Header = serde_json::from_slice(&bytes).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;
    if header.format != FORMAT || !supported_version(header.version) {
        return Err(Error::Unsupported {
            path: path.to_path_buf(),
            detail: format!(
                "expected format {FORMAT} version {MIN_VERSION} or {VERSION}, found {} version {}",
                header.format, header.version
            ),
        });
    }
    let recording = if header.version == 1 {
        let old: RecordingV1 = serde_json::from_slice(&bytes).map_err(|source| Error::Json {
            path: path.to_path_buf(),
            source,
        })?;
        upgrade_v1(old)
    } else {
        serde_json::from_slice(&bytes).map_err(|source| Error::Json {
            path: path.to_path_buf(),
            source,
        })?
    };
    for exchange in &recording.exchanges {
        exchange.request.validate()?;
    }
    Ok(recording)
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

fn supported_version(version: u32) -> bool {
    version == MIN_VERSION || version == VERSION
}

fn upgrade_v1(old: RecordingV1) -> Recording {
    let model = old
        .exchanges
        .first()
        .map(|exchange| exchange.request.model.clone())
        .unwrap_or_default();
    Recording {
        format: old.format,
        version: old.version,
        model,
        generation_parameters: GenerationParameters::new(),
        agent_configuration: AgentConfiguration::default(),
        final_patch: String::new(),
        exchanges: old.exchanges,
    }
}
