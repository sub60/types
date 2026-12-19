use crate::from_row::{Row, RowDecoder};
use crate::typing::{Exposes, Nil, Sources, Table};
use crate::{DecodeRowError, FromRow, Projection};

macro_rules! prepend {
    ($tail:ty;) => { $tail };
    ($tail:ty; $head:ident $(, $rest:ident)*) => {
        <$head as FromRow>::Prepend<prepend!($tail; $($rest),*)>
    };
}

macro_rules! tuples {
    ([$($done:tt)*] $i:tt: $T:ident $S:ident $(, $j:tt: $U:ident $V:ident)*) => {
        tuples!(@impl $($done)* $i: $T $S);
        tuples!([$($done)* $i: $T $S,] $($j: $U $V),*);
    };
    ([$($done:tt)*]) => {};
    (@impl $($i:tt: $T:ident $S:ident),+) => {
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

        #[diagnostic::do_not_recommend]
        impl<S: Table, $($T: Projection<S>),+> Projection<S> for ($($T,)+) {
            fn columns(first: usize, visit: &mut dyn FnMut(usize, &'static str)) -> usize {
                $($T::columns(first, visit);)+
                first + 1
            }
        }

        #[diagnostic::do_not_recommend]
        impl<$($S, $T: Projection<$S>),+> Projection<($($S,)+)> for ($($T,)+) {
            fn columns(mut next: usize, visit: &mut dyn FnMut(usize, &'static str)) -> usize {
                $(next = $T::columns(next, visit);)+
                next
            }
        }
    };
}

tuples!([] 0: A S0, 1: B S1, 2: C S2, 3: D S3, 4: E S4, 5: F S5,
    6: G S6, 7: H S7, 8: I S8, 9: J S9, 10: K S10, 11: L S11,
    12: M S12, 13: N S13, 14: O S14, 15: P S15);
