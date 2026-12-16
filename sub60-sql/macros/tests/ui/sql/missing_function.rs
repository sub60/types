use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn lengths() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(SELECT lenght(name) FROM users).all()
}

fn lowered() -> impl Query<Schema = Users, Output = Vec<String>> {
    sql!(SELECT lower(name, id) FROM users).all()
}

fn main() {}
