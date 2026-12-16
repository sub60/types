use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Query, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn named(name: &str) -> impl Query<Schema = Users, Columns = (i64, String)> {
    sql!(SELECT id, name FROM users WHERE name = {name}).all()
}

fn ids() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(SELECT id FROM users).all()
}

fn opaque() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(WITH n (id) AS ({ ids() }) SELECT id FROM n).all()
}

fn unnamed() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(WITH n AS ({ named("john") }) SELECT id FROM n).all()
}

fn too_few() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(WITH n (id) AS ({ named("john") }) SELECT id FROM n).all()
}

fn mismatched() -> impl Query<Schema = Users, Output = Vec<i64>> {
    sql!(
        WITH n (id, name) AS ({ named("john") })
        SELECT id FROM n WHERE name = 1
    )
    .all()
}

fn main() {}
