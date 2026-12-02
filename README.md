# starlex-data

`starlex-data` is the SQLite data layer for Starlex. It uses write-ahead logging (WAL) and provides Rust APIs for books, reading sessions, and book metadata. [Starlex on GitHub](https://github.com/r2d4/starlex) · [starlex.dev](https://starlex.dev)

## Migrations

Apply the add-only SQL migrations before starting Starlex. The library performs zero runtime migrations.

```sh
mise run migrate -- path/to/starlex.db
```

You can also set `STARLEX_DB_PATH` and run `mise run migrate`.
