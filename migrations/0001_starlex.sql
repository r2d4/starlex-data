CREATE TABLE IF NOT EXISTS books (
    id TEXT PRIMARY KEY,
    filename TEXT NOT NULL,
    mtime_ms BIGINT NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    device TEXT NOT NULL,
    status TEXT NOT NULL,
    start_chapter BIGINT NOT NULL,
    start_block BIGINT NOT NULL,
    start_word BIGINT NOT NULL,
    current_chapter BIGINT NOT NULL,
    current_chapter_title TEXT NOT NULL,
    current_block BIGINT NOT NULL,
    current_word BIGINT NOT NULL,
    progress DOUBLE PRECISION NOT NULL,
    selected_text TEXT NOT NULL DEFAULT '',
    visible_text TEXT NOT NULL DEFAULT '',
    started_at BIGINT NOT NULL,
    ended_at BIGINT,
    updated_at BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS sessions_updated_at ON sessions (updated_at DESC);
CREATE INDEX IF NOT EXISTS sessions_book_updated_at ON sessions (book_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS meta (
    id TEXT PRIMARY KEY,
    book_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    start_chapter BIGINT,
    start_block BIGINT,
    start_word BIGINT,
    end_chapter BIGINT,
    end_block BIGINT,
    end_word BIGINT,
    data TEXT NOT NULL,
    created_at BIGINT NOT NULL,
    updated_at BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS meta_book_kind ON meta (book_id, kind);

CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at BIGINT NOT NULL
);
