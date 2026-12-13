use crate::{AccountName, CacheName, PathParams};

#[derive(Debug, Clone, PartialEq, Eq, PathParams)]
#[route("/{account}/{cache}")]
pub struct CachePath {
    pub account: AccountName,
    pub cache: CacheName,
}
