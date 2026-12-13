use core::marker::PhantomData;

use crate::{Batch, Db, Schema};

/// A [`Db`] holding the tables of schema `S`.
pub struct Database<D, S> {
    db: D,
    schema: PhantomData<fn() -> S>,
}

impl<D: Db, S: Schema<Dialect = D::Dialect>> Database<D, S> {
    pub fn new(db: D) -> Self {
        Self { db, schema: PhantomData }
    }

    pub fn run<'a, B: Batch<'a, Schema = S> + Send>(
        &self,
        batch: B,
    ) -> impl Future<Output = Result<B::Output, D::Error>> + Send {
        self.db.run(batch)
    }

    #[cfg_attr(not(feature = "sqlite-in-memory"), expect(dead_code))]
    pub(crate) fn db(&self) -> &D {
        &self.db
    }
}
