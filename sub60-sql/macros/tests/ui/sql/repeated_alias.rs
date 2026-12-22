use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn users() -> impl Query<Schema = Users, Output = Vec<(i64, String)>> {
    sql!(SELECT id AS key, name AS key FROM users).all()
}

fn main() {}
