use crate::{Decode, DecodeRowError, ValueRef};

pub trait FromRow: Sized {
    /// The tuple of the types of the row's columns.
    type Columns;

    fn from_row(row: &mut Row<'_, '_>) -> Result<Self, DecodeRowError>;
}

pub struct Row<'r, 'a> {
    values: &'r mut dyn Iterator<Item = ValueRef<'a>>,
    num_decoded: usize,
}

impl<'a> Row<'_, 'a> {
    pub fn column<T: Decode>(&mut self) -> Result<T, DecodeRowError> {
        let index = self.num_decoded;

        let value = self
            .values
            .next()
            .ok_or(DecodeRowError::MissingColumn { index })?;

        self.num_decoded += 1;

        value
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
}

impl<T: Decode> FromRow for T {
    type Columns = (T,);

    fn from_row(row: &mut Row<'_, '_>) -> Result<Self, DecodeRowError> {
        row.column()
    }
}

impl FromRow for () {
    type Columns = ();

    fn from_row(_: &mut Row<'_, '_>) -> Result<Self, DecodeRowError> {
        Ok(())
    }
}

macro_rules! impl_from_row_for_tuple {
    ($($T:ident),+) => {
        impl<$($T: FromRow),+> FromRow for ($($T,)+) {
            type Columns = Self;

            fn from_row(row: &mut Row<'_, '_>) -> Result<Self, DecodeRowError> {
                Ok(($($T::from_row(row)?,)+))
            }
        }
    };
}

impl_from_row_for_tuple!(A);
impl_from_row_for_tuple!(A, B);
impl_from_row_for_tuple!(A, B, C);
impl_from_row_for_tuple!(A, B, C, D);
impl_from_row_for_tuple!(A, B, C, D, E);
impl_from_row_for_tuple!(A, B, C, D, E, F);
impl_from_row_for_tuple!(A, B, C, D, E, F, G);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I, J);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I, J, K);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I, J, K, L);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I, J, K, L, M);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I, J, K, L, M, N);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O);
impl_from_row_for_tuple!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P);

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
