use rusqlite::types::Type;
use rusqlite::{OptionalExtension, Row, named_params, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Store, WordId};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Meta {
    pub id: String,
    pub book_id: String,
    pub kind: String,
    pub start: Option<WordId>,
    pub end: Option<WordId>,
    pub data: Value,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct MetaFilter {
    pub book_id: Option<String>,
    pub kind: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NewMeta {
    pub id: String,
    pub book_id: String,
    pub kind: String,
    pub start: Option<WordId>,
    pub end: Option<WordId>,
    pub data: Value,
    pub created_at: i64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MetaUpdate {
    pub kind: Option<String>,
    pub start: Option<Option<WordId>>,
    pub end: Option<Option<WordId>>,
    pub data: Option<Value>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DeletedMeta {
    pub id: String,
    pub book_id: String,
    pub kind: String,
}

const COLUMNS: &str = "id, book_id, kind, start_chapter, start_block, start_word, end_chapter,
    end_block, end_word, data, created_at, updated_at";

fn read_position(
    row: &Row<'_>,
    chapter: &str,
    block: &str,
    word: &str,
) -> rusqlite::Result<Option<WordId>> {
    match (row.get(chapter)?, row.get(block)?, row.get(word)?) {
        (Some(chapter_index), Some(block_index), Some(word_index)) => Ok(Some(WordId {
            chapter: chapter_index,
            block: block_index,
            word: word_index,
        })),
        _ => Ok(None),
    }
}

fn read_meta(row: &Row<'_>) -> rusqlite::Result<Meta> {
    let data_column = row.as_ref().column_index("data")?;
    let data_text = row.get_ref(data_column)?.as_str().map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(data_column, Type::Text, error.into())
    })?;
    let data = serde_json::from_str(data_text).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(data_column, Type::Text, error.into())
    })?;
    Ok(Meta {
        id: row.get("id")?,
        book_id: row.get("book_id")?,
        kind: row.get("kind")?,
        start: read_position(row, "start_chapter", "start_block", "start_word")?,
        end: read_position(row, "end_chapter", "end_block", "end_word")?,
        data,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

impl Store {
    pub fn meta(&self, filter: MetaFilter) -> Result<Vec<Meta>, Error> {
        let MetaFilter { book_id, kind } = filter;
        let connection = self.connect()?;
        let mut statement = connection.prepare(&format!(
            "SELECT {COLUMNS} FROM meta
             WHERE (?1 IS NULL OR book_id = ?1) AND (?2 IS NULL OR kind = ?2)
             ORDER BY updated_at DESC, id DESC"
        ))?;
        let rows = statement.query_map(params![book_id, kind], read_meta)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn create_meta(&self, input: NewMeta) -> Result<Meta, Error> {
        let NewMeta {
            id,
            book_id,
            kind,
            start,
            end,
            data,
            created_at,
        } = input;
        let data_text = serde_json::to_string(&data)?;
        let connection = self.connect()?;
        Ok(connection.query_row(
            &format!(
                "INSERT INTO meta ({COLUMNS}) VALUES (
                    :id, :book, :kind, :start_chapter, :start_block, :start_word,
                    :end_chapter, :end_block, :end_word, :data, :time, :time
                ) RETURNING {COLUMNS}"
            ),
            named_params![
                ":id": id, ":book": book_id, ":kind": kind, ":data": data_text, ":time": created_at,
                ":start_chapter": start.map(|position| position.chapter),
                ":start_block": start.map(|position| position.block),
                ":start_word": start.map(|position| position.word),
                ":end_chapter": end.map(|position| position.chapter),
                ":end_block": end.map(|position| position.block),
                ":end_word": end.map(|position| position.word),
            ],
            read_meta,
        )?)
    }

    pub fn update_meta(&self, id: &str, update: MetaUpdate) -> Result<Option<Meta>, Error> {
        let MetaUpdate {
            kind,
            start,
            end,
            data,
            updated_at,
        } = update;
        let start_position = start.flatten();
        let end_position = end.flatten();
        let data_text = data.as_ref().map(serde_json::to_string).transpose()?;
        let connection = self.connect()?;
        Ok(connection
            .query_row(
                &format!(
                    "UPDATE meta SET kind = coalesce(:kind, kind), data = coalesce(:data, data),
                    start_chapter = CASE WHEN :set_start THEN :start_chapter ELSE start_chapter END,
                    start_block = CASE WHEN :set_start THEN :start_block ELSE start_block END,
                    start_word = CASE WHEN :set_start THEN :start_word ELSE start_word END,
                    end_chapter = CASE WHEN :set_end THEN :end_chapter ELSE end_chapter END,
                    end_block = CASE WHEN :set_end THEN :end_block ELSE end_block END,
                    end_word = CASE WHEN :set_end THEN :end_word ELSE end_word END,
                    updated_at = :time
                 WHERE id = :id RETURNING {COLUMNS}"
                ),
                named_params![
                    ":id": id, ":kind": kind, ":data": data_text, ":time": updated_at,
                    ":set_start": start.is_some(), ":set_end": end.is_some(),
                    ":start_chapter": start_position.map(|position| position.chapter),
                    ":start_block": start_position.map(|position| position.block),
                    ":start_word": start_position.map(|position| position.word),
                    ":end_chapter": end_position.map(|position| position.chapter),
                    ":end_block": end_position.map(|position| position.block),
                    ":end_word": end_position.map(|position| position.word),
                ],
                read_meta,
            )
            .optional()?)
    }

    pub fn delete_meta(&self, id: &str) -> Result<Option<DeletedMeta>, Error> {
        let connection = self.connect()?;
        Ok(connection
            .query_row(
                "DELETE FROM meta WHERE id = ?1 RETURNING id, book_id, kind",
                [id],
                |row| {
                    Ok(DeletedMeta {
                        id: row.get(0)?,
                        book_id: row.get(1)?,
                        kind: row.get(2)?,
                    })
                },
            )
            .optional()?)
    }
}
