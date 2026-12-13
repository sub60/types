use sub60_sql::sqlite::Sqlite;
use sub60_sql::{All, Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn sums() -> Query<'static, Users, All<i64>> {
    sql!(SELECT name + 1 FROM users).all()
}

fn main() {}
