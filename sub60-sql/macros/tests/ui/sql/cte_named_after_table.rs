use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn ids() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(WITH users AS (SELECT 1 AS id) SELECT id FROM users).all()
}

fn main() {}
