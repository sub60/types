use crate::from_row::{Row, RowDecoder};
use crate::typing::{Exposes, Nil, Sources};
use crate::{DecodeRowError, FromRow, PerAlias, Projection};

macro_rules! prepend {
    ($tail:ty;) => { $tail };
    ($tail:ty; $head:ident $(, $rest:ident)*) => {
        <$head as FromRow>::Prepend<prepend!($tail; $($rest),*)>
    };
}

macro_rules! tuples {
    ([$($done:tt)*] $i:tt: $T:ident $(, $j:tt: $U:ident)*) => {
        tuples!(@impl $($done)* $i: $T);
        tuples!([$($done)* $i: $T,] $($j: $U),*);
    };
    ([$($done:tt)*]) => {};
    (@impl $($i:tt: $T:ident),+) => {
        impl<$($T: FromRow),+> FromRow for ($($T,)+) {
            type Columns = Self;
            type Prepend<Tail> = prepend!(Tail; $($T),+);

            fn from_row(row: &mut Row<'_, '_>) -> Result<Self, DecodeRowError> {
                Ok(($($T::from_row(row)?,)+))
            }
        }

        #[diagnostic::do_not_recommend]
        impl<$($T),+, List, const COUNT: usize> Exposes<List, COUNT> for ($($T,)+)
        where
            Self: FromRow<Prepend<Nil> = List>,
        {}

        impl<$($T: RowDecoder),+> RowDecoder for ($($T,)+) {
            type Row = ($($T::Row,)+);
            type Output = ($($T::Output,)+);

            fn read(&self, row: Self::Row) -> Self::Output {
                ($(self.$i.read(row.$i),)+)
            }
        }

        impl<$($T: Sources),+> Sources for ($($T,)+) {
            type Tables = ($($T::Tables,)+);
        }

        impl<Source, $($T: Projection<Source = Source>),+> Projection for ($($T,)+) {
            type Source = Source;

            fn columns(first: usize, visit: &mut dyn FnMut(usize, &'static str)) -> usize {
                // We reuse the first alias because a tuple like (users::id,
                // users::name) reads both fields from one user.
                let mut end = first;
                $(end = end.max($T::columns(first, visit));)+
                end
            }
        }

        impl<$($T: Projection),+> Projection for PerAlias<($($T,)+)> {
            type Source = ($($T::Source,)+);

            fn columns(mut next: usize, visit: &mut dyn FnMut(usize, &'static str)) -> usize {
                $(next = $T::columns(next, visit);)+
                next
            }
        }
    };
}

tuples!([] 0: A, 1: B, 2: C, 3: D, 4: E, 5: F, 6: G,
    7: H, 8: I, 9: J, 10: K, 11: L, 12: M, 13: N,
    14: O, 15: P);
