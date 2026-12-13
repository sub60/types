use http::Method;

use crate::PathParams;
use crate::body::Body;
use crate::request::Head;
use crate::response::Response;

/// An HTTP endpoint.
pub trait Endpoint {
    /// The method of the endpoint's requests.
    const METHOD: Method;

    /// The template of the endpoint's path.
    const PATH: &'static str = <<Self::Head as Head>::Path as PathParams>::PATH;

    /// TODO: docs.
    type Head: Head;

    /// TODO: docs.
    type Body: Body;

    /// TODO: docs.
    type Response: Response;

    /// TODO: docs.
    type Error: Response;
}

/// Something done to each of a domain's endpoints.
pub trait EndpointVisitor {
    /// Visits the endpoint.
    fn visit<E: Endpoint>(&mut self);
}
