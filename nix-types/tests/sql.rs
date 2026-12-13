#![cfg(feature = "sql")]

use nix_types::{
    CacheSigningKey,
    CompressionAlgorithm,
    KeyOrSignatureName,
    StoreBasename,
    StoreHash,
    StoreName,
};
use sub60_sql::sqlite::{InMemorySqlite, Sqlite};
use sub60_sql::{Schema, sql, table, tables};

struct Main;

impl Schema for Main {
    type Dialect = Sqlite;
}

table!(narinfos {
    store_hash: [u8; 20],
    basename: str,
    name: str,
    compression: str,
    signing_key: str,
});

tables!(Main: narinfos);

const SCHEMA: &str = "
    CREATE TABLE narinfos (
        store_hash BLOB(20) NOT NULL,
        basename TEXT NOT NULL,
        name TEXT NOT NULL,
        compression TEXT NOT NULL,
        signing_key TEXT NOT NULL
    );
";

#[test]
fn values_roundtrip() {
    let db = InMemorySqlite::new::<Main>(SCHEMA);

    let store_hash = StoreHash::new([1; 20]);
    let name = "hello-2.12".parse::<StoreName>().unwrap();
    let basename = StoreBasename { hash: store_hash, name: name.clone() };
    let compression = CompressionAlgorithm::Zstd;
    let signing_key = CacheSigningKey::new(
        "cache.example.com-1".parse::<KeyOrSignatureName>().unwrap(),
        [2; 32],
    );

    let insert = sql!(
        INSERT INTO narinfos (
            store_hash, basename, name, compression, signing_key
        ) VALUES (
            {store_hash}, {&basename}, {&name}, {compression}, {&signing_key}
        )
    )
    .execute();

    db.run_sync(insert).unwrap();

    let query = sql!(
        SELECT
            store_hash {: StoreHash},
            basename {: StoreBasename},
            name {: StoreName},
            compression {: CompressionAlgorithm},
            signing_key {: CacheSigningKey}
        FROM narinfos
    )
    .one();

    let row = db.run_sync(query).unwrap();

    assert_eq!(row.0, store_hash);
    assert_eq!(row.1, basename);
    assert_eq!(row.2, name);
    assert_eq!(row.3, compression);
    assert_eq!(row.4, signing_key);
}
