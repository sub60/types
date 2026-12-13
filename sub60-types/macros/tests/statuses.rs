mod common;

use common::{Collect, CollectDescriptions, JSON, encode, parts};
use http::StatusCode;
use sub60_types::body::{Json, WithMessage};
use sub60_types::response::{
    Decode,
    DecodeError,
    Response,
    Status,
    WithStatusOf,
};
use sub60_types::{Statuses, error, status};

#[derive(
    Debug,
    PartialEq,
    Eq,
    derive_more::Display,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
    Statuses,
)]
#[serde(tag = "code", rename_all = "snake_case")]
enum Error {
    /// The name is taken.
    #[display("the name is taken")]
    NameTaken(status::Conflict),

    #[display("the value conflicts with {}", _0.id)]
    Conflict(Existing),

    #[display("{_0}")]
    Internal(error::Internal),
}

#[derive(
    Debug,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
struct Existing {
    id: u32,
}

impl Status for Existing {
    const STATUS: StatusCode = StatusCode::CONFLICT;
}

#[test]
fn with_status_of_encodes_the_status_of_the_variant() {
    assert_eq!(
        encode(&WithStatusOf(Json(WithMessage(Error::Conflict(Existing {
            id: 1
        }))))),
        (
            StatusCode::CONFLICT,
            Some("application/json"),
            r#"{"code":"conflict","id":1,"message":"the value conflicts with 1"}"#
                .to_owned()
        )
    );
    assert_eq!(
        encode(&WithStatusOf(Json(WithMessage(Error::NameTaken(
            status::Conflict
        ))))),
        (
            StatusCode::CONFLICT,
            Some("application/json"),
            r#"{"code":"name_taken","message":"the name is taken"}"#.to_owned()
        )
    );
}

#[test]
fn with_status_of_decode_checks_the_status_of_the_variant() {
    type ErrorResponse = WithStatusOf<Json<WithMessage<Error>>>;

    let conflict = br#"{"code":"conflict","id":1,"message":"-"}"#;

    assert_eq!(
        ErrorResponse::decode(&parts(StatusCode::CONFLICT, JSON), conflict)
            .unwrap(),
        WithStatusOf(Json(WithMessage(Error::Conflict(Existing { id: 1 }))))
    );
    assert!(matches!(
        ErrorResponse::decode(
            &parts(StatusCode::INTERNAL_SERVER_ERROR, JSON),
            conflict
        ),
        Err(DecodeError::Status(_))
    ));
    assert!(matches!(
        ErrorResponse::decode(
            &parts(StatusCode::BAD_GATEWAY, Some("text/html")),
            b"<html></html>"
        ),
        Err(DecodeError::Status(_))
    ));
}

#[test]
fn with_status_of_visits_each_variant() {
    type ErrorResponse = WithStatusOf<Json<WithMessage<Error>>>;

    let mut collect = Collect::default();
    ErrorResponse::visit(&mut collect);
    assert_eq!(
        collect.0,
        [
            (StatusCode::CONFLICT, Some("application/json")),
            (StatusCode::CONFLICT, Some("application/json")),
            (StatusCode::INTERNAL_SERVER_ERROR, Some("application/json")),
        ]
    );

    let mut collect = CollectDescriptions::default();
    ErrorResponse::visit(&mut collect);
    assert_eq!(collect.0, [Some("The name is taken."), None, None]);
}
