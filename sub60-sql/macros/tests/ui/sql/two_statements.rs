use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Execute, Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn clear() -> Query<'static, Users, Execute> {
    sql!(DELETE FROM users; DELETE FROM users).execute()
}

fn main() {}
