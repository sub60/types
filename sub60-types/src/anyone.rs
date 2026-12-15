use crate::{Addressable, Resource, ResourceId, ResourceKind};

pub type AnyoneId = ResourceId<Anyone>;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Anyone;

impl Anyone {
    pub const ID: AnyoneId = AnyoneId::new([0; 15]);
}

impl Resource for Anyone {
    const KIND: ResourceKind = ResourceKind::Anyone;
}

impl Addressable for Anyone {
    fn id(&self) -> AnyoneId {
        Self::ID
    }
}
