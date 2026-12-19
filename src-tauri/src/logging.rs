//! Budgeo's log: what failed and where, by operation and identifiers, never the owner's data
//! (`docs/backend-rules.md` § Security and privacy). One file a day in the application's log
//! folder, the last seven kept.

use std::error::Error;
use std::path::Path;

use tracing::Level;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Reading or writing the database.
pub const STORAGE: &str = "storage";
/// Telling the views that something changed.
pub const NOTIFICATION: &str = "notification";
/// Starting the application.
pub const START: &str = "start";
/// Checking, receiving or installing a newer version.
pub const NEWER_VERSION: &str = "newer_version";
/// The migration of the former software's exports: a folder or a file it cannot read.
pub const MIGRATION: &str = "migration";

/// What kind of database failure `error` is, in words that hold no stored value.
pub fn database_failure_kind(error: &sqlx::Error) -> String {
    match error {
        sqlx::Error::Database(database) => format!(
            "database {:?}, code {}",
            database.kind(),
            database.code().as_deref().unwrap_or("none")
        ),
        sqlx::Error::RowNotFound => "no row found".to_owned(),
        sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed => "no connection".to_owned(),
        sqlx::Error::Io(io) => format!("input/output {:?}", io.kind()),
        sqlx::Error::ColumnDecode { index, .. } => format!("column {index} cannot be decoded"),
        sqlx::Error::Decode(_) => "a value cannot be decoded".to_owned(),
        _ => "another database failure".to_owned(),
    }
}

/// A failure the log may name: a database failure by its kind alone, any other by its own form.
pub trait Failure: std::fmt::Debug + std::any::Any {}

impl<T: std::fmt::Debug + std::any::Any> Failure for T {}

/// What the log says of `failure`: a database failure's kind (`database_failure_kind`), never
/// the driver's message; any other failure as its form gives it.
pub fn failure_kind(failure: &dyn Failure) -> String {
    match (failure as &dyn std::any::Any).downcast_ref::<sqlx::Error>() {
        Some(error) => database_failure_kind(error),
        None => format!("{failure:?}"),
    }
}

/// Starts writing the log in `folder`: Budgeo's own targets only, so no other crate's message
/// reaches it.
pub fn start(folder: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    std::fs::create_dir_all(folder)?;
    keep_private(folder)?;
    let writer = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("budgeo")
        .filename_suffix("log")
        .max_log_files(7)
        .build(folder)?;
    let budgeo_only = Targets::new()
        .with_target(STORAGE, Level::INFO)
        .with_target(NOTIFICATION, Level::INFO)
        .with_target(START, Level::INFO)
        .with_target(NEWER_VERSION, Level::INFO)
        .with_target(MIGRATION, Level::INFO);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .finish()
        .with(budgeo_only)
        .try_init()?;
    Ok(())
}

/// The log is the owner's alone, as the database is (`lib.rs`); on Windows the per-user log
/// folder already is.
#[cfg(unix)]
fn keep_private(folder: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn keep_private(_folder: &Path) -> std::io::Result<()> {
    Ok(())
}

/// What the code under test logged, for the tests of every module.
#[cfg(test)]
pub(crate) fn captured(run: impl FnOnce()) -> String {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);
    impl Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    let buffer = Buffer::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    tracing::subscriber::with_default(subscriber, run);
    let bytes = buffer
        .0
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_captured_holds_what_was_logged_and_its_target() {
        let log = captured(|| tracing::error!(target: STORAGE, "a database call failed"));
        assert!(log.contains("storage"), "{log}");
        assert!(log.contains("a database call failed"), "{log}");
    }

    #[test]
    fn test_failure_kind_names_a_database_failure_by_its_kind_and_any_other_by_its_form() {
        assert_eq!(failure_kind(&sqlx::Error::RowNotFound), "no row found");
        assert_eq!(failure_kind(&"a plan refused"), "\"a plan refused\"");
    }
}
