use std::{
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

macro_rules! impl_unique_id {
    ($type:ty) => {
        impl $type {
            pub fn new() -> Self {
                static COUNTER: AtomicU64 = AtomicU64::new(0);
                Self(COUNTER.fetch_add(1, Ordering::SeqCst))
            }
        }

        impl Default for $type {
            fn default() -> Self {
                Self::new()
            }
        }
    };
}

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct ServerID(pub(crate) u64);

impl fmt::Display for ServerID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!("server-{}", self.0))
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct QueID(pub(crate) u64);
impl_unique_id!(QueID);

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct AttemptID(pub u64);

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct AccountID(pub(crate) u64);
impl_unique_id!(AccountID);

impl fmt::Display for AccountID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!("character-{}", self.0))
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Copy, Clone)]
pub struct AccountIdent {
    pub(crate) server_id: ServerID,
    pub(crate) account: AccountID,
}

impl fmt::Display for AccountIdent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_fmt(format_args!(
            "character-{}@{}",
            self.account.0, self.server_id.0
        ))
    }
}
