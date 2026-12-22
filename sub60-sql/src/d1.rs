use alloc::vec;
use core::panic::Location;
use core::{error, fmt, iter, slice};

use worker::js_sys::{self, Array, ArrayBuffer, Object, Uint8Array};
use worker::send::SendFuture;
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::worker_sys::types;

use crate::batch::{Decoder, ResultSets, Rows};
use crate::sqlite::Sqlite;
use crate::{Batch, Db, FetchError, Schema, Value, ValueRef};

/// A [`Db`] that runs queries on a Cloudflare D1 database.
///
/// D1 doesn't run every function that the [`Sqlite`] dialect declares. A query
/// that calls one of these compiles, but D1 rejects it when it runs:
///
/// - `sqlite_version`, `sqlite_source_id`, `unistr`, `json_pretty`, `if` and
///   `json_error_position` (D1 doesn't authorize them);
/// - `soundex` (D1's SQLite isn't built with it).
///
/// D1 also has SQLite's math functions, like `sqrt` and `pow`. The dialect
/// doesn't declare them because SQLite only has them when it's built with them.
pub struct D1 {
    database: worker::D1Database,
}

/// The error returned when a query on a [`D1`] database fails.
#[derive(Debug)]
pub enum D1Error {
    Database(String),
    Fetch(FetchError),
    /// A statement binds an integer that D1 would round because its absolute
    /// value is above 2^53.
    IntegerTooLarge {
        integer: i64,
        location: &'static Location<'static>,
    },
    UnexpectedValue(String),
}

struct D1ResultSets {
    result_sets:
        vec::IntoIter<(Array, ResultSetShape, &'static Location<'static>)>,
}

struct D1Rows {
    rows: Array,
    shape: ResultSetShape,
    location: &'static Location<'static>,
    index: u32,
    cells: Vec<Cell>,
}

/// The shape of the rows of a result set.
#[derive(Clone, Copy)]
enum ResultSetShape {
    /// [`raw()`](types::D1PreparedStatement::raw) returns arrays of values.
    Arrays,
    /// [`batch()`](types::D1Database::batch) returns objects mapping column
    /// names to values.
    Objects,
}

enum Cell {
    Blob(Vec<u8>),
    Null,
    Number(f64),
    Text(String),
}

impl D1 {
    pub fn new(database: worker::D1Database) -> Self {
        Self { database }
    }
}

impl Cell {
    fn as_value_ref(&self) -> ValueRef<'_> {
        match self {
            Self::Blob(bytes) => ValueRef::Blob(bytes),
            Self::Null => ValueRef::Null,
            Self::Number(number) => ValueRef::Number(*number),
            Self::Text(text) => ValueRef::Text(text.as_bytes()),
        }
    }
}

impl Db for D1 {
    type Dialect = Sqlite;
    type Error = D1Error;

    #[expect(clippy::too_many_lines)]
    fn run<B>(
        &self,
        batch: B,
    ) -> impl Future<Output = Result<B::Output, D1Error>> + Send
    where
        B: Batch<Schema: Schema<Dialect = Sqlite>> + Send,
    {
        let database =
            self.database.as_ref().unchecked_ref::<types::D1Database>();

        SendFuture::new(async move {
            let (statements, decoder) = batch.split();

            let prepared = Array::new();

            let mut locations = Vec::new();

            for statement in statements {
                let params = Array::new();

                let mut too_large = None;

                statement.encode_params(&mut |value| {
                    let value = match value {
                        Value::Blob(bytes) => Uint8Array::from(&*bytes).into(),
                        Value::Integer(integer)
                            if integer.unsigned_abs() > 1 << 53 =>
                        {
                            too_large.get_or_insert(integer);
                            return;
                        },
                        Value::Integer(integer) => {
                            JsValue::from_f64(integer as f64)
                        },
                        Value::Null => JsValue::NULL,
                        Value::Real(real) => JsValue::from_f64(real),
                        Value::Text(text) => JsValue::from_str(&text),
                    };
                    params.push(&value);
                });

                if let Some(integer) = too_large {
                    return Err(D1Error::IntegerTooLarge {
                        integer,
                        location: statement.location(),
                    });
                }

                let sql = statement.to_sql();

                prepared.push(database.prepare(&sql)?.bind(params)?.as_ref());

                locations.push(statement.location());
            }

            // We only use `batch()` for several statements because it returns
            // rows as objects, otherwise a single statement would also lose the
            // columns whose names repeat.
            //
            // TODO: run every batch with the binding's query() method once
            // Cloudflare stabilizes the d1_binding_jsrpc compatibility flag.
            let result_sets = if locations.is_empty() {
                Vec::new()
            } else if let [location] = *locations {
                let statement = prepared
                    .get(0)
                    .unchecked_into::<types::D1PreparedStatement>();

                let rows = JsFuture::from(statement.raw()?).await?;

                vec![(rows.unchecked_into(), ResultSetShape::Arrays, location)]
            } else {
                let results = JsFuture::from(database.batch(prepared)?).await?;

                results
                    .unchecked_into::<Array>()
                    .iter()
                    .zip(locations)
                    .map(|(result, location)| {
                        let rows = result
                            .unchecked_into::<types::D1Result>()
                            .results()?
                            .unwrap_or_default();
                        Ok((rows, ResultSetShape::Objects, location))
                    })
                    .collect::<Result<_, D1Error>>()?
            };

            let mut result_sets =
                D1ResultSets { result_sets: result_sets.into_iter() };

            let output = decoder.decode(&mut result_sets)?;

            assert!(
                result_sets.result_sets.next().is_none(),
                "a batch decodes the result set of every statement",
            );

            Ok(output)
        })
    }
}

impl ResultSets for D1ResultSets {
    type Error = D1Error;
    type Rows<'r>
        = D1Rows
    where
        Self: 'r;

    fn next(&mut self) -> Result<D1Rows, D1Error> {
        let (rows, shape, location) = self
            .result_sets
            .next()
            .expect("a batch decodes one result set per statement");

        Ok(D1Rows { rows, shape, location, index: 0, cells: Vec::new() })
    }
}

impl Rows for D1Rows {
    type Error = D1Error;
    type Row<'r> =
        iter::Map<slice::Iter<'r, Cell>, fn(&'r Cell) -> ValueRef<'r>>;

    #[expect(clippy::too_many_lines)]
    fn next(&mut self) -> Option<Result<Self::Row<'_>, D1Error>> {
        if self.index == self.rows.length() {
            return None;
        }

        let row = self.rows.get(self.index);

        let values = match self.shape {
            ResultSetShape::Arrays => row.unchecked_into::<Array>(),
            ResultSetShape::Objects => {
                let row = row.unchecked_into::<Object>();

                let keys = Object::keys(&row);

                // Every row has the same columns, so checking the first one is
                // enough.
                if self.index == 0
                    // A row with a single column can't be out of order.
                    && keys.length() > 1
                {
                    for key in keys.iter() {
                        let key = key.as_string().unwrap_or_default();
                        // We reject columns named like integers between 0 and
                        // 2^32 - 2 without leading zeros because JS objects put
                        // those keys before the others, otherwise the row's
                        // values would be read out of order.
                        //
                        // TODO: remove this once Cloudflare stabilizes the
                        // d1_binding_jsrpc compatibility flag.
                        let is_integer = key
                            .bytes()
                            .all(|b| b.is_ascii_digit())
                            && (key == "0" || !key.starts_with('0'))
                            && key.parse::<u32>().is_ok_and(|n| n != u32::MAX);
                        assert!(
                            !is_integer,
                            "the statement at {} returns a column named \
                             `{key}`. D1 can't keep that column in order when \
                             the statement runs in a batch, so rename it with \
                             `AS`",
                            self.location,
                        );
                    }
                }

                Object::values(&row)
            },
        };

        self.index += 1;

        self.cells.clear();

        for value in values.iter() {
            let cell = if value.is_null() {
                Cell::Null
            } else if let Some(number) = value.as_f64() {
                Cell::Number(number)
            } else if let Some(text) = value.as_string() {
                Cell::Text(text)
            } else if Array::is_array(&value) {
                let bytes = value
                    .unchecked_ref::<Array>()
                    .iter()
                    .map(|byte| byte.as_f64().map(|byte| byte as u8))
                    .collect::<Option<_>>();
                match bytes {
                    Some(bytes) => Cell::Blob(bytes),
                    None => {
                        return Some(Err(D1Error::UnexpectedValue(format!(
                            "{value:?}"
                        ))));
                    },
                }
            } else if let Some(buffer) = value.dyn_ref::<ArrayBuffer>() {
                Cell::Blob(Uint8Array::new(buffer).to_vec())
            } else {
                return Some(Err(D1Error::UnexpectedValue(format!(
                    "{value:?}"
                ))));
            };
            self.cells.push(cell);
        }

        Some(Ok(self.cells.iter().map(Cell::as_value_ref as fn(_) -> _)))
    }
}

impl fmt::Display for D1Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(message) => f.write_str(message),
            Self::Fetch(error) => error.fmt(f),
            Self::IntegerTooLarge { integer, location } => write!(
                f,
                "the statement at {location} binds {integer}, but D1 can only \
                 represent integers up to 2^53 exactly",
            ),
            Self::UnexpectedValue(value) => {
                write!(f, "D1 returned an unexpected value: {value}")
            },
        }
    }
}

impl error::Error for D1Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Fetch(error) => error.source(),
            Self::Database(_)
            | Self::IntegerTooLarge { .. }
            | Self::UnexpectedValue(_) => None,
        }
    }
}

impl From<FetchError> for D1Error {
    fn from(error: FetchError) -> Self {
        Self::Fetch(error)
    }
}

impl From<JsValue> for D1Error {
    fn from(value: JsValue) -> Self {
        let message = match value.dyn_ref::<js_sys::Error>() {
            Some(error) => String::from(error.message()),
            None => format!("{value:?}"),
        };
        Self::Database(message)
    }
}
