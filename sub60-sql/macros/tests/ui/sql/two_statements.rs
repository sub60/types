use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, Write, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn clear() -> impl Query<Write, Schema = Users, Output = ()> {
    sql!(DELETE FROM users; DELETE FROM users).execute()
}

fn main() {}
