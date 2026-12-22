use sub60_sql::sqlite::{InMemorySqlite, Sqlite, generate_tables};
use sub60_sql::{
    Batch,
    Decode,
    DecodeError,
    Encode,
    JsonArray,
    Query,
    Read,
    Schema,
    sql,
};

const SCHEMA: &str = include_str!("schemas/users.sql");

pub struct Users;

include!("schemas/users.rs");

#[derive(Debug, PartialEq)]
struct UserName(String);

impl Schema for Users {
    type Dialect = Sqlite;
}

impl Decode for UserName {
    type Sql<'r> = &'r str;

    fn decode(sql: &str) -> Result<Self, DecodeError> {
        Ok(Self(sql.to_owned()))
    }
}

impl Encode for UserName {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        &self.0
    }
}

#[test]
fn sql_runs_on_sqlite() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name)
        VALUES (1, "john"), (2, "jack's"), (3, "jill")
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(SELECT name FROM users ORDER BY id).all();

    assert_eq!(db.run_sync(query).unwrap(), ["john", "jack's", "jill"]);
}

#[test]
fn hole_binds_an_expression() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let user = (1i64, String::from("john"));

    let insert = sql!(INSERT INTO users (id, name) VALUES ({user.0}, {user.1}))
        .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(SELECT name FROM users WHERE id = {user.0}).one();

    assert_eq!(db.run_sync(query).unwrap(), "john");
}

#[test]
fn list_hole_binds_every_item() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name)
        VALUES (1, "john"), (2, "jack"), (3, "jill")
    )
    .execute();

    db.run_sync(insert).unwrap();

    let names = ["john", "jill"];

    let query =
        sql!(SELECT id FROM users WHERE name IN ({..names}) ORDER BY id).all();

    assert_eq!(db.run_sync(query).unwrap(), [1, 3]);
}

#[test]
fn list_hole_binds_owned_items() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name)
        VALUES (1, "john"), (2, "jack"), (3, "jill")
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT name FROM users WHERE id IN ({..[1i64, 2].map(|id| id + 1)})
        ORDER BY id
    )
    .all();

    assert_eq!(db.run_sync(query).unwrap(), ["jack", "jill"]);
}

#[test]
fn annotated_bind_checks_the_column() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let id = 1_i64;
    let name = UserName(String::from("john"));

    let insert =
        sql!(INSERT INTO users (id, name) VALUES ({id: i64}, {name: str}))
            .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(SELECT id FROM users WHERE name = {"john": str}).one();

    assert_eq!(db.run_sync(query).unwrap(), 1);
}

#[test]
fn annotated_list_bind_checks_every_item() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name)
        VALUES (1, "john"), (2, "jack"), (3, "jill")
    )
    .execute();

    db.run_sync(insert).unwrap();

    let names =
        [UserName(String::from("john")), UserName(String::from("jill"))];

    let query =
        sql!(SELECT id FROM users WHERE name IN ({..&names: str}) ORDER BY id)
            .all();

    assert_eq!(db.run_sync(query).unwrap(), [1, 3]);
}

#[test]
fn sql_value_types_check_their_values() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let key = [0xab_u8; 16];

    let query = sql!(SELECT {true: bool}, {key: [u8; 16]}).one();

    assert_eq!(db.run_sync(query).unwrap(), (true, key));
}

#[test]
fn column_annotations_check_the_schema() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let id = 1_i64;
    let name = UserName(String::from("john"));

    let insert = sql!(
        INSERT INTO users (id, name) VALUES ({id: users.id}, {&name: users.name})
    )
    .execute();

    db.run_sync(insert).unwrap();

    let names = [name];

    let query = sql!(
        SELECT id FROM users WHERE name IN ({..&names: users.name})
    )
    .one();

    assert_eq!(db.run_sync(query).unwrap(), 1);
}

#[test]
fn query_function_binds_a_borrowed_argument() {
    fn user_id(name: &str) -> impl Query<Schema = Users, Output = i64> {
        sql!(SELECT id FROM users WHERE name = {name: users.name}).one()
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute();

    db.run_sync(insert).unwrap();

    assert_eq!(db.run_sync(user_id("john")).unwrap(), 1);
}

#[test]
fn query_function_binds_text_borrowed_by_an_argument() {
    fn user_id(name: &UserName) -> impl Query<Schema = Users, Output = i64> {
        sql!(SELECT id FROM users WHERE name = {name: users.name}).one()
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute();

    db.run_sync(insert).unwrap();

    let name = UserName(String::from("john"));

    assert_eq!(db.run_sync(user_id(&name)).unwrap(), 1);
}

#[test]
fn query_function_binds_text_it_builds() {
    fn user_id(first_letter: char) -> impl Query<Schema = Users, Output = i64> {
        let name = format!("{first_letter}ohn");
        sql!(SELECT id FROM users WHERE name = {name: users.name}).one()
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute();

    db.run_sync(insert).unwrap();

    assert_eq!(db.run_sync(user_id('j')).unwrap(), 1);
}

#[test]
fn batch_runs_queries_borrowing_for_different_lifetimes() {
    fn user_count() -> impl Batch<Schema = Users, Output = i64> {
        sql!(SELECT count(*) FROM users).one()
    }

    fn user_id(name: &str) -> impl Batch<Schema = Users, Output = i64> {
        sql!(SELECT id FROM users WHERE name = {name: users.name}).one()
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute();

    db.run_sync(insert).unwrap();

    let name = String::from("john");

    assert_eq!(db.run_sync((user_count(), user_id(&name))).unwrap(), (1, 1));
}

#[test]
fn batch_of_selects_only_reads() {
    fn names_and_count()
    -> impl Batch<Schema = Users, Effect = Read, Output = (Vec<String>, i64)>
    {
        (
            sql!(SELECT name FROM users ORDER BY id).all(),
            sql!(WITH n AS (SELECT id FROM users) SELECT count(*) FROM n).one(),
        )
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute();

    db.run_sync(insert).unwrap();

    assert_eq!(
        db.run_sync(names_and_count()).unwrap(),
        (vec!["john".to_owned()], 1),
    );
}

#[test]
fn query_function_binds_an_owned_argument_encoded_as_static_text() {
    enum Name {
        John,
    }

    impl Encode for Name {
        type Sql<'a> = &'static str;

        fn encode(&self) -> &'static str {
            match self {
                Self::John => "john",
            }
        }
    }

    fn user_id(name: Name) -> impl Query<Schema = Users, Output = i64> {
        sql!(SELECT id FROM users WHERE name = {name: users.name}).one()
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute();

    db.run_sync(insert).unwrap();

    assert_eq!(db.run_sync(user_id(Name::John)).unwrap(), 1);
}

#[test]
fn nullable_column_takes_values_and_options() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let referrer = 1_i64;
    let no_referrer: Option<i64> = None;

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", {no_referrer}), (2, "jack", {referrer})
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(SELECT referrer FROM users ORDER BY id).all();

    assert_eq!(db.run_sync(query).unwrap(), [None, Some(1)]);
}

#[test]
fn values_encoded_as_owned_bind_where_optional_borrows_are_expected() {
    struct Note;

    impl Encode for Note {
        type Sql<'a> = String;

        fn encode(&self) -> String {
            String::from("hello")
        }
    }

    struct Key;

    impl Encode for Key {
        type Sql<'a> = [u8; 16];

        fn encode(&self) -> [u8; 16] {
            [0xab; _]
        }
    }

    struct Bytes;

    impl Encode for Bytes {
        type Sql<'a> = Vec<u8>;

        fn encode(&self) -> Vec<u8> {
            vec![0xcd]
        }
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO events (id, type, note)
        VALUES (1, "login", {Some(Note)}), (2, "logout", {Note})
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(SELECT note FROM events ORDER BY id).all();

    assert_eq!(
        db.run_sync(query).unwrap(),
        [Some(String::from("hello")), Some(String::from("hello"))]
    );

    let query = sql!(
        SELECT
            {Some(Key): Option<&[u8; 16]>},
            {Some(Bytes): Option<&[u8]>},
            {Bytes: Option<&[u8]>}
    )
    .one();

    assert_eq!(
        db.run_sync(query).unwrap(),
        (Some([0xab; 16]), Some(vec![0xcd]), Some(vec![0xcd]))
    );
}

#[test]
fn output_annotation_types_a_subquery() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john"), (2, "jack"))
            .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT
            (SELECT group_concat(name, ",") FROM users) {: Option<String>},
            (SELECT max(id) FROM users) AS max_id {: Option<i64>}
    )
    .one();

    assert_eq!(
        db.run_sync(query).unwrap(),
        (Some(String::from("john,jack")), Some(2))
    );
}

#[test]
fn output_annotation_types_an_expression() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john"), (2, "jack"))
            .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT CAST(id AS NUMERIC) AS score {: i64} FROM users ORDER BY id
    )
    .all();

    assert_eq!(db.run_sync(query).unwrap(), [1, 2]);
}

#[test]
fn arithmetic_has_types() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", NULL), (2, "jack", 1)
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT id * 10, id / 2, -id, name || "!", referrer + 1
        FROM users
        WHERE id = {1_i64} + 1
    )
    .one();

    assert_eq!(
        db.run_sync(query).unwrap(),
        (20, Some(1), -2, String::from("jack!"), Some(2))
    );
}

#[test]
fn output_annotation_reads_a_column_into_its_type() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert =
        sql!(INSERT INTO users (id, name) VALUES (1, "john")).execute();

    db.run_sync(insert).unwrap();

    let query = sql!(SELECT id, name {: UserName} FROM users).one();

    assert_eq!(
        db.run_sync(query).unwrap(),
        (1, UserName(String::from("john")))
    );
}

#[test]
fn casts_and_conditions_have_types() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", NULL), (2, "jack", 1)
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT
            CAST(id AS TEXT),
            referrer IS NULL,
            referrer = 1,
            EXISTS (SELECT 1 FROM users AS r WHERE r.referrer = u.id)
        FROM users AS u
        ORDER BY u.id
    )
    .all();

    assert_eq!(
        db.run_sync(query).unwrap(),
        [
            (String::from("1"), true, None, true),
            (String::from("2"), false, Some(true), false),
        ]
    );
}

#[test]
fn cte_and_subquery_columns_have_types() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", NULL), (2, "jack", 1), (3, "jill", 2)
    )
    .execute();

    db.run_sync(insert).unwrap();

    let cte = sql!(
        WITH named AS (SELECT id, name AS label FROM users)
        SELECT n.label FROM named AS n WHERE n.id = {2_i64}
    )
    .one();

    assert_eq!(db.run_sync(cte).unwrap(), "jack");

    let subquery =
        sql!(SELECT t.n FROM (SELECT count(*) AS n FROM users) AS t).one();

    assert_eq!(db.run_sync(subquery).unwrap(), 3);

    let recursive = sql!(
        WITH RECURSIVE chain (id, referrer) AS (
            SELECT id, referrer FROM users WHERE id = {3_i64}
            UNION ALL
            SELECT u.id, u.referrer
            FROM chain AS c
            CROSS JOIN users AS u ON u.id = c.referrer
        )
        SELECT c.id FROM chain AS c ORDER BY c.id
    )
    .all();

    assert_eq!(db.run_sync(recursive).unwrap(), [1, 2, 3]);
}

#[test]
fn dialect_types_function_calls() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "John", NULL), (2, "Jack", 1)
    )
    .execute();

    db.run_sync(insert).unwrap();

    let aggregates =
        sql!(SELECT count(*), max(referrer), sum(id) FROM users).one();

    assert_eq!(db.run_sync(aggregates).unwrap(), (2, Some(1), Some(3)));

    let scalars = sql!(
        SELECT
            LOWER(name), coalesce(referrer, 0), hex(id), unhex("ab"),
            substr(name, 2), trim(name)
        FROM users
        ORDER BY id
    )
    .all();

    assert_eq!(
        db.run_sync(scalars).unwrap(),
        [
            (
                String::from("john"),
                0,
                String::from("31"),
                Some(vec![0xab]),
                String::from("ohn"),
                String::from("John"),
            ),
            (
                String::from("jack"),
                1,
                String::from("32"),
                Some(vec![0xab]),
                String::from("ack"),
                String::from("Jack"),
            ),
        ]
    );
}

#[test]
fn dialect_types_variadic_and_conditional_calls() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", NULL), (2, "jack", 1)
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT
            coalesce(referrer, referrer, id),
            iif(id = 1, "first", id = 2, "second", "other"),
            max(id, 5, 3),
            typeof(name),
            printf("%s-%d", name, id),
            json_object("id", id),
            date("2026-12-13", "+1 day")
        FROM users
        ORDER BY id
    )
    .all();

    assert_eq!(
        db.run_sync(query).unwrap(),
        [
            (
                1,
                String::from("first"),
                5,
                String::from("text"),
                String::from("john-1"),
                String::from(r#"{"id":1}"#),
                Some(String::from("2026-12-14")),
            ),
            (
                1,
                String::from("second"),
                5,
                String::from("text"),
                String::from("jack-2"),
                String::from(r#"{"id":2}"#),
                Some(String::from("2026-12-14")),
            ),
        ]
    );
}

#[test]
#[expect(clippy::too_many_lines)]
fn case_subqueries_and_json_have_types() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", NULL), (2, "jack", 1)
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT
            CASE WHEN u.id = 1 THEN "first" ELSE "other" END,
            CASE u.id WHEN 2 THEN u.name END,
            (SELECT r.name FROM users AS r WHERE r.id = u.referrer),
            u.id BETWEEN 1 AND 1,
            u.referrer IN (1, 2),
            json_object("id", u.id) -> "$.id"
        FROM users AS u
        ORDER BY u.id
    )
    .all();

    assert_eq!(
        db.run_sync(query).unwrap(),
        [
            (
                String::from("first"),
                None,
                None,
                true,
                None,
                Some(String::from("1")),
            ),
            (
                String::from("other"),
                Some(String::from("jack")),
                Some(String::from("john")),
                false,
                Some(true),
                Some(String::from("2")),
            ),
        ]
    );

    let extracted = sql!(
        SELECT
            json_extract(json_object("id", id), "$.id") {: i64},
            json_object("id", id) ->> "$.id" {: i64}
        FROM users
        WHERE id = 2
    )
    .one();

    assert_eq!(db.run_sync(extracted).unwrap(), (2, 2));

    let ids = [1_i64, 2];

    let entries = sql!(
        SELECT j.type, j.parent, j.fullkey
        FROM json_each({JsonArray(ids.iter()): str}) AS j
        ORDER BY j.fullkey
    )
    .all();

    assert_eq!(
        db.run_sync(entries).unwrap(),
        [
            (String::from("integer"), None, String::from("$[0]")),
            (String::from("integer"), None, String::from("$[1]")),
        ]
    );
}

#[test]
fn inserts_and_updates_have_types() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let name = "john";

    let insert = sql!(INSERT INTO users VALUES (1, {name}, NULL)).execute();

    db.run_sync(insert).unwrap();

    let copy = sql!(
        INSERT INTO events (id, type)
        SELECT id, name || "!" FROM users
    )
    .execute();

    db.run_sync(copy).unwrap();

    let update = sql!(
        UPDATE users SET name = e.type
        FROM events AS e
        WHERE e.id = users.id
    )
    .execute();

    db.run_sync(update).unwrap();

    let query = sql!(
        SELECT u.name, e.type, e.note
        FROM users AS u JOIN events AS e ON e.id = u.id
    )
    .one();

    assert_eq!(
        db.run_sync(query).unwrap(),
        (String::from("john!"), String::from("john!"), None)
    );
}

#[test]
fn writes_after_a_cte_have_types() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let name = "john";

    let insert = sql!(
        WITH ids AS (SELECT 1 AS id UNION ALL SELECT 2)
        INSERT INTO users (id, name) SELECT id, {name} FROM ids
    )
    .execute();

    db.run_sync(insert).unwrap();

    let rename = sql!(
        WITH last AS (SELECT max(id) AS id FROM users)
        UPDATE users SET name = {"jack"} WHERE id = (SELECT id FROM last)
    )
    .execute();

    db.run_sync(rename).unwrap();

    let delete = sql!(
        WITH jacks AS (SELECT id FROM users WHERE name = "jack")
        DELETE FROM users WHERE id IN (SELECT id FROM jacks)
        RETURNING id, name
    )
    .one();

    assert_eq!(db.run_sync(delete).unwrap(), (2, String::from("jack")));
}

#[test]
fn bound_statement_is_the_body_of_a_cte() {
    fn users_named(
        name: &str,
    ) -> impl Query<
        Schema = Users,
        Columns = (i64, String),
        Output = Vec<(i64, String)>,
    > {
        sql!(SELECT id, name FROM users WHERE name = {name}).all()
    }

    fn referrer_names(
        users: impl Query<Schema = Users, Columns = (i64, String)>,
        min_id: i64,
    ) -> impl Query<Schema = Users, Output = Vec<String>> {
        sql!(
            WITH
                recent AS (SELECT id FROM users WHERE id >= {min_id}),
                named (id, name) AS MATERIALIZED ({users})
            SELECT r.name
            FROM named AS n
            JOIN recent AS c ON c.id = n.id
            JOIN users AS u ON u.id = n.id
            JOIN users AS r ON r.id = u.referrer
            WHERE n.name <> {"jack"}
        )
        .all()
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", NULL), (2, "jack", 1), (3, "jill", 2)
    )
    .execute();

    db.run_sync(insert).unwrap();

    assert_eq!(
        db.run_sync(users_named("jill")).unwrap(),
        [(3, String::from("jill"))],
    );

    let names = referrer_names(users_named("jill"), 2);

    assert_eq!(db.run_sync(names).unwrap(), ["jack"]);

    let count = sql!(
        WITH referred (id) AS ({
            sql!(SELECT id FROM users WHERE referrer IS NOT NULL).all()
        })
        SELECT count(*) FROM referred
    )
    .one();

    assert_eq!(db.run_sync(count).unwrap(), 2);
}

#[test]
fn binds_run_in_the_order_they_are_written() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let order = core::cell::RefCell::new(Vec::new());

    let push = |step: i64| {
        order.borrow_mut().push(step);
        step
    };

    let ids = sql!(
        WITH
            recent AS (SELECT id FROM users WHERE id >= {push(1)}),
            named (id) AS ({ {
                push(2);
                sql!(SELECT id FROM users).all()
            } })
        SELECT r.id FROM recent AS r JOIN named AS n ON n.id = r.id
        WHERE r.id <> {push(3)}
    )
    .all();

    db.run_sync(ids).unwrap();

    assert_eq!(order.into_inner(), [1, 2, 3]);
}

#[test]
#[expect(clippy::too_many_lines)]
fn outer_joins_make_columns_nullable() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name, referrer)
        VALUES (1, "john", NULL), (2, "jack", 1)
    )
    .execute();

    db.run_sync(insert).unwrap();

    let left = sql!(
        SELECT u.name, r.name
        FROM users AS u LEFT JOIN users AS r ON r.id = u.referrer
        ORDER BY u.id
    )
    .all();

    let right = sql!(
        SELECT u.name, r.name
        FROM users AS r RIGHT JOIN users AS u ON r.id = u.referrer
        ORDER BY u.id
    )
    .all();

    let expected = [
        (String::from("john"), None),
        (String::from("jack"), Some(String::from("john"))),
    ];

    assert_eq!(db.run_sync(left).unwrap(), expected);

    assert_eq!(db.run_sync(right).unwrap(), expected);

    let insert = sql!(INSERT INTO events (id, type) VALUES (1, "signup"));

    db.run_sync(insert.execute()).unwrap();

    let nested_left = sql!(
        SELECT u.name, r.name, e.type
        FROM users AS u
        LEFT JOIN (users AS r JOIN events AS e ON e.id = r.id)
            ON r.id = u.referrer
        ORDER BY u.id
    )
    .all();

    assert_eq!(
        db.run_sync(nested_left).unwrap(),
        [
            (String::from("john"), None, None),
            (
                String::from("jack"),
                Some(String::from("john")),
                Some(String::from("signup")),
            ),
        ]
    );

    let nested_right = sql!(
        SELECT u.name, r.name, e.type
        FROM users AS u
        JOIN (users AS r RIGHT JOIN events AS e ON e.id = r.id)
            ON e.id = u.id
    )
    .one();

    assert_eq!(
        db.run_sync(nested_right).unwrap(),
        (
            String::from("john"),
            Some(String::from("john")),
            String::from("signup"),
        )
    );
}

#[test]
fn named_only_read_only_and_untyped_columns() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(INSERT INTO users VALUES (1, "john", NULL)).execute();

    db.run_sync(insert).unwrap();

    let index = sql!(
        INSERT INTO users_fts (rowid, name) SELECT id, name FROM users
    )
    .execute();

    db.run_sync(index).unwrap();

    let query = "john";

    let matches = sql!(
        SELECT u.name, u.name_length
        FROM users AS u
        WHERE u.rowid IN (
            SELECT rowid FROM users_fts WHERE users_fts MATCH {query}
        )
    )
    .one();

    assert_eq!(db.run_sync(matches).unwrap(), (String::from("john"), 4));

    let names = sql!(
        SELECT name {: String} FROM users_fts WHERE users_fts MATCH "john"
    )
    .one();

    assert_eq!(db.run_sync(names).unwrap(), "john");

    let view = sql!(SELECT id, name FROM names).one();

    assert_eq!(db.run_sync(view).unwrap(), (1, String::from("john")));

    let fields = (referrals::name, referrals::referrer);
    let projected =
        sql!(SELECT {r => fields}, r.next_id FROM referrals AS r).one();
    assert_eq!(
        db.run_sync(projected).unwrap(),
        ((String::from("john"), None), 2)
    );

    let referrals = sql!(SELECT name, referrer, next_id FROM referrals).one();

    assert_eq!(
        db.run_sync(referrals).unwrap(),
        (String::from("john"), None, 2)
    );
}

#[test]
fn json_array_binds_as_text() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (id, name)
        VALUES (1, "john"), (2, "jack"), (3, "jill")
    )
    .execute();

    db.run_sync(insert).unwrap();

    let ids = [1_i64, 3];

    let query = sql!(
        SELECT name FROM users
        WHERE id IN (SELECT value FROM json_each({JsonArray(ids.iter()): str}))
        ORDER BY id
    )
    .all();

    assert_eq!(db.run_sync(query).unwrap(), ["john", "jill"]);
}

#[test]
fn tables_are_up_to_date() {
    let tables = generate_tables::<Users>(SCHEMA).unwrap();
    assert!(
        include_str!("schemas/users.rs").ends_with(&tables),
        concat!(
            "the generated schema file at ",
            env!("CARGO_MANIFEST_DIR"),
            "/tests/schemas/users.rs is out of date",
        ),
    );
}

#[test]
fn ui() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/sql/*.rs");
}

#[test]
fn reusable_projections() {
    use sub60_sql::Projection;

    fn user<P: Projection<users>>(
        id: i64,
        fields: P,
    ) -> impl Batch<Schema = Users, Output = Option<(i64, P::Output)>> {
        sql!(SELECT u.id, {u => fields} FROM users AS u WHERE u.id = {id})
            .optional()
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(sql!(INSERT INTO users (id, name) VALUES (1, "Ada")).execute())
        .unwrap();

    let profile = (users::name.read_as::<UserName>(), users::referrer);
    let row = db.run_sync(user(1, profile)).unwrap();
    assert_eq!(row, Some((1, (UserName("Ada".to_owned()), None))));
    assert_eq!(db.run_sync(user(2, users::name)).unwrap(), None);
}

#[test]
fn projected_columns_keep_their_alias_and_bind_order() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(
        sql!(INSERT INTO users (id, name) VALUES (1, "Ada"), (2, "Amy"))
            .execute(),
    )
    .unwrap();

    let fields = (users::name, (users::id, users::name));
    let query = sql!(
        SELECT {3i64: i64}, {b => fields}, {a => users::name}
        FROM users AS a JOIN users AS b ON a.id < b.id
        WHERE b.id = {2i64}
    )
    .one();

    let (n, (name, (id, repeated)), other) = db.run_sync(query).unwrap();
    assert_eq!((n, id), (3, 2));
    assert_eq!(name, "Amy");
    assert_eq!(name, repeated);
    assert_eq!(other, "Ada");
}

#[test]
fn one_mapping_can_read_from_one_alias_or_two() {
    use sub60_sql::MapRow;

    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(
        sql!(
            INSERT INTO users (id, name, referrer)
            VALUES (1, "Ada", NULL), (2, "Amy", 1)
        )
        .execute(),
    )
    .unwrap();

    let names = (users::name, users::name).map(|(a, b)| format!("{a}/{b}"));
    let query = sql!(
        SELECT {u => names}, {(u, r) => names}
        FROM users AS u JOIN users AS r ON r.id = u.referrer
    )
    .one();

    let (same, different) = db.run_sync(query).unwrap();
    assert_eq!(same, "Amy/Amy");
    assert_eq!(different, "Amy/Ada");
}

#[test]
fn repeated_aliases_keep_the_grouping_of_the_fields() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync((
        sql!(INSERT INTO users (id, name) VALUES (1, "Ada")).execute(),
        sql!(INSERT INTO events (id, [type]) VALUES (1, "signup")).execute(),
    ))
    .unwrap();

    let flat = (users::id, users::name, events::r#type);
    let nested = ((users::id, users::name), events::r#type);
    let query = sql!(
        SELECT {(u, u, e) => flat}, {(u, e) => nested}
        FROM users AS u JOIN events AS e ON e.id = u.id
    )
    .one();

    let (values, ((id, name), event)) = db.run_sync(query).unwrap();
    assert_eq!(values, (1, "Ada".to_owned(), "signup".to_owned()));
    assert_eq!(values, (id, name, event));
}

#[test]
fn map_sees_one_joined_row_and_batch_map_sees_the_collection() {
    use sub60_sql::MapRow;

    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(
        sql!(
            INSERT INTO users (id, name, referrer)
            VALUES (1, "Ada", NULL), (2, "Amy", 1), (3, "Ann", 2)
        )
        .execute(),
    )
    .unwrap();

    let name = users::name.map(|name| name.to_uppercase());
    let pair = ((users::id, name), users::name)
        .map(|((id, user), referrer)| format!("{id}: {user} via {referrer}"));

    let chain =
        (pair, users::name.nullable()).map(|(pair, previous)| match previous {
            Some(name) => format!("{pair} via {name}"),
            None => pair,
        });

    let query = sql!(
        SELECT {((u, r), p) => chain}
        FROM users AS u JOIN users AS r ON r.id = u.referrer
        LEFT JOIN users AS p ON p.id = r.referrer
        ORDER BY u.id
    )
    .all()
    .map(|pairs| pairs.join(", "));

    assert_eq!(
        db.run_sync(query).unwrap(),
        "2: AMY via Ada, 3: ANN via Amy via Ada"
    );
}

#[test]
fn a_cte_exposes_the_sql_columns_before_mapping() {
    use sub60_sql::MapRow;

    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(sql!(INSERT INTO users (id, name) VALUES (1, "Ada")).execute())
        .unwrap();

    let profile = (users::name, users::referrer)
        .map(|_| -> String { panic!("the inner query is never fetched") });
    let rows = sql!(SELECT u.id, {u => profile} FROM users AS u).all();

    let query = sql!(
        WITH people (id, name, referrer) AS ({rows})
        SELECT name, referrer FROM people WHERE id = {1i64}
    )
    .one();

    assert_eq!(db.run_sync(query).unwrap(), ("Ada".to_owned(), None));
}

#[test]
fn a_nullable_projection_reads_none_for_a_missing_row() {
    use sub60_sql::{MapRow, Projection};

    fn user() -> impl Projection<users, Output = (String, Option<i64>)> {
        (users::referrer, users::name).map(|(referrer, name)| (name, referrer))
    }

    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(
        sql!(
            INSERT INTO users (id, name, referrer)
            VALUES (1, "Ada", NULL), (2, "Amy", 1), (3, "Ann", 2)
        )
        .execute(),
    )
    .unwrap();

    let query = sql!(
        SELECT {(r, u) => (user().nullable(), user())}, u.id FROM users AS u
        LEFT JOIN users AS r ON r.id = u.referrer
        ORDER BY u.id
    )
    .all();

    let ada = ("Ada".to_owned(), None);
    let amy = ("Amy".to_owned(), Some(1));
    let ann = ("Ann".to_owned(), Some(2));
    assert_eq!(
        db.run_sync(query).unwrap(),
        [
            ((None, ada.clone()), 1),
            ((Some(ada), amy.clone()), 2),
            ((Some(amy), ann), 3),
        ]
    );
}

#[test]
fn a_cte_reads_the_columns_of_a_nullable_projection_as_nullable() {
    use sub60_sql::MapRow;

    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(
        sql!(
            INSERT INTO users (id, name, referrer)
            VALUES (1, "Ada", NULL), (2, "Amy", 1)
        )
        .execute(),
    )
    .unwrap();

    let referrer = (users::name, users::referrer).nullable();
    let rows = sql!(
        SELECT u.id, {r => referrer} FROM users AS u
        LEFT JOIN users AS r ON r.id = u.referrer
    )
    .all();

    let query = sql!(
        WITH referred (id, name, referrer) AS ({rows})
        SELECT name, referrer FROM referred ORDER BY id
    )
    .all();

    let rows: Vec<(Option<String>, Option<i64>)> = db.run_sync(query).unwrap();
    assert_eq!(rows, [(None, None), (Some("Ada".to_owned()), None)]);
}

#[test]
fn a_union_column_can_be_null_if_either_side_can() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(sql!(INSERT INTO users (id, name) VALUES (1, "Ada")).execute())
        .unwrap();

    let right_column =
        sql!(SELECT id FROM users UNION SELECT referrer FROM users).all();
    let right_null =
        sql!(SELECT id FROM users UNION SELECT NULL FROM users).all();
    let left_null =
        sql!(SELECT NULL FROM users UNION SELECT id FROM users).all();
    let neither =
        sql!(SELECT id FROM users UNION ALL SELECT id FROM users).all();

    assert_eq!(db.run_sync(right_column).unwrap(), [None, Some(1)]);
    assert_eq!(db.run_sync(right_null).unwrap(), [None, Some(1)]);
    assert_eq!(db.run_sync(left_null).unwrap(), [None, Some(1)]);
    assert_eq!(db.run_sync(neither).unwrap(), [1, 1]);
}

#[test]
fn a_union_of_binds_inserts_into_the_same_column() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let insert = sql!(
        INSERT INTO users (name) SELECT {"Ada"} UNION ALL SELECT {"Amy"}
    )
    .execute();
    db.run_sync(insert).unwrap();

    let query = sql!(SELECT name FROM users ORDER BY id).all();
    assert_eq!(db.run_sync(query).unwrap(), ["Ada", "Amy"]);
}

#[test]
fn an_except_column_has_the_type_of_the_left_side() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);
    db.run_sync(sql!(INSERT INTO users (id, name) VALUES (1, "Ada")).execute())
        .unwrap();

    let query =
        sql!(SELECT id FROM users EXCEPT SELECT referrer FROM users).all();

    let rows: Vec<i64> = db.run_sync(query).unwrap();
    assert_eq!(rows, [1]);
}

#[test]
fn a_column_next_to_an_aggregate_is_null_without_rows() {
    let db = InMemorySqlite::new::<Users>(SCHEMA);

    let query = sql!(SELECT name, count(*) FROM users).one();
    let row: (Option<String>, i64) = db.run_sync(query).unwrap();
    assert_eq!(row, (None, 0));

    // A group always has a row to read the column from.
    let query = sql!(SELECT name, count(*) FROM users GROUP BY name).all();
    let rows: Vec<(String, i64)> = db.run_sync(query).unwrap();
    assert_eq!(rows, []);

    // A window function doesn't turn the query into an aggregate one.
    let query = sql!(SELECT name, count(*) OVER () FROM users).all();
    let rows: Vec<(String, i64)> = db.run_sync(query).unwrap();
    assert_eq!(rows, []);

    // Neither does an aggregate in a subquery, or `max` with two arguments.
    let query = sql!(
        SELECT name, max(id, 1), (SELECT count(*) FROM events) FROM users
    )
    .all();
    let rows: Vec<(String, i64, Option<i64>)> = db.run_sync(query).unwrap();
    assert_eq!(rows, []);
}
