include!("../runtime.env.rs");

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let result = db_path()
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "pass a database path or set STARLEX_DB_PATH",
            )
            .into()
        })
        .and_then(|path| starlex_data::migrate(&path));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            drop(writeln!(io::stderr().lock(), "{error}"));
            ExitCode::FAILURE
        }
    }
}
