mod common;

use common::{Collect, CollectDescriptions, JSON, encode, parts};
use http::StatusCode;
use schemars::{Schema, SchemaGenerator};
use sub60_types::Alternatives;
use sub60_types::body::{Body, Json};
use sub60_types::response::{
    Created,
    Decode,
    DecodeError,
    NotFound,
    Ok,
    Response,
    WithStatus,
};

#[derive(Debug, PartialEq, Eq, Alternatives)]
enum PutResponse {
    Created(Created<Json<u32>>),
    Replaced(Ok<Json<u32>>),
    Gone(WithStatus<410>),
}

#[derive(Debug, PartialEq, Eq, Alternatives)]
enum GetResponse<B: Body> {
    Found(Ok<B>),
    NotFound(NotFound),
}

/// A response with two variants of the same status code.
#[derive(Debug, PartialEq, Eq, Alternatives)]
enum NumberOrText {
    Number(Ok<Json<u32>>),
    Text(Ok<Json<String>>),
}

/// A response whose body can only be described.
#[derive(Alternatives)]
enum TextResponse {
    Found(Ok<Text>),
    NotFound(NotFound),
}

#[derive(Alternatives)]
enum DocumentedResponse {
    /// The value was created.
    ///
    /// It's new.
    Created(Created<Json<u32>>),
    Replaced(Ok<Json<u32>>),
    /// The value is gone.
    Gone(WithStatus<410>),
}

struct Text;

impl Body for Text {
    const MEDIA_TYPE: Option<&'static str> = Some("text/plain");

    fn schema(_: &mut SchemaGenerator) -> Schema {
        unreachable!()
    }
}

#[test]
fn encode_is_the_variants() {
    assert_eq!(
        encode(&PutResponse::Created(WithStatus(Json(1)))),
        (StatusCode::CREATED, Some("application/json"), "1".to_owned())
    );
    assert_eq!(
        encode(&DocumentedResponse::Gone(WithStatus(()))),
        (StatusCode::GONE, None, String::new())
    );
}

#[test]
fn visit_visits_the_variants_in_order() {
    let mut collect = Collect::default();
    PutResponse::visit(&mut collect);
    assert_eq!(
        collect.0,
        [
            (StatusCode::CREATED, Some("application/json")),
            (StatusCode::OK, Some("application/json")),
            (StatusCode::GONE, None),
        ]
    );
}

#[test]
fn visit_describes_the_variants_with_their_docs() {
    let mut collect = CollectDescriptions::default();
    DocumentedResponse::visit(&mut collect);
    assert_eq!(
        collect.0,
        [
            Some("The value was created.\n\nIt's new."),
            None,
            Some("The value is gone.")
        ]
    );
}

#[test]
fn generic_enums() {
    let mut collect = Collect::default();
    GetResponse::<Text>::visit(&mut collect);
    assert_eq!(
        collect.0,
        [(StatusCode::OK, Some("text/plain")), (StatusCode::NOT_FOUND, None)]
    );
}

#[test]
fn bodies_that_can_only_be_described() {
    let mut collect = Collect::default();
    TextResponse::visit(&mut collect);
    assert_eq!(
        collect.0,
        [(StatusCode::OK, Some("text/plain")), (StatusCode::NOT_FOUND, None)]
    );
}

#[test]
fn decode_is_the_first_variant_that_decodes() {
    assert_eq!(
        PutResponse::decode(&parts(StatusCode::OK, JSON), b"1").unwrap(),
        PutResponse::Replaced(WithStatus(Json(1)))
    );
    assert_eq!(
        NumberOrText::decode(&parts(StatusCode::OK, JSON), b"\"one\"").unwrap(),
        NumberOrText::Text(WithStatus(Json("one".to_owned())))
    );
    assert!(matches!(
        DocumentedResponse::decode(&parts(StatusCode::GONE, None), b""),
        Ok(DocumentedResponse::Gone(_))
    ));
    assert!(matches!(
        PutResponse::decode(&parts(StatusCode::IM_A_TEAPOT, JSON), b"1"),
        Err(DecodeError::Status(_))
    ));
    assert!(matches!(
        PutResponse::decode(&parts(StatusCode::OK, JSON), b"\"one\""),
        Err(DecodeError::Body(_))
    ));
}

#[test]
fn decode_checks_the_media_type() {
    assert!(matches!(
        PutResponse::decode(&parts(StatusCode::OK, Some("text/plain")), b"1"),
        Err(DecodeError::MediaType { .. })
    ));
    assert!(matches!(
        PutResponse::decode(
            &parts(StatusCode::OK, Some("application/json; charset=utf-8")),
            b"1"
        ),
        Ok(PutResponse::Replaced(_))
    ));
}

#[test]
fn decode_results() {
    assert_eq!(
        Result::<PutResponse, StatusCode>::decode(
            &parts(StatusCode::BAD_GATEWAY, None),
            b""
        )
        .unwrap(),
        Err(StatusCode::BAD_GATEWAY)
    );
}
