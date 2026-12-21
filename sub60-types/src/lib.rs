//! Domain types shared by sub60 clients and services.

extern crate alloc;

mod access;
mod account;
mod account_name;
mod anyone;
mod billing;
mod bounded_vec;
mod cache;
mod cache_name;
mod ci_binding;
mod ci_job;
mod commit_sha;
mod currency;
mod cursor;
mod either;
mod email_address;
mod etag;
mod expiration;
mod identity;
mod invoice;
mod path_info;
mod payment_method;
mod permission;
mod plans;
mod principal;
mod resource;
mod robot;
mod secret_token;
mod session;
mod terms;
mod timestamp;
mod token;
mod unique;
mod usage;
mod user;

pub use access::Access;
pub use account::{Account, AccountId};
pub use account_name::{AccountName, AccountNameFromStrError};
pub use anyone::{Anyone, AnyoneId};
pub use billing::{Billing, BillingId, Subscription};
pub use bounded_vec::{BoundedVec, BoundedVecTooLong};
pub use cache::{Cache, CacheId};
pub use cache_name::{CacheName, CacheNameFromStrError};
pub use ci_binding::{CiBinding, CiBindingId, CiJobs};
pub use ci_job::{CiJob, CiJobId, HostSoftware, HostSoftwareFromStrError};
pub use commit_sha::{CommitSha, CommitShaFromStrError};
pub use currency::{Currency, CurrencyFromStrError, Money};
pub use cursor::Cursor;
pub use either::Either;
pub use email_address::{EmailAddress, EmailAddressFromStrError};
pub use etag::{Etag, EtagFromStrError};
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
pub use path_info::{PathCreator, PathInfo};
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
    Plan,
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
pub use terms::{CachesTerms, Charges, PaymentTerms, Terms};
pub use timestamp::Timestamp;
pub use token::{Token, TokenId, TokenOwner};
pub use unique::{RepeatedElement, Unique};
pub use usage::{AccountUsage, CacheUsage, CachesUsage};
pub use user::{User, UserId};
