#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    derive_more::Display,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(untagged)]
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

#[cfg(feature = "sql")]
impl<L, R> sub60_sql::Encode for Either<L, R>
where
    L: sub60_sql::Encode + 'static,
    R: for<'a> sub60_sql::Encode<Sql<'a> = L::Sql<'a>> + 'static,
{
    type Sql<'a> = L::Sql<'a>;

    fn encode(&self) -> Self::Sql<'_> {
        match self {
            Self::Left(left) => left.encode(),
            Self::Right(right) => right.encode(),
        }
    }
}

#[cfg(feature = "sql")]
impl<L, R> sub60_sql::Decode for Either<L, R>
where
    L: sub60_sql::Decode,
    R: for<'r> sub60_sql::Decode<Sql<'r> = L::Sql<'r>>,
    for<'r> L::Sql<'r>: Copy,
{
    type Sql<'r> = L::Sql<'r>;

    fn decode(sql: Self::Sql<'_>) -> Result<Self, sub60_sql::DecodeError> {
        L::decode(sql)
            .map(Self::Left)
            .or_else(|_| R::decode(sql).map(Self::Right))
            .map_err(|_| sub60_sql::DecodeError::new::<Self>(sql))
    }
}
