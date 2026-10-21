use std::ops::ControlFlow::{self, Break, Continue};

use super::*;

impl BuildingAttrs {
    pub fn buildable(&self, res: &Resources) -> ControlFlow<Cost> {
        if res.surplus_power() + self.power < 0.0 {
            return Break(Cost::Power(self.power, 0));
        }
        if self.cost > res.material {
            return Break(Cost::Material(self.cost));
        }
        Continue(())
    }
}

impl Planet {
    pub fn place(
        &mut self,
        p: Coords,
        structure: Structure,
        sim: &mut Sim,
        cache: &mut CycleCache,
        params: &Params,
        res: &mut Resources,
    ) {
        assert!(self.placeable(p));
        let kind = structure.kind();
        self.map[p].structure = Some(structure);

        res.material -= params.structures[&kind].building.cost;
        self.update(res, sim, cache, params);
    }

    pub fn placeable(&self, p: Coords) -> bool {
        if !self.map.in_range(p) {
            return false;
        }
        self.map[p].structure.is_none()
    }

    pub fn demolition(
        &mut self,
        p: Coords,
        sim: &mut Sim,
        cache: &mut CycleCache,
        params: &Params,
        res: &mut Resources,
    ) -> bool {
        let structure = &mut self.map[p].structure;
        if structure.is_some() && !matches!(structure, Some(Structure::Settlement(_))) {
            *structure = None;
            self.update(res, sim, cache, params);
            true
        } else {
            false
        }
    }

    pub fn build_space_building(
        &mut self,
        kind: impl Into<SpaceBuilding>,
        sim: &mut Sim,
        cache: &mut CycleCache,
        params: &Params,
        res: &mut Resources,
    ) {
        let kind = kind.into();
        let cost = &params.building_attrs(BuildingKind::Space(kind)).cost;
        res.material -= cost;
        let building = self.space_building_mut(kind);
        building.n += 1;

        if building.n == 1 {
            // Set initial control value at the first build
            match params.building_attrs(kind).control {
                BuildingControl::AlwaysEnabled => (),
                BuildingControl::IncreaseRate => {
                    building.control = BuildingControlValue::IncreaseRate(0);
                }
            }
        }
        self.update(res, sim, cache, params);
    }

    pub fn demolish_space_building(
        &mut self,
        kind: SpaceBuilding,
        n: usize,
        sim: &mut Sim,
        cache: &mut CycleCache,
        params: &Params,
        res: &mut Resources,
    ) {
        let building = self.space_building_mut(kind);
        if building.n > n {
            building.n -= n;
        } else {
            building.n = 0;
        }

        if building.n == 0 {
            building.control = Default::default();
        }

        self.update(res, sim, cache, params);
    }

    pub fn cause_tile_event(
        &mut self,
        p: Coords,
        kind: TileEventKind,
        sim: &mut Sim,
        cache: &mut CycleCache,
        params: &Params,
        res: &mut Resources,
    ) -> bool {
        let cost = params.event.tile_event_costs[&kind];
        if res.enough_to_consume(cost) {
            res.consume(cost);
            super::tile_event::cause_tile_event(self, p, kind, sim, params);
            self.update(res, sim, cache, params);
            true
        } else {
            false
        }
    }

    pub fn animal_spawnable(
        &self,
        p: Coords,
        animal_id: AnimalId,
        params: &Params,
        res: &Resources,
    ) -> bool {
        let attr = &params.animals[&animal_id];

        self.map[p].animal[attr.size as usize].is_none() && attr.cost <= res.gene_point
    }

    pub fn spawn_animal(
        &mut self,
        p: Coords,
        animal_id: AnimalId,
        params: &Params,
        res: &mut Resources,
    ) {
        assert!(self.animal_spawnable(p, animal_id, params, res));

        let attr = &params.animals[&animal_id];
        res.gene_point -= attr.cost;
        self.map[p].animal[attr.size as usize] = Some(Animal {
            id: animal_id,
            n: 0.1,
            evo_exp: 0.0,
        });
    }

    pub fn civilize_animal(
        &mut self,
        p: Coords,
        animal_id: AnimalId,
        params: &Params,
        res: &mut Resources,
    ) {
        res.consume(Cost::GenePoint(params.event.civilize_cost));
        super::civ::civilize_animal(self, params, p, animal_id, true);
    }

    pub fn get_civilizable_animal(&mut self, p: Coords, _params: &Params) -> Option<AnimalId> {
        self.map[p]
            .animal
            .iter()
            .rev()
            .filter_map(|animal| animal.map(|animal| animal.id))
            .next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn building_actions_charge_resources_and_refresh_income_without_advancing() {
        let params = test_params();
        let (mut planet, mut res) = Planet::new(&params.default_start_params, &params);
        let mut sim = Sim::new(&planet, &params);
        let mut cache = CycleCache::new(&planet);
        let kind = SpaceBuilding::AsteroidMiningStation;
        let attrs = params.building_attrs(kind);
        assert!(matches!(attrs.buildable(&res), Break(Cost::Material(_))));
        res.material = attrs.cost;
        assert!(attrs.buildable(&res).is_continue());
        let previous = res.clone();
        let n = planet.space_building(kind).n;
        let Some(BuildingEffect::ProduceMaterial { mass }) = attrs.effect else {
            panic!()
        };

        planet.build_space_building(kind, &mut sim, &mut cache, &params, &mut res);
        assert_eq!(res.material, 0.0);
        assert_eq!(res.used_power, previous.used_power - attrs.power);
        assert_eq!(res.diff_material, previous.diff_material + mass);
        assert_eq!(planet.space_building(kind).n, n + 1);
        assert_eq!(cache.working_buildings[&BuildingKind::Space(kind)], n + 1);
        assert_eq!(res.gene_point, previous.gene_point);
        assert_eq!(planet.cycles, 0);

        planet.demolish_space_building(kind, 1, &mut sim, &mut cache, &params, &mut res);
        assert_eq!(res.material, 0.0);
        assert_eq!(res.used_power, previous.used_power);
        assert_eq!(res.diff_material, previous.diff_material);
        assert_eq!(planet.space_building(kind).n, n);
        assert_eq!(planet.cycles, 0);
    }
}
