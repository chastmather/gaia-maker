use serde::{Deserialize, Serialize};

pub mod client;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod wasm;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PreferredWindowResolution {
    pub size: (usize, usize),
    pub maximized: bool,
}

impl Default for PreferredWindowResolution {
    fn default() -> Self {
        Self {
            size: (1600, 900),
            maximized: false,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, bevy::prelude::Resource)]
pub struct WindowConfig {
    pub size: (usize, usize),
    #[serde(default)]
    pub maximized: bool,
}

impl From<PreferredWindowResolution> for WindowConfig {
    fn from(resolution: PreferredWindowResolution) -> Self {
        Self {
            size: resolution.size,
            maximized: resolution.maximized,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
pub use wasm::*;
