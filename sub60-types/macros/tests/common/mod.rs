use http::response::Parts;
use http::{StatusCode, header};
use sub60_types::body::{self, Body};
use sub60_types::response::{Encode, Encoder, ResponseVisitor};

pub const JSON: Option<&str> = Some("application/json");

/// A [`ResponseVisitor`] that collects the status codes and media types of the
/// visited responses.
#[derive(Default)]
pub struct Collect(pub Vec<(StatusCode, Option<&'static str>)>);

/// A [`ResponseVisitor`] that collects the descriptions of the visited
/// responses.
#[derive(Default)]
pub struct CollectDescriptions(pub Vec<Option<&'static str>>);

/// An [`Encoder`] into the status code, media type and body text of a
/// response.
pub struct ToText;

impl ResponseVisitor for Collect {
    fn visit<B: Body>(&mut self, status: StatusCode, _: Option<&'static str>) {
        self.0.push((status, B::MEDIA_TYPE));
    }
}

impl ResponseVisitor for CollectDescriptions {
    fn visit<B: Body>(
        &mut self,
        _: StatusCode,
        description: Option<&'static str>,
    ) {
        self.0.push(description);
    }
}

impl Encoder for ToText {
    type Output = (StatusCode, Option<&'static str>, String);

    fn encode<B: body::Encode>(
        self,
        status: StatusCode,
        body: &B,
    ) -> Self::Output {
        let mut bytes = Vec::new();
        body.encode(&mut bytes);
        let text = String::from_utf8(bytes).expect("the test bodies are UTF-8");
        (status, B::MEDIA_TYPE, text)
    }
}

/// Returns the status code, media type and body `response` encodes into.
pub fn encode(
    response: &impl Encode,
) -> (StatusCode, Option<&'static str>, String) {
    response.encode(ToText)
}

/// Returns the parts of a response with status code `status` and
/// `Content-Type` `content_type`.
pub fn parts(status: StatusCode, content_type: Option<&str>) -> Parts {
    let mut response = http::Response::builder().status(status);

    if let Some(content_type) = content_type {
        response = response.header(header::CONTENT_TYPE, content_type);
    }

    let (parts, ()) =
        response.body(()).expect("the response is valid").into_parts();

    parts
}
