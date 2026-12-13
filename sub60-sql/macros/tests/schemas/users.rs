// Don't edit this file by hand. Run
// `cargo run -p sub60-sql-macros --example generate_tables_users` to
// regenerate it from the schema's SQL.

::sub60_sql::table!(pub users {
    id: i64,
    name: str,
    referrer: Option<i64>,
    #[named_only] #[read_only] name_length: i64,
    #[named_only] rowid: i64,
});

::sub60_sql::table!(pub events {
    id: i64,
    r#type: str,
    note: Option<&'static str>,
    #[named_only] rowid: i64,
});

::sub60_sql::table!(pub users_fts {
    name: ::sub60_sql::Any,
    #[named_only] users_fts: ::sub60_sql::Any,
    #[named_only] rank: ::sub60_sql::Any,
    #[named_only] rowid: i64,
});

::sub60_sql::view!(pub names for Users = "CREATE VIEW names AS SELECT id, name FROM users");

::sub60_sql::view!(pub referrals for Users = "CREATE VIEW referrals AS\nSELECT u.name, r.name AS referrer, u.id + 1 AS next_id\nFROM users AS u LEFT JOIN users AS r ON r.id = u.referrer");

::sub60_sql::tables!(Users:
    users,
    events,
    users_fts,
    names,
    referrals,
);
