use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{OptionalExtension, Row, Transaction, named_params, params};
use serde::{Deserialize, Serialize};

use crate::{BookRecord, Error, Store};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WordId {
    pub chapter: i64,
    pub block: i64,
    pub word: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionStatus {
    Active,
    Paused,
    Ended,
}

impl FromSql for SessionStatus {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "active" => Ok(Self::Active),
            "paused" => Ok(Self::Paused),
            "ended" => Ok(Self::Ended),
            status => Err(FromSqlError::Other(
                std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("unknown session status {status:?}"),
                )
                .into(),
            )),
        }
    }
}

impl ToSql for SessionStatus {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(match *self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Ended => "ended",
        }))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Session {
    pub id: String,
    pub book_id: String,
    pub title: String,
    pub author: String,
    pub device: String,
    pub status: SessionStatus,
    pub start: WordId,
    pub current: WordId,
    pub current_chapter_title: String,
    pub progress: f64,
    pub selected_text: String,
    pub visible_text: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct SessionFilter {
    pub book_id: Option<String>,
    pub device: Option<String>,
    pub status: Option<SessionStatus>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct NewSession {
    pub id: String,
    pub device: String,
    pub status: SessionStatus,
    pub start: WordId,
    pub current_chapter_title: String,
    pub progress: f64,
    pub selected_text: String,
    pub visible_text: String,
    pub started_at: i64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SessionUpdate {
    pub device: Option<String>,
    pub status: Option<SessionStatus>,
    pub current: Option<WordId>,
    pub current_chapter_title: Option<String>,
    pub progress: Option<f64>,
    pub selected_text: Option<String>,
    pub visible_text: Option<String>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SessionChange {
    pub session: Session,
    pub paused: Vec<Session>,
}

const COLUMNS: &str = "id, book_id, title, author, device, status,
    start_chapter, start_block, start_word, current_chapter, current_chapter_title,
    current_block, current_word, progress, selected_text, visible_text, started_at, ended_at, updated_at";

fn read_session(row: &Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: row.get("id")?,
        book_id: row.get("book_id")?,
        title: row.get("title")?,
        author: row.get("author")?,
        device: row.get("device")?,
        status: row.get("status")?,
        start: WordId {
            chapter: row.get("start_chapter")?,
            block: row.get("start_block")?,
            word: row.get("start_word")?,
        },
        current: WordId {
            chapter: row.get("current_chapter")?,
            block: row.get("current_block")?,
            word: row.get("current_word")?,
        },
        current_chapter_title: row.get("current_chapter_title")?,
        progress: row.get("progress")?,
        selected_text: row.get("selected_text")?,
        visible_text: row.get("visible_text")?,
        started_at: row.get("started_at")?,
        ended_at: row.get("ended_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn pause_other_books(
    transaction: &Transaction<'_>,
    session: &Session,
) -> Result<Vec<Session>, Error> {
    if session.status != SessionStatus::Active || session.device.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = transaction.prepare(&format!(
        "UPDATE sessions SET status = 'paused', updated_at = max(updated_at, ?3)
         WHERE device = ?1 AND book_id <> ?2 AND status = 'active'
         RETURNING {COLUMNS}"
    ))?;
    let rows = statement.query_map(
        params![session.device, session.book_id, session.updated_at],
        read_session,
    )?;
    let mut paused = rows.collect::<Result<Vec<_>, _>>()?;
    paused.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(paused)
}

impl Store {
    pub fn sessions(&self, filter: SessionFilter) -> Result<Vec<Session>, Error> {
        let SessionFilter {
            book_id,
            device,
            status,
        } = filter;
        let connection = self.connect()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM sessions
             WHERE (?1 IS NULL OR book_id = ?1) AND (?2 IS NULL OR device = ?2)
                AND (?3 IS NULL OR status = ?3)
             ORDER BY updated_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![book_id, device, status], read_session)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn session(&self, id: &str) -> Result<Option<Session>, Error> {
        let connection = self.connect()?;
        Ok(connection
            .query_row(
                &format!("SELECT {COLUMNS} FROM sessions WHERE id = ?1"),
                [id],
                read_session,
            )
            .optional()?)
    }

    pub fn create_session(
        &self,
        book: &BookRecord,
        input: NewSession,
    ) -> Result<SessionChange, Error> {
        let NewSession {
            id,
            device,
            status,
            start,
            current_chapter_title,
            progress,
            selected_text,
            visible_text,
            started_at,
        } = input;
        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        let session = transaction.query_row(
            &format!(
                "INSERT INTO sessions ({COLUMNS}) VALUES (
                    :id, :book_id, :title, :author, :device, :status, :chapter, :block, :word,
                    :chapter, :chapter_title, :block, :word, :progress, :selected_text,
                    :visible_text, :time, CASE WHEN :status = 'ended' THEN :time END, :time
                ) RETURNING {COLUMNS}"
            ),
            named_params![
                ":id": id, ":book_id": book.id, ":title": book.title, ":author": book.author,
                ":device": device, ":status": status, ":chapter": start.chapter,
                ":block": start.block, ":word": start.word, ":chapter_title": current_chapter_title,
                ":progress": progress, ":selected_text": selected_text, ":visible_text": visible_text,
                ":time": started_at,
            ],
            read_session,
        )?;
        let paused = pause_other_books(&transaction, &session)?;
        transaction.commit()?;
        Ok(SessionChange { session, paused })
    }

    pub fn update_session(
        &self,
        id: &str,
        update: SessionUpdate,
    ) -> Result<Option<SessionChange>, Error> {
        let SessionUpdate {
            device,
            status,
            current,
            current_chapter_title,
            progress,
            selected_text,
            visible_text,
            updated_at,
        } = update;
        let mut connection = self.connect()?;
        let transaction = connection.transaction()?;
        let updated_session = transaction
            .query_row(
                &format!(
                    "UPDATE sessions SET device = coalesce(:device, device),
                    status = coalesce(:status, status),
                    current_chapter = coalesce(:chapter, current_chapter),
                    current_block = coalesce(:block, current_block),
                    current_word = coalesce(:word, current_word),
                    current_chapter_title = coalesce(:title, current_chapter_title),
                    progress = coalesce(:progress, progress),
                    selected_text = coalesce(:selected, selected_text),
                    visible_text = coalesce(:visible, visible_text),
                    ended_at = CASE
                        WHEN :status IS NULL THEN ended_at
                        WHEN :status = 'ended' THEN coalesce(ended_at, :time)
                    END,
                    updated_at = :time
                 WHERE id = :id RETURNING {COLUMNS}"
                ),
                named_params![
                    ":id": id, ":device": device, ":status": status,
                    ":chapter": current.map(|word| word.chapter),
                    ":block": current.map(|word| word.block),
                    ":word": current.map(|word| word.word), ":title": current_chapter_title,
                    ":progress": progress, ":selected": selected_text, ":visible": visible_text,
                    ":time": updated_at,
                ],
                read_session,
            )
            .optional()?;
        let change = updated_session
            .map(|session| {
                let paused = pause_other_books(&transaction, &session)?;
                Ok::<_, Error>(SessionChange { session, paused })
            })
            .transpose()?;
        transaction.commit()?;
        Ok(change)
    }

    pub fn delete_session(&self, id: &str) -> Result<bool, Error> {
        let connection = self.connect()?;
        Ok(connection.execute("DELETE FROM sessions WHERE id = ?1", [id])? != 0)
    }
}
