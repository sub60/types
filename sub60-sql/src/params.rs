//! The values bound to a statement's parameters.
//!
//! A statement holds the values of `sql!`'s binds as they were written. It
//! encodes them when it runs.

use crate::{Either, Encode, SqlType, Value};

pub type VisitColumns = fn(&mut dyn FnMut(usize, &'static str));

/// A trait for the values bound to a statement's parameters. The values form a
/// list of nested pairs that ends in `()`.
pub trait Params: Send {
    /// Calls `f` with each parameter, in order.
    fn each(&self, f: &mut dyn FnMut(&dyn Param));

    /// Calls `f` with the encoding of each value, in order.
    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>));
}

/// A trait for the values bound to one parameter.
pub trait Param: Send {
    /// Returns the SQL that takes the parameter's place in the statement.
    fn sql(&self) -> ParamSql<'_>;

    /// Calls `f` with the encoding of each value, in order.
    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>));
}

/// The SQL that takes a parameter's place in a statement.
pub enum ParamSql<'s> {
    /// The number of placeholders.
    Placeholders(usize),
    /// A projection in the SELECT list.
    Projection(&'s Fields),
    /// The SQL of another statement.
    Statement { fragments: &'static [&'static str], params: &'s dyn Params },
}

pub struct Fields {
    pub(crate) aliases: &'static [&'static str],
    pub(crate) slot: usize,
    pub(crate) columns: VisitColumns,
}

/// A value bound to one parameter.
pub struct Single<T>(pub T);

/// The items of a list bind.
pub struct List<T>(pub Vec<T>);

impl<T> FromIterator<T> for List<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Self(items.into_iter().collect())
    }
}

impl<P: Params + ?Sized> Params for Box<P> {
    fn each(&self, f: &mut dyn FnMut(&dyn Param)) {
        (**self).each(f);
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        (**self).encode(f);
    }
}

impl<L: Params, R: Params> Params for Either<L, R> {
    fn each(&self, f: &mut dyn FnMut(&dyn Param)) {
        match self {
            Self::Left(left) => left.each(f),
            Self::Right(right) => right.each(f),
        }
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        match self {
            Self::Left(left) => left.encode(f),
            Self::Right(right) => right.encode(f),
        }
    }
}

impl Params for () {
    fn each(&self, _: &mut dyn FnMut(&dyn Param)) {}

    fn encode<'s>(&'s self, _: &mut dyn FnMut(Value<'s>)) {}
}

impl<H: Param, T: Params> Params for (H, T) {
    fn each(&self, f: &mut dyn FnMut(&dyn Param)) {
        f(&self.0);
        self.1.each(f);
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        self.0.encode(f);
        self.1.encode(f);
    }
}

impl Param for Fields {
    fn sql(&self) -> ParamSql<'_> {
        ParamSql::Projection(self)
    }

    fn encode<'s>(&'s self, _: &mut dyn FnMut(Value<'s>)) {}
}

impl<T: Encode + Send> Param for Single<T> {
    fn sql(&self) -> ParamSql<'_> {
        ParamSql::Placeholders(1)
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        f(self.0.encode().into_value());
    }
}

impl<T: Encode + Send> Param for List<T> {
    fn sql(&self) -> ParamSql<'_> {
        ParamSql::Placeholders(self.0.len())
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        for item in &self.0 {
            f(item.encode().into_value());
        }
    }
}
