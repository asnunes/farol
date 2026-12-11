pub mod agent;
pub mod cmd;
pub mod comments;
pub mod config;
pub mod diff;
/// What farol reports when it cannot do what was asked. Above the layers,
/// not beneath them — see the module docs.
pub mod error;
pub mod lenses;
pub mod map;
pub mod progress;
pub mod review_sessions;
pub mod server;
pub mod shared;
pub mod skill;

#[cfg(test)]
pub mod testing;
