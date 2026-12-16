use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Batch, Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn ids() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(
        WITH n (id) AS ({
            sql!(SELECT id FROM users).all().map(|ids: Vec<i64>| ids)
        })
        SELECT id FROM n
    )
    .all()
}

fn main() {}
