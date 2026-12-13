use sub60_sql::sqlite::Sqlite;
use sub60_sql::{All, Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn ids() -> Query<'static, Users, All<i64>> {
    sql!(SELECT id FROM users WHERE nmae = "john" ORDER BY nmae).all()
}

fn names() -> Query<'static, Users, All<i64>> {
    sql!(SELECT id FROM users WHERE nmae = "jack").all()
}

fn main() {}
