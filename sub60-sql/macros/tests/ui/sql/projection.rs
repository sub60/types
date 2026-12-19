use sub60_sql::sqlite::Sqlite;
use sub60_sql::{MapRow, Query, Schema, sql, table, tables};

struct Db;

impl Schema for Db {
    type Dialect = Sqlite;
}

table!(users { id: i64, name: str });
table!(posts { id: i64 });
tables!(Db: users, posts);

fn wrong_table() -> impl Query<Schema = Db, Output = Vec<i64>> {
    sql!(SELECT {u => posts::id} FROM users AS u).all()
}

fn grouped_cte() -> impl Query<Schema = Db, Output = Vec<i64>> {
    let fields = (users::id, users::name);
    let rows = sql!(SELECT u.id, {u => fields} FROM users AS u).all();
    sql!(WITH t (id, profile) AS ({rows}) SELECT id FROM t).all()
}

fn reversed_aliases() -> impl Query<Schema = Db, Output = Vec<i64>> {
    let pair = (users::id, posts::id).map(|(a, b)| a + b);
    sql!(SELECT {(p, u) => pair} FROM users AS u JOIN posts AS p ON p.id = u.id)
        .all()
}

fn missing_alias() -> impl Query<Schema = Db, Output = Vec<(i64, i64)>> {
    let pair = (users::id, posts::id);
    sql!(SELECT {u => pair} FROM users AS u).all()
}

fn wrong_arity() -> impl Query<Schema = Db, Output = Vec<(i64, i64)>> {
    let pair = (users::id, users::id);
    sql!(SELECT {(u, u, u) => pair} FROM users AS u).all()
}

fn main() {
    let _ = users::name.read_as::<i64>();
    let _ = sql!(SELECT {unknown => users::name} FROM users AS u);
    let _ = sql!(SELECT {u => users::id} AS id FROM users AS u);
    let _ = sql!(SELECT {u => users::id} FROM posts AS p LEFT JOIN users AS u ON u.id = p.id);
    let _ = sql!(SELECT u.id FROM users AS u WHERE {u => users::id} = 1);
}
