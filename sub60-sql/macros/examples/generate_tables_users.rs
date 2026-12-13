//! Regenerates the tables of the `sql!` tests from their schema.

use core::error::Error;

use sub60_sql::Schema;
use sub60_sql::sqlite::{Sqlite, generate_tables};

const HEADER: &str = concat!(
    "// Don't edit this file by hand. Run\n// `cargo run -p ",
    env!("CARGO_PKG_NAME"),
    " --example ",
    env!("CARGO_BIN_NAME"),
    "` to\n// regenerate it from the schema's SQL.",
);

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

fn main() -> Result<(), Box<dyn Error>> {
    let sql = include_str!("../tests/schemas/users.sql");
    let tables = generate_tables::<Users>(sql)?;
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/schemas/users.rs");
    std::fs::write(path, format!("{HEADER}\n\n{tables}"))?;
    Ok(())
}
