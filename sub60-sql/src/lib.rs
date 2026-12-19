//! TODO: docs.

extern crate alloc;
// This crate refers to itself as `sub60_sql` because `name!` expands to
// `::sub60_sql::typing::Char`, otherwise its uses here wouldn't resolve.
extern crate self as sub60_sql;

mod batch;
#[cfg(feature = "d1")]
pub mod d1;
mod database;
mod db;
mod decode;
mod encode;
mod from_row;
mod json;
#[doc(hidden)]
pub mod params;
mod projection;
mod query;
mod schema;
mod sql_dialect;
mod sql_type;
pub mod sqlite;
mod tuple;
#[doc(hidden)]
pub mod typing;
mod value;

pub use batch::{Batch, Effect, Either, Map, Read, Ready, Write};
pub use database::Database;
pub use db::Db;
pub use decode::{Decode, DecodeError};
pub use encode::{Encode, Hex};
pub(crate) use from_row::{FromRow, Row};
pub use json::JsonArray;
pub use projection::{Column, PerAlias, Projection, per_alias};
pub use query::{
    All,
    DecodeRowError,
    Execute,
    Fetch,
    FetchError,
    One,
    Optional,
    Query,
    Statement,
};
pub use schema::Schema;
pub use sql_dialect::SqlDialect;
pub use sql_type::SqlType;
pub use sub60_sql_macros::{sql, table, tables, view};
pub use typing::Any;
pub(crate) use value::{Value, ValueRef};
