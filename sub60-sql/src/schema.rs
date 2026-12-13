use crate::SqlDialect;

pub trait Schema {
    type Dialect: SqlDialect;
}
