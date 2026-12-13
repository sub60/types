use sub60_sql::sqlite::Sqlite;
use sub60_sql::{All, Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn referrers() -> Query<'static, Users, All<i64>> {
    sql!(SELECT referrer FROM users).all()
}

fn referrer_ids() -> Query<'static, Users, All<i64>> {
    sql!(
        SELECT r.id
        FROM users AS u LEFT JOIN users AS r ON r.id = u.referrer
    )
    .all()
}

fn main() {}
