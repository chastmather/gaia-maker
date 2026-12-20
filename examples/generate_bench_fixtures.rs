//! Regenerates `benches/fixtures/*.msgpack` from the game's pre-built start
//! planets.
//!
//! Run with:
//!
//! ```sh
//! cargo run --example generate_bench_fixtures
//! ```
//!
//! The output is committed. Re-run when planet generation, the start planet
//! assets, or the `planet::save` wire layout changes. Fixtures contain both
//! `Planet` and `Resources` in the legacy MessagePack record. The benchmark
//! exists to compare simulation work, not to benchmark generation.

#[path = "../benches/common/mod.rs"]
#[allow(dead_code)] // shared with the benchmark, which uses more of it
mod common;

use gaia_maker::planet::Planet;

fn main() {
    let mut params = common::load_params();
    let planets = common::load_start_planets(&mut params);

    let dir = std::path::Path::new("benches/fixtures");
    std::fs::create_dir_all(dir).expect("cannot create benches/fixtures");

    for (id, start_params) in planets {
        let (planet, map, res, civs, events) = Planet::new(&start_params, &params);
        let bytes = gaia_maker::planet::save::to_vec(&planet, &res, &civs, &events, &map)
            .expect("cannot serialize planet fixture");
        let path = dir.join(format!("{id}.msgpack"));
        std::fs::write(&path, &bytes).expect("cannot write planet fixture");
        println!("wrote {} ({} bytes)", path.display(), bytes.len());
    }
}
