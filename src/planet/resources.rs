use super::*;
use bevy::prelude::{Res, ResMut, Resource};
use serde::{Deserialize, Serialize};

const MATERIAL_MAX: f32 = 0.999e+6;
const GENE_POINT_MAX: f32 = 999.0;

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
            material: start_params.material,
            ..Default::default()
        }
    }

    pub fn surplus_power(&self) -> f32 {
        self.power - self.used_power
    }

    pub(super) fn update_building_income(
        mut res: ResMut<Self>,
        cache: Res<CycleCache>,
        params: Res<Params>,
    ) {
        res.power = 0.0;
        res.used_power = 0.0;
        res.diff_material = 0.0;
        for (&kind, &n) in &cache.working_buildings {
            if n == 0 {
                continue;
            }
            let attrs = params.building_attrs(kind);
            if attrs.power > 0.0 {
                res.power += attrs.power * n as f32;
            } else {
                res.used_power += -attrs.power * n as f32;
            }
            if let Some(BuildingEffect::ProduceMaterial { mass }) = attrs.effect {
                res.diff_material += mass * n as f32;
            }
        }
    }

    pub(super) fn update_gene_income(
        mut res: ResMut<Self>,
        planet: Res<Planet>,
        params: Res<Params>,
    ) {
        res.diff_gene_point = (planet.stat.sum_biomass / params.sim.coef_gene_point_income).sqrt();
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
            Cost::Power { min_cost: _, cycles: _ } => todo!(),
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
            Cost::Power { min_cost: value, cycles: _ } => self.surplus_power() > value,
            Cost::Material { min_cost: value } => self.material >= value,
            Cost::GenePoint { min_cost: value } => self.gene_point >= value,
        }
    }
}
