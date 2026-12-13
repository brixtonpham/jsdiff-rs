#![cfg_attr(not(feature = "napi-bindings"), forbid(unsafe_code))]
#![deny(unsafe_code)]

pub mod diff_engine;
#[cfg(feature = "napi-bindings")]
mod napi_api;
pub mod patch_engine;
