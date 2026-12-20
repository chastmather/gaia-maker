use std::ops::ControlFlow::{self, Break, Continue};

use super::*;
use bevy::prelude::{Commands, In, Res, ResMut};

impl BuildingAttrs {
    pub fn buildable(&self, res: &Resources) -> ControlFlow<Cost> {
        if res.surplus_power() + self.power < 0.0 {
            return Break(Cost::Power {
                min_cost: self.power,
                cycles: 0,
            });
        }
        if self.cost > res.material {
            return Break(Cost::Material {
                min_cost: self.cost,
            });
        }
        Continue(())
    }
}

impl Planet {
    pub fn place(
        &mut self,
        tiles: &mut Tiles,
        p: Coords,
        structure: Structure,
        params: &Params,
        res: &mut Resources,
    ) {
        assert!(self.placeable(tiles, p));
        let kind = structure.kind();
        tiles.get_mut(p).structure = Some(structure);

        res.material -= params.structures[&kind].building.cost;
    }

    pub fn placeable(&self, tiles: &Tiles, p: Coords) -> bool {
        if !tiles.in_range(p) {
            return false;
        }
        tiles.get(p).structure.is_none()
    }

    pub fn demolition(&mut self, tiles: &mut Tiles, p: Coords) -> bool {
        let structure = &mut tiles.get_mut(p).structure;
        if structure.is_some() && !matches!(structure, Some(Structure::Settlement(_))) {
            *structure = None;
            true
        } else {
            false
        }
    }

    pub fn cause_tile_event(
        &mut self,
        tiles: &Tiles,
        p: Coords,
        kind: TileEventKind,
        sim: &mut Sim,
        params: &Params,
        res: &mut Resources,
        events: &mut Events,
        commands: &mut Commands,
    ) -> bool {
        let cost = params.event.tile_event_costs[&kind];
        if res.enough_to_consume(cost) {
            res.consume(cost);
            super::tile_event::cause_tile_event(
                self, tiles, p, kind, sim, params, events, commands,
            );
            true
        } else {
            false
        }
    }

    pub fn animal_spawnable(
        &self,
        tiles: &Tiles,
        p: Coords,
        animal_id: AnimalId,
        params: &Params,
        res: &Resources,
    ) -> bool {
        let attr = &params.animals[&animal_id];

        tiles.get(p).animal[attr.size as usize].is_none() && attr.cost <= res.gene_point
    }

    pub fn spawn_animal(
        &mut self,
        tiles: &mut Tiles,
        p: Coords,
        animal_id: AnimalId,
        params: &Params,
        res: &mut Resources,
    ) {
        assert!(self.animal_spawnable(tiles, p, animal_id, params, res));

        let attr = &params.animals[&animal_id];
        res.gene_point -= attr.cost;
        tiles.get_mut(p).animal[attr.size as usize] = Some(Animal {
            id: animal_id,
            n: 0.1,
            evo_exp: 0.0,
        });
    }

    pub fn civilize_animal(
        &mut self,
        tiles: &mut Tiles,
        p: Coords,
        animal_id: AnimalId,
        params: &Params,
        res: &mut Resources,
        civs: &mut Civs,
    ) {
        res.consume(Cost::GenePoint {
            min_cost: params.event.civilize_cost,
        });
        super::civ::civilize_animal(self, tiles, params, p, animal_id, true, civs);
    }

    pub fn get_civilizable_animal(
        &self,
        tiles: &Tiles,
        p: Coords,
        _params: &Params,
    ) -> Option<AnimalId> {
        tiles
            .get(p)
            .animal
            .iter()
            .rev()
            .filter_map(|animal| animal.map(|animal| animal.id))
            .next()
    }
}

impl SpaceBuilding {
    pub fn build(
        In(kind): In<Self>,
        mut planet: ResMut<Planet>,
        params: Res<Params>,
        mut res: ResMut<Resources>,
    ) {
        let attrs = params.building_attrs(kind);
        if attrs.buildable(&res).is_break()
            || attrs
                .build_max
                .is_some_and(|max| planet.space_building(kind).n >= max)
        {
            return;
        }
        res.material -= attrs.cost;
        let building = planet.space_building_mut(kind);
        building.n += 1;

        if building.n == 1 {
            // Set initial control value at the first build
            match attrs.control {
                BuildingControl::AlwaysEnabled => (),
                BuildingControl::IncreaseRate => {
                    building.control = BuildingControlValue::IncreaseRate(0);
                }
            }
        }
    }

    pub fn demolish(In((kind, n)): In<(Self, usize)>, mut planet: ResMut<Planet>) {
        let building = planet.space_building_mut(kind);
        if building.n > n {
            building.n -= n;
        } else {
            building.n = 0;
        }

        if building.n == 0 {
            building.control = Default::default();
        }
    }
}
