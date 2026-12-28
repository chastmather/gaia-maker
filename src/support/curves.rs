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
