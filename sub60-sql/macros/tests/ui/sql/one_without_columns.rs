use sub60_sql::sqlite::Sqlite;
use sub60_sql::{One, Query, Schema, Write, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn clear() -> Query<'static, Users, One<i64>, Write> {
    sql!(DELETE FROM users).one()
}

fn main() {}
