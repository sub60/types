use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn different_types() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(SELECT id FROM users UNION SELECT name FROM users).all()
}

fn nullable_right_side() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(SELECT id FROM users UNION SELECT referrer FROM users).all()
}

fn main() {}
