#![forbid(unsafe_code)]
//! The scope shared by governed builds and their consumers. A matching scope
//! is necessary but never supplies an identity, entitlement or object grant.
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct PublicationScope {
    pub collection: String,
    pub audience: String,
    pub policy: String,
    pub source: String,
    pub mount: String,
}

impl PublicationScope {
    /// Check an artifact or cache key against the independently current scope.
    /// Do this before returning bytes, including on a warm cache hit.
    pub fn verify(&self, current: &Self) -> Result<(), &'static str> {
        for scope in [self, current] {
            if !matches!(scope.audience.as_str(), "public" | "signed-in" | "licensed") {
                return Err("E_AUDIENCE");
            }
            if scope.collection.trim().is_empty()
                || scope.policy.trim().is_empty()
                || !scope.mount.starts_with('/')
                || !scope.mount.ends_with('/')
            {
                return Err("E_POLICY");
            }
        }
        if self != current || self.source.trim().is_empty() {
            return Err("E_REVISION");
        }
        Ok(())
    }
}
