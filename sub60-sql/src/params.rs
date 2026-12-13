//! The values bound to a statement's parameters.
//!
//! A statement holds the values of `sql!`'s binds as they were written. It
//! encodes them when it runs.

use crate::{Encode, SqlType, Value};

/// A trait for the values bound to a statement's parameters. The values form a
/// list of nested pairs that ends in `()`.
pub trait Params: Send {
    /// Calls `f` with the number of values of each parameter, in order.
    fn counts(&self, f: &mut dyn FnMut(usize));

    /// Calls `f` with the encoding of each value, in order.
    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>));
}

/// A trait for the values bound to one parameter.
pub trait Param: Send {
    /// The number of values bound to the parameter.
    fn count(&self) -> usize;

    /// Calls `f` with the encoding of each value, in order.
    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>));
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

impl Params for () {
    fn counts(&self, _: &mut dyn FnMut(usize)) {}

    fn encode<'s>(&'s self, _: &mut dyn FnMut(Value<'s>)) {}
}

impl<H: Param, T: Params> Params for (H, T) {
    fn counts(&self, f: &mut dyn FnMut(usize)) {
        f(self.0.count());
        self.1.counts(f);
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        self.0.encode(f);
        self.1.encode(f);
    }
}

impl<T: Encode + Send> Param for Single<T> {
    fn count(&self) -> usize {
        1
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        f(self.0.encode().into_value());
    }
}

impl<T: Encode + Send> Param for List<T> {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn encode<'s>(&'s self, f: &mut dyn FnMut(Value<'s>)) {
        for item in &self.0 {
            f(item.encode().into_value());
        }
    }
}
