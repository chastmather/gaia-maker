use super::*;
use bevy::app::PluginGroupBuilder;

pub mod atmosphere;
pub mod heat_transfer;
pub mod water;

use crate::world::Temperature;
use atmosphere::*;
use heat_transfer::*;
use water::*;

pub(crate) struct ClimatePlugins;

impl PluginGroup for ClimatePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(AtmospherePlugin)
            .add(HeatTransfer)
            .add(WaterPlugin)
    }
}
