use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Execute, Query, Schema, Write, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn too_few() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO users VALUES (1, "john")).execute()
}

fn too_many() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO users VALUES (1, "john", NULL, 4)).execute()
}

fn wrong_position() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO users VALUES ("john", 1, NULL)).execute()
}

fn too_few_selected() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO users (id, name) SELECT id FROM users).execute()
}

fn wrong_selected() -> Query<'static, Users, Execute, Write> {
    sql!(INSERT INTO users (id, name) SELECT name, id FROM users).execute()
}

fn main() {}
