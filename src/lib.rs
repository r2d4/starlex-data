mod books;
mod meta;
mod sessions;

use std::error;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

pub use books::BookRecord;
pub use meta::{DeletedMeta, Meta, MetaFilter, MetaUpdate, NewMeta};
pub use sessions::{
    NewSession, Session, SessionChange, SessionFilter, SessionStatus, SessionUpdate, WordId,
};

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Sqlite(rusqlite::Error),
    Json(serde_json::Error),
    WalUnavailable,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Io(ref error) => write!(f, "{error}"),
            Self::Sqlite(ref error) => write!(f, "{error}"),
            Self::Json(ref error) => write!(f, "{error}"),
            Self::WalUnavailable => f.write_str("could not enable SQLite WAL mode"),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match *self {
            Self::Io(ref error) => Some(error),
            Self::Sqlite(ref error) => Some(error),
            Self::Json(ref error) => Some(error),
            Self::WalUnavailable => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Clone, Debug)]
pub struct Store {
    db_path: PathBuf,
}

impl Store {
    pub fn open(db_path: &Path) -> Result<Self, Error> {
        let store = Self {
            db_path: db_path.to_path_buf(),
        };
        store.connect()?;
        Ok(store)
    }

    fn connect(&self) -> Result<Connection, Error> {
        connect(&self.db_path, OpenFlags::SQLITE_OPEN_READ_WRITE)
    }
}

fn connect(db_path: &Path, flags: OpenFlags) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(db_path, flags)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(connection)
}

pub fn migrate(db_path: &Path) -> Result<(), Error> {
    if let Some(parent) = db_path.parent() {
        fs_err::create_dir_all(parent)?;
    }
    let mut connection = connect(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
    )?;
    let journal_mode: String =
        connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(Error::WalUnavailable);
    }
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_at BIGINT NOT NULL
        );",
    )?;
    let applied = transaction.execute(
        "INSERT INTO schema_migrations (version, applied_at)
         VALUES ('0001', unixepoch() * 1000)
         ON CONFLICT(version) DO NOTHING",
        [],
    )?;
    if applied != 0 {
        transaction.execute_batch(include_str!("../migrations/0001_starlex.sql"))?;
    }
    transaction.commit()?;
    Ok(())
}
