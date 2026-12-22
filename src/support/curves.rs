use bevy::ecs::world::FromWorld;
use bevy::prelude::*;
use serde::{Deserialize, Serialize, de};
use std::ops::Range;
// // #[serde_as]
// #[derive(Clone, Debug, Serialize, Deserialize)]
// pub struct SimCurves {
//     /// Latitude and averaged insolation table
//     pub latitude_insolation_table: PLCurve<LatInsolation>,
//     /// Albedo by cloud table
//     pub cloud_albedo_table: PLCurve,
//     /// Aerosol to cloud table
//     pub aerosol_cloud_table: PLCurve,
//     /// Greeh house effect table of CO2
//     pub co2_green_house_effect_table: PLCurve,
//     /// Greeh house effect table of cloud
//     pub cloud_green_house_effect_table: PLCurve,
//     /// Vaporizaion from ocean tile - °C table
//     #[serde_as(as = "CelsiusCurve")]
//     pub ocean_vaporization_table: PLCurve,
//     /// Max fertility table by temperature
//     #[serde_as(as = "CelsiusCurve")]
//     pub temperature_fertility_table: PLCurve,
//     /// Max fertility table by humidity
//     pub humidity_fertility_table: PLCurve,
//     /// Max fertility table by nitrogen atm
//     pub nitrogen_fertility_table: PLCurve,
//     /// Fertility growth from biomass
//     pub fertility_growth_from_biomass_table: PLCurve,
//     /// Max biomass by fertility
//     pub max_biomass_fertility_table: PLCurve,
//     /// Max biomass by humidity
//     pub max_biomass_humidity_table: PLCurve,
//     /// Max biomass by O2
//     pub max_biomass_factor_o2_table: PLCurve,
//     /// Max biomass by settlement population
//     pub max_biomass_pop_table: PLCurve,
//     /// Biomass growth speed factor by atm
//     pub biomass_growth_speed_atm_table: PLCurve,
//     /// Biomass growth speed factor by CO2
//     pub biomass_growth_speed_co2_table: PLCurve,
//     /// Table of decreased biomass to buried carbon ratio by oxygen atm
//     pub biomass_to_buried_carbon_ratio_o2_table: PLCurve,
//     /// Table of decreased biomass to buried carbon ratio by carbon dioxide atm
//     pub biomass_to_buried_carbon_ratio_co2_table: PLCurve,
//     /// Table to calculate (rainfall - 0.1 * temp[°C]) -> ice thickness limit [m]
//     pub ice_thickness_limit_table: PLCurve,
//     /// Rainfall to hydro energy source table [mm] - [GJ/m^2]
//     pub table_rainfall_hydro: PLCurve,
//     /// Solar constant to wind & solar energy source table [W/m^2] - [GJ/m^2]
//     pub table_solar_constant_wind_solar: PLCurve,
//     /// Biomass energy efficiency factor by density [kg/m^2] table
//     pub biomass_energy_efficiency_density_factor_table: PLCurve,
//     /// Biomass energy efficiency factor by fertility [kg/m^2] table
//     pub biomass_energy_efficiency_sea_fertility_factor_table: PLCurve,
// }

pub(crate) trait TableCurveParams: Copy + FromWorld + de::DeserializeOwned {
    const PATH: std::path::PathBuf;
    // type Subtables: IntoIterator<Item: TableCurveParams>;
    type Context: 'static;
    fn now(
        &self,
        ctx: Self::Context,
        //tables: Self::Subtables
    ) -> f32;
}

/// Piecewise linear response, clamped to its endpoint values.
///
/// Construction validates the data once, before a simulation can consume it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Resource, Deref, DerefMut)]
// #[serde(try_from = "Vec<(f32, f32)>", into = "Vec<(f32, f32)>")]
#[serde(bound(deserialize = "T: Default"))]
pub(crate) struct PLCurve<T: TableCurveParams> {
    #[deref]
    range: Vec<(Range<f32>, f32)>,
    #[serde(default)]
    params: T,
}

impl<T: TableCurveParams> From<f32> for PLCurve<T>
where
    T: Default,
{
    fn from(value: f32) -> Self {
        Self {
            //          first: (f32::MIN..0.0, value),
            //          last: (0.0_f32..f32::MAX, value),
            range: (vec![(
                Range {
                    start: f32::MIN,
                    end: f32::MAX,
                },
                value,
            )]),
            params: default(),
        }
    }
}

impl<T: TableCurveParams> PLCurve<T> {
    pub fn eval(&self, x: f32) -> f32 {
        self.iter()
            .find_map(|(r, v)| r.contains(&x).then_some(*v))
            .expect("PLCurve ranges should cover all f32")
    }
}
