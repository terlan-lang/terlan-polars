//! Identified CSV ingestion with bounded record and batch buffers.
use crate::{TerlanPolarsDataFrame, TerlanPolarsError};

/// Maximum raw CSV bytes retained for a batch, excluding its bounded header.
pub const MAX_BATCH_BYTES: usize = 1024 * 1024;
/// Maximum requested records in one batch.
pub const MAX_BATCH_ROWS: usize = 10_000;

#[cfg(feature = "real-polars")]
type SharedSnapshot = std::sync::Arc<std::sync::Mutex<std::fs::File>>;

/// Readers share the private file, never its logical read position.
#[cfg(feature = "real-polars")]
struct SnapshotReader {
    snapshot: SharedSnapshot,
    position: u64,
}

#[cfg(feature = "real-polars")]
impl std::io::Read for SnapshotReader {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        use std::io::Seek;
        let mut file = self
            .snapshot
            .lock()
            .map_err(|_| std::io::Error::other("CSV snapshot lock poisoned"))?;
        file.seek(std::io::SeekFrom::Start(self.position))?;
        let count = file.read(bytes)?;
        self.position += count as u64;
        Ok(count)
    }
}

/// Owns a private disk snapshot and bounded CSV buffers, never an eager full frame.
pub struct IdentifiedCsvCursor {
    /// Digest of precisely the captured bytes from which batches are parsed.
    pub sha256: String,
    #[cfg(feature = "real-polars")]
    snapshot: Option<SharedSnapshot>,
    #[cfg(feature = "real-polars")]
    reader: Option<std::io::BufReader<SnapshotReader>>,
    #[cfg(feature = "real-polars")]
    suffix: Option<TerlanPolarsDataFrame>,
    #[cfg(feature = "real-polars")]
    header: Vec<u8>,
    #[cfg(feature = "real-polars")]
    pending: Option<Vec<u8>>,
    #[cfg(feature = "real-polars")]
    schema: Option<polars::prelude::SchemaRef>,
    #[cfg(feature = "real-polars")]
    rows: usize,
}

impl IdentifiedCsvCursor {
    /// Captures once, hashes the snapshot, and opens a bounded CSV cursor.
    /// Schema is inferred from the first batch and enforced on later batches.
    pub fn open(path: &str, rows: usize) -> Result<Self, TerlanPolarsError> {
        if rows == 0 || rows > MAX_BATCH_ROWS {
            return Err(TerlanPolarsError::new(
                "csv_batch_size",
                "batch rows must be between 1 and 10000",
            ));
        }
        #[cfg(feature = "real-polars")]
        {
            let source = std::fs::File::open(path)
                .map_err(|error| TerlanPolarsError::new("csv_read_error", error.to_string()))?;
            let snapshot = crate::identified_csv::capture(source)?;
            Self::from_snapshot(
                std::sync::Arc::new(std::sync::Mutex::new(snapshot.file)),
                snapshot.sha256,
                rows,
            )
        }
        #[cfg(not(feature = "real-polars"))]
        {
            let _ = path;
            Err(crate::unavailable_error())
        }
    }

    #[cfg(feature = "real-polars")]
    fn from_snapshot(
        snapshot: SharedSnapshot,
        sha256: String,
        rows: usize,
    ) -> Result<Self, TerlanPolarsError> {
        let mut reader = std::io::BufReader::new(SnapshotReader {
            snapshot: snapshot.clone(),
            position: 0,
        });
        let header = read_record(&mut reader)?
            .ok_or_else(|| TerlanPolarsError::new("csv_read_error", "CSV header is missing"))?;
        Ok(Self {
            sha256,
            snapshot: Some(snapshot),
            reader: Some(reader),
            suffix: None,
            header,
            pending: None,
            schema: None,
            rows,
        })
    }

    /// Forks an independent reader after exactly this many parsed data rows.
    /// Validate the prefix using the original batch boundaries and schema. Only
    /// the unconsumed part of a split batch survives the scan.
    pub fn resume_at(&self, offset: i64) -> Result<Self, TerlanPolarsError> {
        #[cfg(feature = "real-polars")]
        {
            let snapshot = self.snapshot.as_ref().ok_or_else(cursor_failed)?;
            let mut remaining = usize::try_from(offset).map_err(|_| invalid_offset())?;
            let mut cursor = Self::from_snapshot(snapshot.clone(), self.sha256.clone(), self.rows)?;
            while remaining > 0 {
                let batch = cursor.next_batch()?.ok_or_else(invalid_offset)?;
                let height = batch.inner.height();
                if remaining < height {
                    cursor.suffix = Some(TerlanPolarsDataFrame {
                        inner: batch.inner.slice(remaining as i64, height - remaining),
                    });
                    break;
                }
                remaining -= height;
            }
            Ok(cursor)
        }
        #[cfg(not(feature = "real-polars"))]
        {
            let _ = offset;
            Err(crate::unavailable_error())
        }
    }

    /// Returns an independently owned frame, or EOF. Errors poison the cursor.
    /// Dropping the cursor closes its private snapshot independently of frames.
    pub fn next_batch(&mut self) -> Result<Option<TerlanPolarsDataFrame>, TerlanPolarsError> {
        #[cfg(feature = "real-polars")]
        {
            if self.snapshot.is_none() {
                return Err(cursor_failed());
            }
            if let Some(suffix) = self.suffix.take() {
                return Ok(Some(suffix));
            }
            let result = self.read_batch();
            if result.is_err() {
                self.snapshot = None;
                self.reader = None;
                self.pending = None;
            }
            result
        }
        #[cfg(not(feature = "real-polars"))]
        {
            Err(crate::unavailable_error())
        }
    }

    #[cfg(feature = "real-polars")]
    fn read_batch(&mut self) -> Result<Option<TerlanPolarsDataFrame>, TerlanPolarsError> {
        use polars::prelude::{CsvParseOptions, CsvReadOptions, SerReader};
        let Some(reader) = self.reader.as_mut() else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        let mut count = 0;
        let mut eof = false;
        while count < self.rows {
            let record = match self.pending.take() {
                Some(record) => Some(record),
                None => read_record(reader)?,
            };
            let Some(record) = record else {
                eof = true;
                break;
            };
            if record.iter().all(|b| matches!(b, b'\r' | b'\n')) {
                continue;
            }
            if bytes.len() + record.len() > MAX_BATCH_BYTES {
                self.pending = Some(record);
                break;
            }
            bytes.extend(record);
            count += 1;
        }
        if eof {
            self.reader = None;
        }
        if count == 0 {
            return Ok(None);
        }
        let mut csv = self.header.clone();
        if !csv.ends_with(b"\n") {
            csv.push(b'\n');
        }
        csv.extend(bytes);
        let inner = CsvReadOptions::default()
            .with_low_memory(true)
            .with_n_threads(Some(1))
            .with_infer_schema_length(None)
            .with_schema(self.schema.clone())
            .with_parse_options(CsvParseOptions::default().with_try_parse_dates(true))
            .into_reader_with_file_handle(std::io::Cursor::new(csv))
            .finish()?;
        self.schema = Some(inner.schema().clone());
        Ok(Some(TerlanPolarsDataFrame { inner }))
    }
}

#[cfg(feature = "real-polars")]
fn invalid_offset() -> TerlanPolarsError {
    TerlanPolarsError::new(
        "invalid_row_offset",
        "CSV offset must be between zero and the parsed row count",
    )
}

#[cfg(feature = "real-polars")]
fn cursor_failed() -> TerlanPolarsError {
    TerlanPolarsError::new("csv_cursor_failed", "cursor failed; dispose it")
}

#[cfg(feature = "real-polars")]
fn read_record(reader: &mut impl std::io::Read) -> Result<Option<Vec<u8>>, TerlanPolarsError> {
    let mut record = Vec::new();
    let mut quoted = false;
    let mut byte = [0];
    loop {
        let count = match reader.read(&mut byte) {
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            if quoted {
                return Err(TerlanPolarsError::new(
                    "csv_read_error",
                    "unterminated quoted CSV record",
                ));
            }
            return Ok((!record.is_empty()).then_some(record));
        }
        if record.len() == MAX_BATCH_BYTES {
            return Err(TerlanPolarsError::new(
                "csv_record_limit",
                "CSV record exceeds 1 MiB",
            ));
        }
        record.push(byte[0]);
        if byte[0] == b'"' {
            quoted = !quoted;
        }
        if byte[0] == b'\n' && !quoted {
            return Ok(Some(record));
        }
    }
}

#[cfg(all(test, feature = "real-polars"))]
#[path = "csv_cursor_test.rs"]
mod tests;
