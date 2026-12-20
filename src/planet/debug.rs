use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::{LazyLock, RwLock};

use bevy::prelude::Commands;
use geom::Coords;

use crate::planet::*;

static POS_FOR_LOG: LazyLock<RwLock<Option<Coords>>> = LazyLock::new(RwLock::default);
static TILE_LOGS: LazyLock<RwLock<BTreeMap<&'static str, String>>> = LazyLock::new(RwLock::default);

pub fn clear_logs(p: Option<Coords>) {
    *POS_FOR_LOG.write().unwrap() = p;
    TILE_LOGS.write().unwrap().clear();
}

pub fn tile_logs() -> impl std::ops::Deref<Target = BTreeMap<&'static str, String>> {
    TILE_LOGS.read().unwrap()
}

#[allow(unused)]
pub(super) fn tile_log<F: FnOnce(Coords) -> T, T: ToString>(
    target: Coords,
    name: &'static str,
    f: F,
) {
    if *POS_FOR_LOG.read().unwrap() == Some(target) {
        TILE_LOGS.write().unwrap().insert(name, f(target).to_string());
    }
}

pub fn tile_debug_info(
    tiles: &Tiles,
    sim: &Sim,
    cache: &CycleCache,
    p: Coords,
) -> Vec<(&'static str, String)> {
    let mut v = Vec::new();
    let tile = tiles.get(p);

    v.push(("height", format!("{:.1}", tile.height)));
    v.push(("humidity", format!("{:.1}", sim.humidity[p])));
    v.push(("albedo", format!("{}", sim.albedo[p])));
    v.push(("sea_temp", format!("{:.1}", tile.sea_temp - KELVIN_CELSIUS)));
    v.push(("ice", format!("{}", tile.ice)));
    v.push(("buried carbon", format!("{:.2e}", tile.buried_carbon)));
    v.push(("animal0", animals_debug_text_in_tile(&tile.animal[0])));
    v.push(("animal1", animals_debug_text_in_tile(&tile.animal[1])));
    v.push(("animal2", animals_debug_text_in_tile(&tile.animal[2])));
    v.push((
        "pop, tech_exp",
        match &tile.structure {
            Some(Structure::Settlement(settlement)) => {
                format!(
                    "{}: {:.2}, {:+.1}",
                    settlement.id, settlement.pop, settlement.tech_exp,
                )
            }
            _ => "-".into(),
        },
    ));
    v.push((
        "settlement state",
        match &tile.structure {
            Some(Structure::Settlement(settlement)) => {
                format!(
                    "{} {}",
                    settlement.state.as_ref(),
                    settlement.since_state_changed,
                )
            }
            _ => "-".into(),
        },
    ));
    v.push((
        "strength",
        match &tile.structure {
            Some(Structure::Settlement(settlement)) => {
                format!("{}", settlement.str)
            }
            _ => "-".into(),
        },
    ));
    v.push(("energy efficiency", format!("{:.1}", cache.energy_eff[p])));

    v
}

fn animals_debug_text_in_tile(animal: &Option<Animal>) -> String {
    let Some(animal) = animal else {
        return "-".into();
    };

    format!(
        "{}(n={:.3})(evo={:.1})",
        animal.id, animal.n, animal.evo_exp,
    )
}

pub trait PlanetDebug {
    fn edit_biome(&mut self, tiles: &mut Tiles, p: Coords, biome: Biome);
    fn change_height(
        &mut self,
        tiles: &mut Tiles,
        p: Coords,
        value: i32,
        sim: &mut Sim,
        params: &Params,
    );
    fn place_settlement(
        &mut self,
        tiles: &mut Tiles,
        p: Coords,
        settlement: Settlement,
        civs: &mut Civs,
    );
    fn cause_decadence(
        &mut self,
        tiles: &Tiles,
        p: Coords,
        sim: &mut Sim,
        params: &Params,
        events: &mut Events,
        civs: &Civs,
        commands: &mut Commands,
    );
    fn cause_civil_war(
        &mut self,
        tiles: &Tiles,
        p: Coords,
        sim: &mut Sim,
        params: &Params,
        events: &mut Events,
        commands: &mut Commands,
    );
    fn cause_nuclear_explosion(
        &mut self,
        tiles: &Tiles,
        p: Coords,
        sim: &mut Sim,
        params: &Params,
        commands: &mut Commands,
    );
    fn delete_civilization(
        &mut self,
        tiles: &mut Tiles,
        civs: &mut Civs,
        events: &mut Events,
        commands: &mut Commands,
    );
    fn delete_animals(&mut self, tiles: &mut Tiles);
    fn height_map_as_string(&self, tiles: &Tiles) -> String;
}

impl PlanetDebug for Planet {
    fn edit_biome(&mut self, tiles: &mut Tiles, p: Coords, biome: Biome) {
        tiles.get_mut(p).biome = biome;
    }

    fn change_height(
        &mut self,
        tiles: &mut Tiles,
        p: Coords,
        value: i32,
        sim: &mut Sim,
        params: &Params,
    ) {
        tiles.get_mut(p).height += value;
        self.update_sea_level(tiles, sim, params);
    }

    fn place_settlement(
        &mut self,
        tiles: &mut Tiles,
        p: Coords,
        settlement: Settlement,
        civs: &mut Civs,
    ) {
        if tiles.get(p).structure.is_none() {
            civs.get_or_insert(settlement.id);
            tiles.get_mut(p).structure = Some(Structure::Settlement(settlement));
        }
    }

    fn cause_decadence(
        &mut self,
        tiles: &Tiles,
        p: Coords,
        sim: &mut Sim,
        params: &Params,
        events: &mut Events,
        civs: &Civs,
        commands: &mut Commands,
    ) {
        super::decadence::cause_decadence(self, tiles, sim, params, p, events, civs, commands);
    }

    fn cause_civil_war(
        &mut self,
        tiles: &Tiles,
        p: Coords,
        sim: &mut Sim,
        params: &Params,
        events: &mut Events,
        commands: &mut Commands,
    ) {
        if let Some(Structure::Settlement(settlement)) = tiles.get(p).structure {
            super::war::start_civil_war(tiles, sim, params, p, settlement, events, commands);
        }
    }

    fn cause_nuclear_explosion(
        &mut self,
        tiles: &Tiles,
        p: Coords,
        _sim: &mut Sim,
        params: &Params,
        commands: &mut Commands,
    ) {
        commands.trigger(TileEvent {
            entity: tiles.entity(p),
            event: EventsEnum::NuclearExplosion {
                remaining_cycles: params.event.nuclear_explosion_cycles,
            },
        });
    }

    fn delete_civilization(
        &mut self,
        tiles: &mut Tiles,
        civs: &mut Civs,
        events: &mut Events,
        commands: &mut Commands,
    ) {
        civs.clear();
        events.clear();
        for p in tiles.iter_idx() {
            let entity = tiles.entity(p);
            if matches!(tiles.get(p).structure, Some(Structure::Settlement(_))) {
                tiles.get_mut(p).structure = None;
            }
            commands
                .entity(entity)
                .remove::<TileVehicle>()
                .remove::<TileTroop>();
        }
    }

    fn delete_animals(&mut self, tiles: &mut Tiles) {
        for p in tiles.iter_idx() {
            tiles.get_mut(p).animal = [None; 3];
        }
    }

    fn height_map_as_string(&self, tiles: &Tiles) -> String {
        let mut s = String::new();
        write!(s, "[").unwrap();
        for (i, p) in tiles.iter_idx().enumerate() {
            let separator = if i == 0 { "" } else { "," };
            let newline = if i % 64 == 0 { "\n" } else { "" };
            write!(s, "{}{}{:.2}", separator, newline, tiles.get(p).height).unwrap();
        }
        write!(s, "]").unwrap();
        s
    }
}
