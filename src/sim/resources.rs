use crate::reporting::stat::PlanetStats;
use crate::sim::new::StartParams;
use bevy::prelude::*;
use bevy::prelude::{Res, ResMut, Resource};
use serde::{Deserialize, Serialize};

const MATERIAL_MAX: f32 = 0.999e+6;
const GENE_POINT_MAX: f32 = 999.0;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Cost {
    /// Needed surplus power and cycles
    Power {
        min_cost: f32,
        cycles: usize,
    },
    /// Physical build resources needed
    Material {
        min_cost: f32,
    },
    GenePoint {
        min_cost: f32,
    },
}

#[derive(Resource, Clone, Debug, Default, Serialize, Deserialize)]
pub struct Resources {
    pub power: f32,
    pub used_power: f32,
    pub material: f32,
    pub diff_material: f32,
    pub gene_point: f32,
    pub diff_gene_point: f32,
}

impl Resources {
    pub fn new(start_params: &StartParams) -> Self {
        Self {
            material: start_params.initial.material,
            ..Default::default()
        }
    }

    pub fn surplus_power(&self) -> f32 {
        self.power - self.used_power
    }

    pub(crate) fn update_gene_income(
        mut res: ResMut<Self>,
        stats: Res<PlanetStats>,
        params: Res<ResourceParams>,
    ) {
        res.diff_gene_point = (stats.sum_biomass / params.coef_gene_point_income).sqrt();
    }

    pub fn apply_diff(&mut self) {
        self.material = (self.material + self.diff_material).min(MATERIAL_MAX);
        self.gene_point = (self.gene_point + self.diff_gene_point).min(GENE_POINT_MAX);
    }

    pub fn debug_max(&mut self) {
        self.material = MATERIAL_MAX;
        self.gene_point = GENE_POINT_MAX;
    }

    pub fn consume(&mut self, cost: Cost) {
        match cost {
            Cost::Power {
                min_cost: _,
                cycles: _,
            } => todo!(),
            Cost::Material { min_cost: value } => {
                assert!(self.material >= value);
                self.material -= value;
            }
            Cost::GenePoint { min_cost: value } => {
                assert!(self.gene_point >= value);
                self.gene_point -= value;
            }
        }
    }

    pub fn enough_to_consume(&self, cost: Cost) -> bool {
        match cost {
            Cost::Power {
                min_cost: value,
                cycles: _,
            } => self.surplus_power() > value,
            Cost::Material { min_cost: value } => self.material >= value,
            Cost::GenePoint { min_cost: value } => self.gene_point >= value,
        }
    }
}

use serde_with::serde_as;

#[serde_as]
#[derive(Clone, Debug, Serialize, Deserialize, bevy::prelude::Resource, Asset, TypePath)]
pub struct ResourceParams {
    /// Coefficent to calculate gene point income.
    pub coef_gene_point_income: f32,
}

pub(crate) fn assets(app: &mut App) {
    crate::assets::ron_resource::<ResourceParams>(app, "params/default.resources.ron");
}
