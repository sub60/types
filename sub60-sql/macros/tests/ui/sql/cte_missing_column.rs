use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, Write, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn names() -> impl Query<Schema = Users, Output = Vec<String>> {
    sql!(WITH n AS (SELECT name FROM users) SELECT n.nmae FROM n).all()
}

fn copy_names() -> impl Query<Write, Schema = Users, Output = ()> {
    sql!(
        WITH n AS (SELECT name FROM users)
        INSERT INTO users (id, name) SELECT 1, n.nmae FROM n
    )
    .execute()
}

fn main() {}
