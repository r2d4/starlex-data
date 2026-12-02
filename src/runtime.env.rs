use std::env;
use std::path::PathBuf;

fn db_path() -> Option<PathBuf> {
    env::args_os()
        .nth(1)
        .or_else(|| env::var_os("STARLEX_DB_PATH"))
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}
