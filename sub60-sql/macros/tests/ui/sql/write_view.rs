use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Execute, Query, Schema, Write, sql, table, tables, view};

pub struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(pub users { id: i64, name: str });

view!(pub names for Users = "CREATE VIEW names AS SELECT id, name FROM users");

tables!(Users: users, names);

fn rename() -> Query<'static, Users, Execute, Write> {
    sql!(UPDATE names SET name = "jack").execute()
}

fn insert() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO names VALUES (1, "john")).execute()
}

fn main() {}
