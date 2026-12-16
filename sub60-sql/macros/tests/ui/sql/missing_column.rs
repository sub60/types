use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn ids() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(SELECT id FROM users WHERE nmae = "john" ORDER BY nmae).all()
}

fn names() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(SELECT id FROM users WHERE nmae = "jack").all()
}

fn main() {}
