use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn names() -> impl Query<Schema = Users, Output = Vec<String>> {
    sql!(SELECT CASE WHEN id = 1 THEN name ELSE id END FROM users).all()
}

fn main() {}
