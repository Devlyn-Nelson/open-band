//! Bevy screen modules.
//!
//! Each child module owns the systems, resources, and marker components for one
//! user-facing part of the application. The re-exports keep the application
//! registration readable while the implementation remains localized.

pub(crate) mod editor;
pub(crate) mod home;
pub(crate) mod live;
pub(crate) mod navigation;
pub(crate) mod settings;
pub(crate) mod songs;
// \/ AI_CODE \/
pub(crate) mod waterfall;
// /\ AI_CODE /\

pub(crate) use editor::*;
pub(crate) use home::*;
pub(crate) use live::*;
pub(crate) use navigation::*;
pub(crate) use settings::*;
pub(crate) use songs::*;
// \/ AI_CODE \/
pub(crate) use waterfall::*;
// /\ AI_CODE /\
