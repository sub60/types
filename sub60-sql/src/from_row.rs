use crate::typing::{CanBeNull, Cons, Nullability};
use crate::{Decode, DecodeRowError, SqlType, ValueRef};

type NullabilityOf<T> = <<T as Decode>::Sql<'static> as SqlType>::Nullability;

pub trait FromRow: Sized {
    /// The tuple of the types of the row's columns.
    type Columns;

    /// Whether every column of the row can be NULL.
    type Nullability: Nullability;

    /// The individual column types in SQL order followed by `Tail`.
    type Prepend<Tail>;

    /// The same list as [`Prepend`](Self::Prepend) with column types that all
    /// allow NULL.
    type PrependNullable<Tail>;

    /// Decodes a row that an outer join may not find.
    ///
    /// The result is `None` if a column that can't be NULL is NULL.
    fn from_nullable_row(
        row: &mut Row<'_, '_>,
    ) -> Result<Option<Self>, DecodeRowError>;

    fn from_row(row: &mut Row<'_, '_>) -> Result<Self, DecodeRowError>;
}

/// Builds a Rust value from the decoded columns of one row.
pub trait RowDecoder: Sized {
    /// The column values before mapping.
    type Row: FromRow;
    /// The value after mapping.
    type Output;

    fn read(&self, row: Self::Row) -> Self::Output;
}

pub struct Row<'r, 'a> {
    values: &'r mut dyn Iterator<Item = ValueRef<'a>>,
    num_decoded: usize,
}

/// A row that's `None` when an outer join didn't find it.
pub struct NullableRow<R>(pub(crate) Option<R>);

impl<'a> Row<'_, 'a> {
    pub fn column<T: Decode>(&mut self) -> Result<T, DecodeRowError> {
        let index = self.num_decoded;

        self.next_value()?
            .decode()
            .map_err(|error| DecodeRowError::DecodeColumn { index, error })
    }

    pub(crate) fn decode<T: FromRow>(
        mut values: impl Iterator<Item = ValueRef<'a>>,
    ) -> Result<T, DecodeRowError> {
        let mut row = Row { values: &mut values, num_decoded: 0 };

        let decoded = T::from_row(&mut row)?;

        let num_decoded = row.num_decoded;

        match values.count() {
            0 => Ok(decoded),
            num_unused => {
                Err(DecodeRowError::UnusedColumns { num_decoded, num_unused })
            },
        }
    }

    fn next_value(&mut self) -> Result<ValueRef<'a>, DecodeRowError> {
        let value = self
            .values
            .next()
            .ok_or(DecodeRowError::MissingColumn { index: self.num_decoded })?;

        self.num_decoded += 1;

        Ok(value)
    }
}

impl<T: Decode> FromRow for T {
    type Columns = (T,);
    type Nullability = NullabilityOf<T>;
    type Prepend<Tail> = Cons<T, Tail>;
    type PrependNullable<Tail> =
        Cons<<NullabilityOf<T> as Nullability>::OrNull<T>, Tail>;

    fn from_nullable_row(
        row: &mut Row<'_, '_>,
    ) -> Result<Option<Self>, DecodeRowError> {
        let index = row.num_decoded;

        match row.next_value()? {
            ValueRef::Null if !NullabilityOf::<T>::CAN_BE_NULL => Ok(None),
            value => value
                .decode()
                .map(Some)
                .map_err(|error| DecodeRowError::DecodeColumn { index, error }),
        }
    }

    fn from_row(row: &mut Row<'_, '_>) -> Result<Self, DecodeRowError> {
        row.column()
    }
}

impl FromRow for () {
    type Columns = ();
    type Nullability = CanBeNull;
    type Prepend<Tail> = Tail;
    type PrependNullable<Tail> = Tail;

    fn from_nullable_row(
        _: &mut Row<'_, '_>,
    ) -> Result<Option<Self>, DecodeRowError> {
        Ok(Some(()))
    }

    fn from_row(_: &mut Row<'_, '_>) -> Result<Self, DecodeRowError> {
        Ok(())
    }
}

impl<R: FromRow> FromRow for NullableRow<R> {
    type Columns = (Self,);
    type Nullability = CanBeNull;
    type Prepend<Tail> = R::PrependNullable<Tail>;
    type PrependNullable<Tail> = R::PrependNullable<Tail>;

    fn from_nullable_row(
        row: &mut Row<'_, '_>,
    ) -> Result<Option<Self>, DecodeRowError> {
        Self::from_row(row).map(Some)
    }

    fn from_row(row: &mut Row<'_, '_>) -> Result<Self, DecodeRowError> {
        R::from_nullable_row(row).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tuple_decodes_columns_in_order() {
        let values =
            [ValueRef::Integer(1), ValueRef::Text(b"john"), ValueRef::Null];

        assert_eq!(
            Row::decode::<(i64, String, Option<bool>)>(values.into_iter())
                .unwrap(),
            (1, "john".to_owned(), None),
        );
    }

    #[test]
    fn nested_tuples_decode_consecutive_columns() {
        let values =
            [ValueRef::Integer(1), ValueRef::Integer(2), ValueRef::Integer(3)];

        assert_eq!(
            Row::decode::<((i64, i64), i64)>(values.into_iter()).unwrap(),
            ((1, 2), 3),
        );
    }

    #[test]
    fn nullable_row_that_was_not_found_consumes_its_columns() {
        type Rows = (NullableRow<(i64, String)>, i64);

        let values = [ValueRef::Null, ValueRef::Null, ValueRef::Integer(3)];

        let (NullableRow(row), last) =
            Row::decode::<Rows>(values.into_iter()).unwrap();

        assert_eq!(row, None);
        assert_eq!(last, 3);
    }

    #[test]
    fn nullable_row_that_was_found_keeps_its_null_columns() {
        let values = [ValueRef::Null, ValueRef::Integer(1)];

        let NullableRow(row) =
            Row::decode::<NullableRow<(Option<i64>, i64)>>(values.into_iter())
                .unwrap();

        assert_eq!(row, Some((None, 1)));
    }

    #[test]
    fn invalid_column_is_reported_with_its_index() {
        let values = [ValueRef::Integer(1), ValueRef::Null];

        let error = Row::decode::<(i64, i64)>(values.into_iter()).unwrap_err();

        assert_eq!(error.to_string(), "column 1: couldn't decode Null as i64",);
    }

    #[test]
    fn invalid_utf8_text_is_a_decode_error() {
        let values = [ValueRef::Text(&[0xff])];

        let error = Row::decode::<String>(values.into_iter()).unwrap_err();

        assert!(
            matches!(error, DecodeRowError::DecodeColumn { index: 0, .. }),
            "{error:?}",
        );
    }

    #[test]
    fn missing_column_is_reported_with_its_index() {
        let values = [ValueRef::Integer(1)];

        let error = Row::decode::<(i64, i64)>(values.into_iter()).unwrap_err();

        assert!(
            matches!(error, DecodeRowError::MissingColumn { index: 1 }),
            "{error:?}",
        );
    }

    #[test]
    fn unused_columns_are_rejected() {
        let values =
            [ValueRef::Integer(1), ValueRef::Integer(2), ValueRef::Integer(3)];

        let error = Row::decode::<i64>(values.into_iter()).unwrap_err();

        assert!(
            matches!(
                error,
                DecodeRowError::UnusedColumns { num_decoded: 1, num_unused: 2 },
            ),
            "{error:?}",
        );
    }
}
