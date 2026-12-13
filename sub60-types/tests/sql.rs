#![cfg(feature = "sql")]

use sub60_sql::sqlite::{InMemorySqlite, Sqlite};
use sub60_sql::{Schema, sql, table, tables};
use sub60_types::{
    AccountId,
    CacheId,
    CacheName,
    CommitSha,
    Expiration,
    Principal,
    SecretTokenHash,
    Timestamp,
};

struct Main;

impl Schema for Main {
    type Dialect = Sqlite;
}

table!(caches {
    public_id: [u8; 16],
    name: str,
    created_by: [u8; 16],
    token_hash: [u8; 32],
    created_at: i64,
    expires_at: Option<i64>,
    commit_sha: str,
});

tables!(Main: caches);

const SCHEMA: &str = "
    CREATE TABLE caches (
        public_id BLOB(16) NOT NULL,
        name TEXT NOT NULL,
        created_by BLOB(16) NOT NULL,
        token_hash BLOB(32) NOT NULL,
        created_at INTEGER NOT NULL,
        expires_at INTEGER,
        commit_sha TEXT NOT NULL
    );
";

#[test]
fn values_roundtrip() {
    let id = CacheId::new([1; 15]);
    let name = "cache".parse::<CacheName>().unwrap();
    let principal = Principal::Account(AccountId::new([2; 15]));
    let token_hash = SecretTokenHash::new([3; 32]);
    let created_at = Timestamp::from_secs(1_700_000_000);
    let commit_sha = "0123456789abcdef0123456789abcdef01234567"
        .parse::<CommitSha>()
        .unwrap();

    for expires_at in
        [Expiration::Never, Expiration::At(Timestamp::from_secs(1))]
    {
        let db = InMemorySqlite::new::<Main>(SCHEMA);

        let insert = sql!(
            INSERT INTO caches (
                public_id, name, created_by, token_hash, created_at,
                expires_at, commit_sha
            ) VALUES (
                {id}, {&name}, {principal}, {token_hash}, {created_at},
                {expires_at}, {&commit_sha}
            )
        )
        .execute();

        db.run_sync(insert).unwrap();

        let query = sql!(
            SELECT
                public_id {: CacheId},
                name {: CacheName},
                created_by {: Principal},
                token_hash {: SecretTokenHash},
                created_at {: Timestamp},
                expires_at {: Expiration},
                commit_sha {: CommitSha}
            FROM caches
        )
        .one();

        let row = db.run_sync(query).unwrap();

        assert_eq!(row.0, id);
        assert_eq!(row.1, name);
        assert_eq!(row.2, principal);
        assert_eq!(row.3, token_hash);
        assert_eq!(row.4, created_at);
        assert_eq!(row.5, expires_at);
        assert_eq!(row.6, commit_sha);
    }
}
