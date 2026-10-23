use serde::Deserialize;
use serde_with::{DeserializeAs, SerializeAs};

use super::defs::KELVIN_CELSIUS;

/// Serde adapter for values authored in Celsius and stored in Kelvin.
///
/// Implemented for `f32` only because the parameter schema is `f32`. Changing an
/// annotated field to `f64` requires an `f64` implementation of this adapter.
#[derive(Clone, Copy, Debug)]
pub struct Celsius;

impl SerializeAs<f32> for Celsius {
    fn serialize_as<S>(source: &f32, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_f32(*source - KELVIN_CELSIUS)
    }
}

impl<'de> DeserializeAs<'de, f32> for Celsius {
    fn deserialize_as<D>(deserializer: D) -> Result<f32, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let v = f32::deserialize(deserializer).map_err(serde::de::Error::custom)? + KELVIN_CELSIUS;

        if !v.is_finite() {
            return Err(serde::de::Error::custom(
                "invalid float value for temperature",
            ));
        }

        Ok(v)
    }
}

/// Serde adapter for values authored on a 0..100 scale and stored as 0..1.
///
/// Implemented for `f32` only; an `f64` field needs a matching adapter.
#[derive(Clone, Copy, Debug)]
pub struct Percent;

impl SerializeAs<f32> for Percent {
    fn serialize_as<S>(source: &f32, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_f32(*source / 100.0)
    }
}

impl<'de> DeserializeAs<'de, f32> for Percent {
    fn deserialize_as<D>(deserializer: D) -> Result<f32, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let v = f32::deserialize(deserializer).map_err(serde::de::Error::custom)? / 100.0;

        if !v.is_finite() {
            return Err(serde::de::Error::custom("invalid float value for percent"));
        }

        Ok(v)
    }
}

/// Celsius-authored response curves store their input axis in Kelvin.
pub struct CelsiusCurve;

impl SerializeAs<super::PLCurve> for CelsiusCurve {
    fn serialize_as<S: serde::Serializer>(
        source: &super::PLCurve,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        <Vec<(Celsius, serde_with::Same)>>::serialize_as(&source.as_ref().to_vec(), serializer)
    }
}

impl<'de> DeserializeAs<'de, super::PLCurve> for CelsiusCurve {
    fn deserialize_as<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<super::PLCurve, D::Error> {
        let points: Vec<(f32, f32)> =
            <Vec<(Celsius, serde_with::Same)>>::deserialize_as(deserializer)?;
        super::PLCurve::try_from(points).map_err(serde::de::Error::custom)
    }
}
