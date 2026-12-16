use sub60_sql::sqlite::Sqlite;
use sub60_sql::{Batch, Read, Schema, sql, table, tables};

struct Users;

impl Schema for Users {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str, referrer: Option<i64> });

tables!(Users: users);

fn add_john() -> impl Batch<Schema = Users, Effect = Read, Output = ((), i64)> {
    (
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute(),
        sql!(SELECT count(*) FROM users).one(),
    )
}

fn copy_john() -> impl Batch<Schema = Users, Effect = Read, Output = ()> {
    sql!(
        WITH john AS (SELECT id, name FROM users WHERE name = "john")
        INSERT INTO users (id, name) SELECT id + 1, name FROM john
    )
    .execute()
}

fn count_deleted() -> impl Batch<Schema = Users, Effect = Read, Output = i64> {
    sql!(
        SELECT count(*) FROM users
        WHERE id IN (DELETE FROM users RETURNING id)
    )
    .one()
}

fn main() {}
