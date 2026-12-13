use sub60_sql::sqlite::Sqlite;
use sub60_sql::{All, Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn ids() -> Query<'static, Users, All<i64>> {
    sql!(SELECT u.id FROM users AS u JOIN users AS r ON referrer = u.id).all()
}

fn main() {}
