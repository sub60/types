use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use crate::{Addressable, AnyResourceId, Resource, ResourceId, ResourceKind};

#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(try_from = "PermissionRepr", into = "PermissionRepr")]
pub struct Permission {
    operation: Operation,
    within: AnyResourceId,
}

#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(try_from = "PermissionPatternRepr", into = "PermissionPatternRepr")]
pub struct PermissionPattern {
    operations: OperationPattern,
    within: Option<AnyResourceId>,
}

pub struct PermissionPatternBuilder<R = Unset, W = Unset> {
    action: Option<Action>,
    within: Option<AnyResourceId>,
    kinds: PhantomData<(R, W)>,
}

#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    schemars::JsonSchema,
    serde_with::SerializeDisplay,
    serde_with::DeserializeFromStr,
)]
#[schemars(rename_all = "snake_case")]
pub enum Action {
    Create,
    Read,
    /// Lets a request find the resource by enumerating or searching, without
    /// knowing its ID.
    List,
    Update,
    Delete,
}

/// An action on a kind of resource.
#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct Operation {
    pub action: Action,
    pub resource: ResourceKind,
}

/// A set of [`Operation`]s, matched by their action and kind of resource.
#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
pub struct OperationPattern {
    /// The action, or `None` for any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
    /// The kind of resource, or `None` for any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource: Option<ResourceKind>,
}

/// A slot of a [`PermissionPatternBuilder`] that hasn't been set.
#[derive(Debug, Copy, Clone)]
pub struct Unset;

#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "Permission")]
struct PermissionRepr {
    action: Action,
    resource: ResourceKind,
    within: AnyResourceId,
}

#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum PermissionPatternRepr {
    All,
    #[serde(untagged)]
    Narrowed {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        action: Option<Action>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resource: Option<ResourceKind>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        within: Option<AnyResourceId>,
    },
}

/// The error returned when parsing text that isn't an [`Action`]'s name.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("unknown action")]
pub struct ActionFromStrError;

/// The error returned when a permission or a pattern names a kind of resource
/// that can't be within the resource it's limited to.
#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display)]
#[display("a {resource} can't be within a {within}")]
pub struct ResourceNotWithinError {
    pub resource: ResourceKind,
    pub within: ResourceKind,
}

/// [`Unset`] or a [`Resource`].
pub trait BuilderResourceSlot {
    const KIND: Option<ResourceKind>;
}

impl Permission {
    /// Returns the permission to do `action` on the access that principals have
    /// to `resource`.
    pub const fn access(action: Action, resource: AnyResourceId) -> Self {
        Self {
            operation: Operation { action, resource: ResourceKind::Access },
            within: resource,
        }
    }

    /// Returns the permission to do `action` on `within`'s descendants of type
    /// `R`.
    ///
    /// Note that this won't compile if `within`'s kind can't be an ancestor of
    /// [`R::KIND`](Resource::KIND).
    pub fn new<R: Resource>(
        action: Action,
        within: ResourceId<impl Addressable>,
    ) -> Self {
        fn check<R: Resource, W: Addressable>(
            within: ResourceId<W>,
        ) -> AnyResourceId {
            const {
                assert!(
                    W::KIND.is_ancestor_of(R::KIND),
                    "the resource can't be within a resource of that kind",
                );
            }
            within.into()
        }

        Self {
            operation: Operation { action, resource: R::KIND },
            within: check::<R, _>(within),
        }
    }

    /// Returns the permission to do `action` on `resource` itself.
    pub const fn on(action: Action, resource: AnyResourceId) -> Self {
        Self {
            operation: Operation { action, resource: resource.kind() },
            within: resource,
        }
    }

    pub const fn operation(self) -> Operation {
        self.operation
    }

    pub fn try_new(
        operation: Operation,
        within: AnyResourceId,
    ) -> Result<Self, ResourceNotWithinError> {
        if within.kind().is_ancestor_of(operation.resource) {
            Ok(Self { operation, within })
        } else {
            Err(ResourceNotWithinError {
                resource: operation.resource,
                within: within.kind(),
            })
        }
    }

    /// Returns the resource whose subtree the permission is limited to.
    pub const fn within(self) -> AnyResourceId {
        self.within
    }
}

impl PermissionPattern {
    /// Every action on every resource.
    pub const ALL: Self =
        Self { operations: OperationPattern::ALL, within: None };

    /// Returns a builder for a pattern that starts out as [`ALL`](Self::ALL).
    pub const fn builder() -> PermissionPatternBuilder {
        PermissionPatternBuilder {
            action: None,
            within: None,
            kinds: PhantomData,
        }
    }

    pub const fn operations(self) -> OperationPattern {
        self.operations
    }

    pub fn try_new(
        operations: OperationPattern,
        within: Option<AnyResourceId>,
    ) -> Result<Self, ResourceNotWithinError> {
        if let (Some(resource), Some(within)) = (operations.resource, within)
            && !within.kind().is_ancestor_of(resource)
        {
            return Err(ResourceNotWithinError {
                resource,
                within: within.kind(),
            });
        }

        Ok(Self { operations, within })
    }

    /// Returns the resource whose subtree the pattern is limited to, or `None`
    /// for any.
    pub const fn within(self) -> Option<AnyResourceId> {
        self.within
    }
}

impl<R, W> PermissionPatternBuilder<R, W> {
    #[must_use]
    pub fn action(self, action: Action) -> Self {
        Self { action: Some(action), ..self }
    }
}

impl<W> PermissionPatternBuilder<Unset, W> {
    pub fn resource<R: Resource>(self) -> PermissionPatternBuilder<R, W> {
        PermissionPatternBuilder {
            action: self.action,
            within: self.within,
            kinds: PhantomData,
        }
    }
}

impl<R> PermissionPatternBuilder<R, Unset> {
    pub fn within<W: Addressable>(
        self,
        within: ResourceId<W>,
    ) -> PermissionPatternBuilder<R, W> {
        PermissionPatternBuilder {
            action: self.action,
            within: Some(within.into()),
            kinds: PhantomData,
        }
    }
}

impl<R: BuilderResourceSlot, W: BuilderResourceSlot>
    PermissionPatternBuilder<R, W>
{
    /// Returns the pattern.
    ///
    /// Note that this won't compile if a resource of type `W` can't be an
    /// ancestor of one of type `R`.
    pub fn build(self) -> PermissionPattern {
        const {
            if let (Some(resource), Some(within)) = (R::KIND, W::KIND) {
                assert!(
                    within.is_ancestor_of(resource),
                    "the resource can't be within a resource of that kind",
                );
            }
        }

        PermissionPattern {
            operations: OperationPattern {
                action: self.action,
                resource: R::KIND,
            },
            within: self.within,
        }
    }
}

impl Action {
    const ALL: [Self; 5] =
        [Self::Create, Self::Read, Self::List, Self::Update, Self::Delete];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Read => "read",
            Self::List => "list",
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }
}

impl OperationPattern {
    /// Every action on every resource.
    pub const ALL: Self = Self { action: None, resource: None };

    /// Returns the pattern matching the operations that both patterns match,
    /// or `None` if there are none.
    pub fn intersection(self, other: Self) -> Option<Self> {
        let action = match (self.action, other.action) {
            (Some(action), Some(other)) if action != other => return None,
            (action, other) => action.or(other),
        };

        let resource = match (self.resource, other.resource) {
            (Some(resource), Some(other)) if resource != other => return None,
            (resource, other) => resource.or(other),
        };

        Some(Self { action, resource })
    }

    /// Returns whether the pattern matches the given operation.
    pub fn matches(self, operation: Operation) -> bool {
        self.action.is_none_or(|action| action == operation.action)
            && self
                .resource
                .is_none_or(|resource| resource == operation.resource)
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Permission> for PermissionPattern {
    fn from(permission: Permission) -> Self {
        let Permission { operation: Operation { action, resource }, within } =
            permission;

        Self {
            operations: OperationPattern {
                action: Some(action),
                resource: Some(resource),
            },
            within: Some(within),
        }
    }
}

impl From<Permission> for PermissionRepr {
    fn from(permission: Permission) -> Self {
        let Permission { operation: Operation { action, resource }, within } =
            permission;

        Self { action, resource, within }
    }
}

impl From<PermissionPattern> for PermissionPatternRepr {
    fn from(pattern: PermissionPattern) -> Self {
        if pattern == PermissionPattern::ALL {
            return Self::All;
        }

        let PermissionPattern {
            operations: OperationPattern { action, resource },
            within,
        } = pattern;
        Self::Narrowed { action, resource, within }
    }
}

impl TryFrom<PermissionRepr> for Permission {
    type Error = ResourceNotWithinError;

    fn try_from(repr: PermissionRepr) -> Result<Self, Self::Error> {
        let PermissionRepr { action, resource, within } = repr;
        Self::try_new(Operation { action, resource }, within)
    }
}

impl TryFrom<PermissionPatternRepr> for PermissionPattern {
    type Error = ResourceNotWithinError;

    fn try_from(repr: PermissionPatternRepr) -> Result<Self, Self::Error> {
        match repr {
            PermissionPatternRepr::Narrowed { action, resource, within } => {
                Self::try_new(OperationPattern { action, resource }, within)
            },
            PermissionPatternRepr::All => Ok(Self::ALL),
        }
    }
}

impl FromStr for Action {
    type Err = ActionFromStrError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|action| action.as_str() == name)
            .ok_or(ActionFromStrError)
    }
}

impl<R: Resource> BuilderResourceSlot for R {
    const KIND: Option<ResourceKind> = Some(<R as Resource>::KIND);
}

impl BuilderResourceSlot for Unset {
    const KIND: Option<ResourceKind> = None;
}

impl core::error::Error for ActionFromStrError {}

impl core::error::Error for ResourceNotWithinError {}

#[cfg(feature = "sql")]
impl sub60_sql::Encode for Action {
    type Sql<'a> = &'a str;

    fn encode(&self) -> &str {
        self.as_str()
    }
}

#[cfg(feature = "sql")]
impl sub60_sql::Decode for Action {
    type Sql<'r> = &'r str;

    fn decode(text: &str) -> Result<Self, sub60_sql::DecodeError> {
        text.parse().map_err(|error| {
            sub60_sql::DecodeError::new::<Self>(text).with_source(error)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AccountId, InvoiceId};

    #[test]
    fn permission_within_a_resource_that_cant_hold_it_is_refused() {
        let account_id = AnyResourceId::from(AccountId::new([0; _]));

        let list_invoices =
            Operation { action: Action::List, resource: ResourceKind::Invoice };

        assert!(Permission::try_new(list_invoices, account_id).is_ok());

        let read_users =
            Operation { action: Action::Read, resource: ResourceKind::User };

        assert_eq!(
            Permission::try_new(read_users, account_id),
            Err(ResourceNotWithinError {
                resource: ResourceKind::User,
                within: ResourceKind::Account,
            })
        );

        let json = serde_json::json!({
            "action": "read",
            "resource": "account",
            "within": InvoiceId::new([0; _]),
        });
        assert!(serde_json::from_value::<Permission>(json.clone()).is_err());
        assert!(serde_json::from_value::<PermissionPattern>(json).is_err());

        let json = serde_json::json!({
            "resource": "invoice",
            "within": account_id,
        });
        assert!(serde_json::from_value::<PermissionPattern>(json).is_ok());
    }

    #[test]
    fn permission_pattern_all_serde_round_trip() {
        assert_eq!(
            serde_json::to_value(PermissionPattern::ALL).unwrap(),
            "all"
        );

        for json in [serde_json::json!("all"), serde_json::json!({})] {
            assert_eq!(
                serde_json::from_value::<PermissionPattern>(json).unwrap(),
                PermissionPattern::ALL,
            );
        }
    }

    #[test]
    fn action_names_round_trip() {
        for action in Action::ALL {
            let name = action.as_str();
            assert_eq!(name.parse(), Ok(action));
            assert_eq!(serde_json::to_value(action).unwrap(), name);
            assert_eq!(
                serde_json::from_value::<Action>(name.into()).unwrap(),
                action
            );
        }
    }
}
