//! TODO: docs.

#![allow(incomplete_features)]

extern crate alloc;
// The derive macros name this crate `sub60_types`.
extern crate self as sub60_types;

mod access;
mod account;
mod account_name;
mod anyone;
#[cfg(feature = "axum")]
pub mod axum;
mod billing;
pub mod body;
mod bounded_vec;
mod cache;
mod cache_name;
mod cache_path;
mod ci_binding;
mod ci_job;
mod commit_sha;
mod currency;
mod cursor;
mod email_address;
mod endpoint;
pub mod error;
mod expiration;
mod identity;
mod invoice;
mod path_info;
mod path_params;
mod payment_method;
mod permission;
mod plans;
mod principal;
pub mod request;
mod resource;
pub mod response;
mod robot;
mod secret_token;
mod session;
pub mod status;
mod terms;
mod timestamp;
mod token;
mod unique;
mod user;

pub use access::Access;
pub use account::{Account, AccountId, AccountKind, AccountSummary};
pub use account_name::{AccountName, AccountNameFromStrError};
pub use anyone::{Anyone, AnyoneId};
pub use billing::Billing;
pub use bounded_vec::{BoundedVec, BoundedVecTooLong};
pub use cache::{Cache, CacheId, CacheUsage, PublicKey};
pub use cache_name::{CacheName, CacheNameFromStrError};
pub use cache_path::CachePath;
pub use ci_binding::{CiBinding, CiBindingId, CiJobs};
pub use ci_job::{CiJob, CiJobId, HostSoftware, HostSoftwareFromStrError};
pub use commit_sha::{CommitSha, CommitShaFromStrError};
pub use currency::{Currency, CurrencyFromStrError, Money};
pub use cursor::Cursor;
pub use email_address::{EmailAddress, EmailAddressFromStrError};
pub use endpoint::{Endpoint, EndpointVisitor};
pub use expiration::Expiration;
pub use identity::{Identity, IdentityId};
pub use invoice::{
    Invoice,
    InvoiceId,
    InvoiceReason,
    InvoiceReasonFromStrError,
    InvoiceStatus,
    Payment,
};
pub use path_info::PathInfo;
#[doc(hidden)]
pub use path_params::__private;
pub use path_params::{PathParams, PathParamsError};
pub use payment_method::{PaymentMethod, PaymentMethodId, PaymentMethodKind};
pub use permission::{
    Action,
    ActionFromStrError,
    BuilderResourceSlot,
    Operation,
    OperationPattern,
    Permission,
    PermissionPattern,
    PermissionPatternBuilder,
    ResourceNotWithinError,
    Unset,
};
pub use plans::{
    BasePlan,
    BasePlanFromStrError,
    PaidPlan,
    PaidPlanFromStrError,
};
pub use principal::Principal;
pub use resource::{
    Addressable,
    AnyResourceId,
    Resource,
    ResourceId,
    ResourceIdFromBytesError,
    ResourceIdFromStrError,
    ResourceIdKindMismatchError,
    ResourceKind,
    ResourceKindFromStrError,
};
pub use robot::{Robot, RobotId};
pub use secret_token::{
    ParseSecretTokenError,
    SecretToken,
    SecretTokenHash,
    SecretTokenKind,
};
pub use session::{Session, SessionId};
pub use sub60_types_macros::{Alternatives, Statuses};
pub use terms::{CachesTerms, Charges, PaymentTerms, Terms};
pub use timestamp::Timestamp;
pub use token::{Token, TokenId, TokenOwner};
pub use unique::{RepeatedElement, Unique};
pub use user::{User, UserId};
