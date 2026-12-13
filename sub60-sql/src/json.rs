use core::fmt::Write;

use crate::{Encode, SqlType, Value};

/// Binds a list of values as a single JSON array.
///
/// # Panics
///
/// This type's [`Encode`] impl will panic if one of the items in the list:
///
/// - encodes as a blob, because JSON can't represent bytes. To pass bytes you
///   can wrap each item in [`Hex`](crate::Hex) and decode it with `unhex` in
///   SQL;
///
/// - is a NaN or an infinite float, because JSON can't represent them.
pub struct JsonArray<I>(pub I);

/// A trait for the values that can be written as an element of a JSON array.
pub trait JsonElement {
    fn push_json(&self, json: &mut String);
}

impl<I> Encode for JsonArray<I>
where
    I: Iterator<Item: JsonElement> + Clone,
{
    type Sql<'a>
        = String
    where
        Self: 'a;

    fn encode(&self) -> String {
        let mut json = String::from("[");

        for (index, element) in self.0.clone().enumerate() {
            if index > 0 {
                json.push(',');
            }
            element.push_json(&mut json);
        }

        json.push(']');

        json
    }
}

impl<T: Encode> JsonElement for T {
    fn push_json(&self, json: &mut String) {
        let value = self.encode().into_value();

        match value {
            Value::Blob(_) => panic!(
                "JSON can't hold blobs, wrap them in Hex and decode them with \
                 unhex in the SQL"
            ),
            Value::Integer(integer) => {
                write!(json, "{integer}").expect("writing to a String");
            },
            Value::Null => json.push_str("null"),
            Value::Real(real) if !real.is_finite() => {
                panic!("JSON can't hold {real}");
            },
            Value::Real(real) => {
                write!(json, "{real:?}").expect("writing to a String");
            },
            Value::Text(text) => {
                json.push('"');
                for char in text.chars() {
                    match char {
                        '"' => json.push_str("\\\""),
                        '\\' => json.push_str("\\\\"),
                        char if char < ' ' => {
                            write!(json, "\\u{:04x}", u32::from(char))
                                .expect("writing to a String");
                        },
                        char => json.push(char),
                    }
                }
                json.push('"');
            },
        }
    }
}

macro_rules! impl_json_element_for_tuple {
    ($($T:ident),+) => {
        impl<$($T: JsonElement),+> JsonElement for ($($T,)+) {
            fn push_json(&self, json: &mut String) {
                #[expect(non_snake_case)]
                let ($($T,)+) = self;

                let elements = [$($T as &dyn JsonElement),+];

                json.push('[');

                for (index, element) in elements.into_iter().enumerate() {
                    if index > 0 {
                        json.push(',');
                    }
                    element.push_json(json);
                }

                json.push(']');
            }
        }
    };
}

impl_json_element_for_tuple!(A, B);
impl_json_element_for_tuple!(A, B, C);
impl_json_element_for_tuple!(A, B, C, D);
impl_json_element_for_tuple!(A, B, C, D, E);
impl_json_element_for_tuple!(A, B, C, D, E, F);
impl_json_element_for_tuple!(A, B, C, D, E, F, G);
impl_json_element_for_tuple!(A, B, C, D, E, F, G, H);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Hex;

    #[test]
    fn json_array_encodes_integers() {
        assert_eq!(JsonArray([1i64, -2].iter()).encode(), "[1,-2]");
    }

    #[test]
    fn json_array_encodes_none_as_null() {
        assert_eq!(JsonArray([Some(1i64), None].iter()).encode(), "[1,null]");
    }

    #[test]
    fn json_array_escapes_text() {
        assert_eq!(
            JsonArray(["a\"b\\c\n"].iter()).encode(),
            r#"["a\"b\\c\u000a"]"#,
        );
    }

    #[test]
    fn json_array_holds_hex_blobs() {
        let blobs = [[0xab_u8, 0x01]];

        assert_eq!(JsonArray(blobs.iter().map(Hex)).encode(), r#"["ab01"]"#);
    }

    #[test]
    #[should_panic(expected = "JSON can't hold blobs")]
    fn json_array_rejects_blobs() {
        JsonArray([[0xab_u8, 0x01]].iter()).encode();
    }

    #[test]
    #[should_panic(expected = "JSON can't hold NaN")]
    fn json_array_rejects_nan() {
        JsonArray([f64::NAN].iter()).encode();
    }

    #[test]
    #[should_panic(expected = "JSON can't hold inf")]
    fn json_array_rejects_infinity() {
        JsonArray([f64::INFINITY].iter()).encode();
    }

    #[test]
    fn json_array_writes_tuples_as_nested_arrays() {
        let rows = [(1i64, "john"), (2, "jack")];

        assert_eq!(
            JsonArray(rows.into_iter()).encode(),
            r#"[[1,"john"],[2,"jack"]]"#,
        );
    }

    #[cfg(feature = "sqlite-in-memory")]
    #[test]
    fn json_array_is_read_by_json_each() {
        use crate::params::Single;
        use crate::sqlite::{InMemorySqlite, Sqlite};
        use crate::{Schema, Statement};

        struct Users;

        impl Schema for Users {
            type Dialect = Sqlite;
        }

        let db = InMemorySqlite::new::<Users>(
            "
            CREATE TABLE users (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL
            );
            ",
        );

        let insert = Statement::new(
            &["INSERT INTO users (id, name) VALUES (1, 'john'), (2, 'jack'), \
               (3, 'jill')"],
            (),
        )
        .execute();

        db.run_sync(insert).unwrap();

        let ids: [i64; 2] = [1, 3];

        let query = Statement::new(
            &[
                "SELECT name FROM users WHERE id IN (SELECT value FROM \
                 json_each(",
                ")) ORDER BY id",
            ],
            (Single(JsonArray(ids.iter())), ()),
        )
        .all::<String>();

        assert_eq!(db.run_sync(query).unwrap(), ["john", "jill"]);
    }
}
