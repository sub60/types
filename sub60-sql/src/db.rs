use core::error::Error;

use crate::{Batch, Schema, SqlDialect};

pub trait Db {
    type Dialect: SqlDialect;

    type Error: Error;

    fn run<'a, B>(
        &self,
        batch: B,
    ) -> impl Future<Output = Result<B::Output, Self::Error>> + Send
    where
        B: Batch<'a, Schema: Schema<Dialect = Self::Dialect>> + Send;
}
