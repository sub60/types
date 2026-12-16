use sub60_sql::sqlite::Sqlite;
use sub60_sql::{All, Any, Execute, Query, Schema, Write, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users {
    id: i64,
    name: str,
    #[named_only] #[read_only] name_length: i64,
    payload: Any,
    #[named_only] rowid: i64,
});

tables!(Users: users);

fn payloads() -> Query<'static, Users, All<String>> {
    sql!(SELECT payload FROM users).all()
}

fn set_length() -> Query<'static, Users, Execute, Write> {
    sql!(UPDATE users SET name_length = 1).execute()
}

fn insert_length() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO users (id, name, name_length) VALUES (1, "john", 4))
        .execute()
}

fn insert_positionally() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO users VALUES (1, "john", 4, NULL)).execute()
}

fn main() {}
