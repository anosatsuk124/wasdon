#![cfg(feature = "std")]

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;

use anyhow::anyhow;

use super::WasmFeatureMatrix;

pub fn serialize_pretty(matrix: &WasmFeatureMatrix) -> anyhow::Result<String> {
    serde_json::to_string_pretty(matrix)
        .map_err(|err| anyhow!("failed to serialize feature matrix to JSON: {}", err))
}

pub fn deserialize_from_reader<R: Read>(reader: R) -> anyhow::Result<WasmFeatureMatrix> {
    serde_json::from_reader(reader)
        .map_err(|err| anyhow!("failed to deserialize feature matrix from JSON: {}", err))
}

pub fn write_matrix_to_path<P: AsRef<Path>>(
    matrix: &WasmFeatureMatrix,
    path: P,
) -> anyhow::Result<()> {
    let file = File::create(path.as_ref()).map_err(|err| {
        anyhow!(
            "failed to create feature matrix file at {}: {}",
            path.as_ref().display(),
            err
        )
    })?;
    let mut writer = BufWriter::new(file);
    serde_json::to_writer_pretty(&mut writer, matrix)
        .map_err(|err| anyhow!("failed to write feature matrix JSON: {}", err))?;
    writer.flush().map_err(|err| {
        anyhow!(
            "failed to flush feature matrix file {}: {}",
            path.as_ref().display(),
            err
        )
    })?;
    Ok(())
}

pub fn read_matrix_from_path<P: AsRef<Path>>(path: P) -> anyhow::Result<WasmFeatureMatrix> {
    let file = File::open(path.as_ref()).map_err(|err| {
        anyhow!(
            "failed to open feature matrix file {}: {}",
            path.as_ref().display(),
            err
        )
    })?;
    let reader = BufReader::new(file);
    deserialize_from_reader(reader)
}
