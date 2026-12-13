//! TODO: docs.

use serde::de::value::MapDeserializer;
use serde::de::{self, Visitor};

use crate::body::{self, Decode};
use crate::{PathParams, PathParamsError};

/// A request's head with path parameters `P` and query parameters `Q`.
pub type WithQuery<P, Q> = WithParts<P, Q, ()>;

/// A request's head with path parameters `P` and header parameters `H`.
pub type WithHeaders<P, H> = WithParts<P, (), H>;

/// The part of a request that comes before its body.
pub trait Head {
    /// TODO: docs.
    type Path: PathParams;

    /// TODO: docs.
    type Query: schemars::JsonSchema;

    /// TODO: docs.
    type Headers: schemars::JsonSchema;

    /// TODO: docs.
    fn from_parts(
        path: Self::Path,
        query: Self::Query,
        headers: Self::Headers,
    ) -> Self;
}

/// TODO: docs.
#[derive(Debug, derive_more::Display, cauchy::Error)]
pub enum HeadDecodeError {
    /// The request's path doesn't parse into the path parameters.
    #[display("the request's path is invalid: {_0}")]
    Path(PathParamsError),

    /// The request's query string doesn't parse into the query parameters.
    #[display("the request's query string is invalid: {_0}")]
    Query(serde_urlencoded::de::Error),

    /// The request's headers don't parse into the header parameters.
    #[display("the request's headers are invalid: {_0}")]
    Headers(de::value::Error),
}

/// TODO: docs.
#[derive(Debug, derive_more::Display, cauchy::Error)]
pub enum BodyDecodeError<E> {
    /// The request's `Content-Type` isn't the body's media type.
    #[display("the request's Content-Type must be {expected}")]
    MediaType {
        /// The body's media type.
        expected: &'static str,
    },

    /// The request's body bytes don't decode.
    #[display("the request's body is invalid: {_0}")]
    Body(E),
}

/// A request's head with path parameters `P`, query parameters `Q` and header
/// parameters `H`.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Hash)]
pub struct WithParts<P, Q = (), H = ()> {
    pub path: P,
    pub query: Q,
    pub headers: H,
}

/// A deserializer of the header parameters in a request's headers, skipping the
/// values that aren't visible ASCII.
struct HeadersDeserializer<'a>(&'a http::HeaderMap);

/// TODO: docs.
pub fn decode_head<'a, H>(
    path_params: &mut impl Iterator<Item = (&'a str, &'a str)>,
    parts: &http::request::Parts,
) -> Result<H, HeadDecodeError>
where
    H: Head<
            Query: serde::de::DeserializeOwned,
            Headers: serde::de::DeserializeOwned,
        >,
{
    let path = H::Path::parse(path_params).map_err(HeadDecodeError::Path)?;

    let query =
        serde_urlencoded::from_str(parts.uri.query().unwrap_or_default())
            .map_err(HeadDecodeError::Query)?;

    let headers =
        serde::Deserialize::deserialize(HeadersDeserializer(&parts.headers))
            .map_err(HeadDecodeError::Headers)?;

    Ok(H::from_parts(path, query, headers))
}

/// TODO: docs.
pub fn decode_body<B: Decode>(
    headers: &http::HeaderMap,
    body: &[u8],
) -> Result<B, BodyDecodeError<B::Error>> {
    if let Some(expected) = B::MEDIA_TYPE
        && !body::has_media_type(headers, expected)
    {
        return Err(BodyDecodeError::MediaType { expected });
    }

    B::decode(body).map_err(BodyDecodeError::Body)
}

impl<P: PathParams> Head for P {
    type Path = Self;
    type Query = ();
    type Headers = ();

    #[inline]
    fn from_parts(path: Self, (): (), (): ()) -> Self {
        path
    }
}

impl<P, Q, H> Head for WithParts<P, Q, H>
where
    P: PathParams,
    Q: schemars::JsonSchema,
    H: schemars::JsonSchema,
{
    type Path = P;
    type Query = Q;
    type Headers = H;

    #[inline]
    fn from_parts(path: P, query: Q, headers: H) -> Self {
        Self { path, query, headers }
    }
}

impl<'de> de::Deserializer<'de> for HeadersDeserializer<'_> {
    type Error = de::value::Error;

    fn deserialize_any<V: Visitor<'de>>(
        self,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        let headers = self.0.iter().filter_map(|(name, value)| {
            Some((name.as_str(), value.to_str().ok()?))
        });

        visitor.visit_map(MapDeserializer::new(headers))
    }

    #[inline]
    fn deserialize_unit<V: Visitor<'de>>(
        self,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_unit()
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Json;

    #[derive(Debug, PartialEq, PathParams)]
    #[route("/foo/{bar}")]
    struct Path {
        bar: String,
    }

    #[derive(
        Debug,
        PartialEq,
        serde::Serialize,
        serde::Deserialize,
        schemars::JsonSchema,
    )]
    struct Limit {
        limit: u32,
    }

    #[derive(Debug, PartialEq, serde::Deserialize, schemars::JsonSchema)]
    #[serde(rename_all = "kebab-case")]
    struct Signature {
        x_signature: String,
    }

    fn decode_head_from<H>(
        uri: &str,
        headers: &[(&str, &str)],
    ) -> Result<H, HeadDecodeError>
    where
        H: Head<
                Query: serde::de::DeserializeOwned,
                Headers: serde::de::DeserializeOwned,
            >,
    {
        let mut request = http::Request::builder().uri(uri);

        for &(name, value) in headers {
            request = request.header(name, value);
        }

        let (parts, ()) =
            request.body(()).expect("the request is valid").into_parts();

        decode_head(&mut [("bar", "baz")].into_iter(), &parts)
    }

    fn headers(headers: &[(&'static str, &'static str)]) -> http::HeaderMap {
        headers
            .iter()
            .map(|&(name, value)| {
                (
                    http::HeaderName::from_static(name),
                    http::HeaderValue::from_static(value),
                )
            })
            .collect()
    }

    #[test]
    fn path_alone() {
        let path = decode_head_from::<Path>("/foo/baz", &[])
            .expect("the head decodes");

        assert_eq!(path, Path { bar: "baz".to_owned() });
    }

    #[test]
    fn path_query_and_headers() {
        let head = decode_head_from::<WithParts<Path, Limit, Signature>>(
            "/foo/baz?limit=3",
            &[("X-Signature", "abc"), ("X-Other", "def")],
        )
        .expect("the head decodes");

        assert_eq!(head.path, Path { bar: "baz".to_owned() });
        assert_eq!(head.query, Limit { limit: 3 });
        assert_eq!(head.headers, Signature { x_signature: "abc".to_owned() });
    }

    #[test]
    fn missing_path_param() {
        let (parts, ()) = http::Request::new(()).into_parts();

        let error =
            decode_head::<Path>(&mut core::iter::empty(), &parts).unwrap_err();

        assert!(matches!(error, HeadDecodeError::Path(_)));
    }

    #[test]
    fn missing_header() {
        let error =
            decode_head_from::<WithHeaders<Path, Signature>>("/foo/baz", &[])
                .unwrap_err();

        assert!(matches!(error, HeadDecodeError::Headers(_)));
    }

    #[test]
    fn invalid_query() {
        let error = decode_head_from::<WithQuery<Path, Limit>>(
            "/foo/baz?limit=many",
            &[],
        )
        .unwrap_err();

        assert!(matches!(error, HeadDecodeError::Query(_)));
    }

    #[test]
    fn json_body() {
        let body = decode_body::<Json<Limit>>(
            &headers(&[("content-type", "application/json; charset=utf-8")]),
            br#"{"limit":4}"#,
        )
        .expect("the body decodes");

        assert_eq!(body, Json(Limit { limit: 4 }));
    }

    #[test]
    fn json_body_needs_its_content_type() {
        let error =
            decode_body::<Json<Limit>>(&headers(&[]), br#"{"limit":4}"#)
                .unwrap_err();

        assert!(matches!(error, BodyDecodeError::MediaType { .. }));
    }

    #[test]
    fn empty_body_rejects_bytes() {
        let error = decode_body::<()>(&headers(&[]), b"{}").unwrap_err();

        assert!(matches!(error, BodyDecodeError::Body(_)));
    }
}
