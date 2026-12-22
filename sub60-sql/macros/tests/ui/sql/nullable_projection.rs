use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn missing_nullable() -> impl Query<Schema = Users, Output = Vec<String>> {
    sql!(
        SELECT {r => users::name} FROM users AS u
        LEFT JOIN users AS r ON r.id = u.referrer
    )
    .all()
}

fn main() {}
