use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn ids() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(SELECT id FROM users WHERE id > 1 {: i64}).all()
}

fn main() {}
