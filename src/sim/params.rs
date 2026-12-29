//! Typed parameter containers. Serde preserves the existing RON representation.
//!
//! Tables cannot be indexed with an unrelated enum:
//! ```compile_fail
//! use gaia_maker::{sim::params::ByAge, civilization::civ_energy::EnergySource};
//! let values = ByAge::from([1.0; 6]);
//! let value = values[EnergySource::Biomass];
//! ```
use crate::civilization::civ::{Age, SettlementState};
use crate::civilization::civ_energy::EnergySource;
use crate::ecology::animal::AnimalSize;

use std::{
    marker::PhantomData,
    ops::{Index, IndexMut},
};

use derive_more::{From, Into, IntoIterator};
use num_traits::FromPrimitive;
use rand::RngExt;
use rand::{
    Rng as RandRng,
    distr::{
        uniform::{SampleBorrow, UniformSampler, UniformUsize},
        weighted::WeightedIndex,
    },
};
use serde::{Deserialize, Serialize};
use strum::EnumCount;

/// Uniform sampling for enums whose integer representations are contiguous.
pub struct UniformEnum<E>(UniformUsize, PhantomData<E>);

impl<E> UniformSampler for UniformEnum<E>
where
    E: MinMax,
{
    type X = E;

    fn new<B1, B2>(low: B1, high: B2) -> Result<Self, rand::distr::uniform::Error>
    where
        B1: SampleBorrow<E>,
        B2: SampleBorrow<E>,
    {
        let low = (*low.borrow()).into();
        let high = (*high.borrow()).into();
        Ok(Self(UniformUsize::new(low, high)?, PhantomData))
    }

    fn new_inclusive<B1, B2>(low: B1, high: B2) -> Result<Self, rand::distr::uniform::Error>
    where
        B1: SampleBorrow<E>,
        B2: SampleBorrow<E>,
    {
        let low = (*low.borrow()).into();
        let high = (*high.borrow()).into();
        Ok(Self(UniformUsize::new_inclusive(low, high)?, PhantomData))
    }

    fn sample<R: RandRng + ?Sized>(&self, rng: &mut R) -> Self::X {
        E::from_usize(self.0.sample(rng)).expect("UniformEnum requires contiguous enum values")
    }
}

macro_rules! enum_table {
    ($name:ident, $enum_key:ty) => {
        /// A complete table indexed by its domain enum, never by a raw integer.
        #[derive(
            Clone,
            Copy,
            Debug,
            PartialEq,
            Serialize,
            Deserialize,
            Into,
            From,
            IntoIterator,
            Default
        )]
        #[into_iterator(owned, ref, ref_mut)]
        #[serde(transparent)]
        pub struct $name<T>([T; <$enum_key as strum::EnumCount>::COUNT]);

        impl From<$enum_key> for usize {
            fn from(key: $enum_key) -> Self {
                key as usize
            }
        }

        impl rand::distr::uniform::SampleUniform for $enum_key {
            type Sampler = UniformEnum<Self>;
        }

        impl<T> Index<$enum_key> for $name<T> {
            type Output = T;

            fn index(&self, key: $enum_key) -> &T {
                &self.0[key as usize]
            }
        }

        impl<T> IndexMut<$enum_key> for $name<T> {
            fn index_mut(&mut self, key: $enum_key) -> &mut T {
                &mut self.0[key as usize]
            }
        }

        impl<T> FromIterator<T> for $name<T> {
            fn from_iter<U: IntoIterator<Item = T>>(iter: U) -> Self {
                Self(
                    iter.into_iter()
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap_or_else(|_| {
                            panic!("expected {} table entries", <$enum_key as EnumCount>::COUNT)
                        }),
                )
            }
        }

        impl<T> $name<T> {
            pub fn map<U>(self, f: impl FnMut(T) -> U) -> $name<U> {
                $name(self.0.map(f))
            }
        }

        impl $name<usize> {
            pub fn weights(self) -> Result<WeightedEnum<$enum_key>, rand::distr::weighted::Error> {
                WeightedIndex::new(self.0).map(|weights| WeightedEnum(weights, PhantomData))
            }
        }

        impl MinMax for $enum_key {
            const MIN: Self = Self::from_repr(0).expect("enum table must start at zero");
            const MAX: Self = Self::from_repr((Self::COUNT - 1) as _)
                .expect("enum table must have contiguous variants");
        }
    };
}

pub trait MinMax: Copy + EnumCount + Into<usize> + num_traits::FromPrimitive {
    const MIN: Self;
    const MAX: Self;
}

/// A weighted distribution whose outcomes are enum variants.
#[derive(Clone, Debug)]
pub struct WeightedEnum<E>(WeightedIndex<usize>, PhantomData<E>);

impl<E: MinMax> rand::distr::Distribution<E> for WeightedEnum<E> {
    fn sample<R: rand::Rng + ?Sized>(&self, rng: &mut R) -> E {
        E::from_usize(self.0.sample(rng)).expect("enum table must have contiguous variants")
    }
}

enum_table!(ByAge, Age);
enum_table!(ByEnergySource, EnergySource);
enum_table!(ByAnimalSize, AnimalSize);
enum_table!(BySettlementState, SettlementState);

/// Advancement thresholds for the five ages that have a successor.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AgeThresholds([f32; Age::COUNT - 1]);

impl AgeThresholds {
    pub fn get(&self, age: Age) -> Option<f32> {
        self.0.get(age as usize).copied()
    }
}

impl Age {
    pub fn next(self) -> Option<Self> {
        use num_traits::FromPrimitive;
        Self::from_usize(self as usize + 1)
    }

    pub fn previous(self) -> Option<Self> {
        (self as usize).checked_sub(1).and_then(Self::from_usize)
    }
}

/// Piecewise linear response, clamped to its endpoint values.
///
/// Construction validates the data once, before a simulation can consume it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<(f32, f32)>", into = "Vec<(f32, f32)>")]
pub struct PLCurve(Vec<(f32, f32)>);

impl TryFrom<Vec<(f32, f32)>> for PLCurve {
    type Error = &'static str;

    fn try_from(points: Vec<(f32, f32)>) -> Result<Self, Self::Error> {
        if points.len() < 2 {
            return Err("a curve needs at least two points");
        }
        if points.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
            return Err("curve coordinates must be finite");
        }
        if points.windows(2).any(|p| p[0].0 >= p[1].0) {
            return Err("curve inputs must be strictly increasing");
        }
        Ok(Self(points))
    }
}

impl From<PLCurve> for Vec<(f32, f32)> {
    fn from(curve: PLCurve) -> Self {
        curve.0
    }
}

impl AsRef<[(f32, f32)]> for PLCurve {
    fn as_ref(&self) -> &[(f32, f32)] {
        &self.0
    }
}

impl PLCurve {
    pub fn sample(&self, x: f32) -> f32 {
        let first = self.0[0];
        let last = self.0[self.0.len() - 1];
        if first.0 >= x {
            return first.1;
        } else if last.0 <= x {
            return last.1;
        }
        for p in self.0.windows(2) {
            let [(x0, y0), (x1, y1)] = [p[0], p[1]];
            if x0 < x && x <= x1 {
                let a = (y1 - y0) / (x1 - x0);
                let b = (x1 * y0 - x0 * y1) / (x1 - x0);
                return a * x + b;
            }
        }
        panic!("invalid input for interpolation: {x}")
    }
}

/// Optional terrain remapping. An empty RON list means the identity function.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "Vec<(f32, f32)>", into = "Vec<(f32, f32)>")]
pub struct HeightCurve(Option<PLCurve>);

impl TryFrom<Vec<(f32, f32)>> for HeightCurve {
    type Error = &'static str;

    fn try_from(points: Vec<(f32, f32)>) -> Result<Self, Self::Error> {
        if points.is_empty() {
            Ok(Self::default())
        } else {
            PLCurve::try_from(points).map(|curve| Self(Some(curve)))
        }
    }
}

impl From<HeightCurve> for Vec<(f32, f32)> {
    fn from(curve: HeightCurve) -> Self {
        curve.0.map(Into::into).unwrap_or_default()
    }
}

impl HeightCurve {
    pub fn sample(&self, height: f32) -> f32 {
        self.0.as_ref().map_or(height, |curve| curve.sample(height))
    }
}

/// A probability retains the precision of the authored parameter.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct Probability<T>(T);

macro_rules! probability {
    ($float:ty) => {
        impl TryFrom<$float> for Probability<$float> {
            type Error = &'static str;

            fn try_from(value: $float) -> Result<Self, Self::Error> {
                if (0.0..=1.0).contains(&value) {
                    Ok(Self(value))
                } else {
                    Err("probability must be finite and between zero and one")
                }
            }
        }

        impl From<Probability<$float>> for $float {
            fn from(value: Probability<$float>) -> Self {
                value.0
            }
        }

        impl<'de> Deserialize<'de> for Probability<$float> {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                Self::try_from(<$float>::deserialize(d)?).map_err(serde::de::Error::custom)
            }
        }
    };
}

probability!(f32);
probability!(f64);

impl<T: Copy> Probability<T> {
    pub fn get(self) -> T {
        self.0
    }
}

impl<T: Copy + Into<f64>> rand::distr::Distribution<bool> for Probability<T> {
    fn sample<R: rand::Rng + ?Sized>(&self, rng: &mut R) -> bool {
        use rand::RngExt;
        rng.random_bool(self.0.into())
    }
}

/// A validated, nonempty half-open sampling range, authored as `(start, end)`. Must not be a newtype over [std::ops::Range] because that type is not/cannot be [Copy]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SamplingRange<T> {
    start: T,
    end: T,
}

impl<T: Serialize> Serialize for SamplingRange<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        (&self.start, &self.end).serialize(serializer)
    }
}

impl<T> SamplingRange<T> {
    pub fn start(&self) -> &T {
        &self.start
    }

    pub fn end(&self) -> &T {
        &self.end
    }
}

impl<T: Copy + PartialOrd + rand::distr::uniform::SampleUniform> TryFrom<(T, T)>
    for SamplingRange<T>
{
    type Error = rand::distr::uniform::Error;

    fn try_from(bounds: (T, T)) -> Result<Self, Self::Error> {
        rand::distr::Uniform::new(bounds.0, bounds.1)?;
        let (start, end) = bounds;
        Ok(Self { start, end })
    }
}

impl<'de, T> Deserialize<'de> for SamplingRange<T>
where
    T: Deserialize<'de> + Copy + PartialOrd + rand::distr::uniform::SampleUniform,
{
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::try_from(<(T, T)>::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

impl<T> From<SamplingRange<T>> for std::ops::Range<T> {
    fn from(range: SamplingRange<T>) -> Self {
        let SamplingRange { start, end } = range;
        Self { start, end }
    }
}

impl<T: Copy + PartialOrd + rand::distr::uniform::SampleUniform> rand::distr::Distribution<T>
    for SamplingRange<T>
{
    fn sample<R: rand::Rng + ?Sized>(&self, rng: &mut R) -> T {
        rng.random_range(self.start..self.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::load_planet_assets;
    use crate::civilization::civ::CivParams;
    use crate::civilization::civ::Population;
    use crate::civilization::civ_energy::CivEnergyParams;
    use crate::climate::water::WaterParams;
    use crate::events::EventParams;
    use crate::world::KELVIN_CELSIUS;

    use rand::{RngExt, SeedableRng, rngs::SmallRng};

    #[test]
    fn enum_sampling_respects_bounds_and_preserves_seeded_draws() {
        use rand::distr::{Distribution, Uniform, uniform::SampleUniform};

        #[allow(
            clippy::needless_borrows_for_generic_args,
            reason = "Exercise borrowed enum bounds as well as owned bounds"
        )]
        fn check<E: MinMax + SampleUniform + PartialOrd + std::fmt::Debug>() {
            assert_eq!(E::MIN.into(), 0_usize);
            assert_eq!(E::MAX.into(), E::COUNT - 1);
            let low = E::from_usize(1).unwrap();
            let exclusive = Uniform::new(&low, &E::MAX).unwrap();
            let inclusive = Uniform::new_inclusive(&low, &E::MAX).unwrap();
            let raw_exclusive = Uniform::new(1, E::COUNT - 1).unwrap();
            let raw_inclusive = Uniform::new_inclusive(1, E::COUNT - 1).unwrap();
            let mut typed = SmallRng::seed_from_u64(42);
            let mut raw = typed.clone();
            for _ in 0..100 {
                assert_eq!(
                    exclusive.sample(&mut typed).into(),
                    raw_exclusive.sample(&mut raw)
                );
                assert_eq!(
                    inclusive.sample(&mut typed).into(),
                    raw_inclusive.sample(&mut raw)
                );
                assert_eq!(typed.random_range(E::MAX..=E::MAX), E::MAX);
                raw.random_range((E::COUNT - 1)..=(E::COUNT - 1));
            }
            assert!(Uniform::new(low, low).is_err());
            assert!(Uniform::new(E::MAX, E::MIN).is_err());
            assert!(Uniform::new_inclusive(E::MAX, E::MIN).is_err());
        }

        check::<Age>();
        check::<EnergySource>();
        check::<AnimalSize>();
        check::<SettlementState>();
    }

    #[test]
    fn weighted_enum_tables_sample_their_key_type() {
        let rows = BySettlementState::from([
            BySettlementState::from([0, 1, 0, 0]),
            BySettlementState::from([0, 0, 1, 0]),
            BySettlementState::from([0, 0, 0, 1]),
            BySettlementState::from([1, 0, 0, 0]),
        ]);
        let transitions = rows.map(|row| row.weights().unwrap());
        let mut rng = SmallRng::seed_from_u64(42);
        for (current, next) in [
            (SettlementState::Growing, SettlementState::Stable),
            (SettlementState::Stable, SettlementState::Declining),
            (SettlementState::Declining, SettlementState::Deserted),
            (SettlementState::Deserted, SettlementState::Growing),
        ] {
            assert_eq!(rng.sample(&transitions[current]), next);
        }
        assert!(BySettlementState::from([0; 4]).weights().is_err());

        let mut raw = rng.clone();
        let typed = ByAnimalSize::from([1, 3, 2]).weights().unwrap();
        let weights = WeightedIndex::new([1_usize, 3, 2]).unwrap();
        for _ in 0..100 {
            assert_eq!(usize::from(rng.sample(&typed)), raw.sample(&weights));
        }
    }

    #[test]
    fn collecting_enum_tables_requires_exactly_one_value_per_variant() {
        let table: ByAnimalSize<_> = (0..3).collect();
        assert_eq!(table[AnimalSize::Large], 2);
        for len in [2, 4] {
            assert!(std::panic::catch_unwind(|| (0..len).collect::<ByAnimalSize<_>>()).is_err());
        }
    }

    #[test]
    #[ignore = "crate::build() leaves the app in AssetLoading without the loaded params resources; these asset-value assertions are likely to change in the near future refactor"]
    fn existing_assets_load_and_round_trip() {
        use bevy::prelude::*;

        fn check(
            energy: Res<CivEnergyParams>,
            civ: Res<CivParams>,
            water: Res<WaterParams>,
            events: Res<EventParams>,
        ) {
            assert_eq!(
                energy.energy_efficiency[Age::Industrial][EnergySource::FossilFuel],
                35.0
            );
            assert_eq!(civ.settlement_init_pop[Age::Stone], Population::from(1.0));
            assert_eq!(water.ocean_vaporization_table.sample(KELVIN_CELSIUS), 200.0);
            let restored: EventParams =
                ron::from_str(&ron::to_string(&events.clone()).unwrap()).unwrap();
            assert_eq!(restored.civilize_cost, events.civilize_cost);
            let restored: CivEnergyParams =
                ron::from_str(&ron::to_string(&energy.clone()).unwrap()).unwrap();
            assert_eq!(restored.energy_efficiency, energy.energy_efficiency);
            let restored: WaterParams =
                ron::from_str(&ron::to_string(&water.clone()).unwrap()).unwrap();
            for temperature in [253.15, 273.15, 293.15, 313.15] {
                assert_eq!(
                    restored.ocean_vaporization_table.sample(temperature),
                    water.ocean_vaporization_table.sample(temperature)
                );
            }
        }

        crate::build().world_mut().run_system_cached(check).unwrap();
    }

    #[test]
    fn curves_reject_invalid_points_and_preserve_interpolation() {
        let height: HeightCurve = ron::from_str("[]").unwrap();
        assert_eq!(height.sample(0.45), 0.45);
        assert_eq!(ron::to_string(&height).unwrap(), "[]");
        assert!(ron::from_str::<HeightCurve>("[(0.0, 1.0)]").is_err());
        for source in [
            "[]",
            "[(0.0, 1.0)]",
            "[(1.0, 1.0), (0.0, 2.0)]",
            "[(0.0, 1.0), (0.0, 2.0)]",
            "[(NaN, 1.0), (1.0, 2.0)]",
            "[(0.0, 1.0), (1.0, inf)]",
        ] {
            assert!(ron::from_str::<PLCurve>(source).is_err(), "{source}");
        }
        let curve = PLCurve::try_from(vec![(0.0, 2.0), (2.0, 6.0), (4.0, 0.0)]).unwrap();
        for (x, expected) in [(-1.0, 2.0), (0.0, 2.0), (1.0, 4.0), (3.0, 3.0), (5.0, 0.0)] {
            assert_eq!(curve.sample(x), expected);
        }
    }

    #[test]
    fn invalid_probabilities_and_ranges_fail_at_deserialization() {
        for source in ["-0.01", "1.01", "NaN", "inf"] {
            assert!(ron::from_str::<Probability<f32>>(source).is_err());
            assert!(ron::from_str::<Probability<f64>>(source).is_err());
        }
        for source in ["(2, 1)", "(1, 1)"] {
            assert!(ron::from_str::<SamplingRange<usize>>(source).is_err());
        }
        for source in ["(2.0, 1.0)", "(1.0, 1.0)", "(NaN, 2.0)", "(0.0, inf)"] {
            assert!(ron::from_str::<SamplingRange<f32>>(source).is_err());
        }
        let mut rng = SmallRng::seed_from_u64(42);
        assert!(!rng.sample(Probability::try_from(0.0_f32).unwrap()));
        assert!(rng.sample(Probability::try_from(1.0_f64).unwrap()));
    }

    #[test]
    fn typed_sampling_preserves_seeded_draws() {
        let mut typed = SmallRng::seed_from_u64(42);
        let mut raw = typed.clone();
        let probability = Probability::try_from(0.2_f32).unwrap();
        let range = SamplingRange::try_from((10_usize, 40)).unwrap();
        for _ in 0..100 {
            assert_eq!(
                typed.sample(probability),
                raw.random_bool(f64::from(0.2_f32))
            );
            assert_eq!(typed.sample(range), raw.random_range(10..40));
        }
    }

    #[test]
    fn enum_tables_and_population_preserve_the_wire_format() {
        let values = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0];
        let table = ByAge::from(values);
        assert_eq!(
            ron::to_string(&table).unwrap(),
            ron::to_string(&values).unwrap()
        );
        assert_eq!(
            rmp_serde::to_vec(&table).unwrap(),
            rmp_serde::to_vec(&values).unwrap()
        );
        assert!(ron::from_str::<ByAge<f32>>("(1, 2, 3)").is_err());
        let population = Population::from(12.5);
        assert_eq!(population / Population::from(2.5), 5.0);
        assert_eq!(population * 2.0, Population::from(25.0));
        assert_eq!(
            rmp_serde::to_vec(&population).unwrap(),
            rmp_serde::to_vec(&12.5_f32).unwrap()
        );
    }

    #[test]
    fn age_transitions_handle_both_endpoints() {
        assert_eq!(Age::Stone.previous(), None);
        assert_eq!(Age::EarlySpace.next(), None);
        assert_eq!(Age::Iron.next(), Some(Age::Industrial));
        let thresholds: AgeThresholds = ron::from_str("(150, 200, 300, 500, 800)").unwrap();
        assert_eq!(thresholds.get(Age::Atomic), Some(800.0));
        assert_eq!(thresholds.get(Age::EarlySpace), None);
    }
}
