use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

const MAX_WITNESS_BYTES: u64 = 65_536;

pub(crate) fn read<T: DeserializeOwned>(path: &Path) -> crate::Result<T> {
    let file = File::open(path).map_err(|e| format!("open witness: {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_WITNESS_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read witness: {e}"))?;
    if bytes.len() as u64 > MAX_WITNESS_BYTES {
        return Err("witness is larger than 64 KiB".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("parse witness: {e}"))
}

pub(crate) fn render<T: Serialize>(record: &T, path: Option<&Path>) -> crate::Result<String> {
    let body = serde_json::to_string_pretty(record).map_err(|e| e.to_string())?;
    if let Some(path) = path {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| format!("create {}: {e}", path.display()))?
            .write_all(body.as_bytes())
            .map_err(|e| format!("write witness: {e}"))?;
    }
    Ok(body)
}

pub(crate) fn replay_result(reproduced: bool) -> (String, std::process::ExitCode) {
    (
        serde_json::json!({"reproduced": reproduced}).to_string(),
        if reproduced {
            std::process::ExitCode::SUCCESS
        } else {
            std::process::ExitCode::from(2)
        },
    )
}
