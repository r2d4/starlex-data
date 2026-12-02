use std::collections::HashMap;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::{Error, Store};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BookRecord {
    pub id: String,
    pub filename: String,
    pub mtime_ms: i64,
    pub title: String,
    pub author: String,
}

impl Store {
    pub fn books(&self) -> Result<Vec<BookRecord>, Error> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare("SELECT id, filename, mtime_ms, title, author FROM books ORDER BY id")?;
        let rows = statement.query_map([], |row| {
            Ok(BookRecord {
                id: row.get(0)?,
                filename: row.get(1)?,
                mtime_ms: row.get(2)?,
                title: row.get(3)?,
                author: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn save_books(&self, books: &[BookRecord]) -> Result<(), Error> {
        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        {
            let mut statement = transaction.prepare(
                "INSERT INTO books (id, filename, mtime_ms, title, author) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET filename = excluded.filename,
                    mtime_ms = excluded.mtime_ms, title = excluded.title, author = excluded.author",
            )?;
            for book in books {
                statement.execute(params![
                    book.id,
                    book.filename,
                    book.mtime_ms,
                    book.title,
                    book.author
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn book_progress(&self) -> Result<HashMap<String, f64>, Error> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT book_id, progress FROM (
                SELECT book_id, progress, row_number() OVER (
                    PARTITION BY book_id ORDER BY updated_at DESC, id DESC
                ) AS position FROM sessions
            ) WHERE position = 1",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
