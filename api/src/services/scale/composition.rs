use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Composition {
    pub measured_at: DateTime<Utc>,
    pub impedance_ohm: Option<u16>,
    pub body_fat_pct: Option<f64>,
    pub body_water_pct: Option<f64>,
    pub muscle_pct: Option<f64>,
    pub bone_mass_kg: Option<f64>,
    pub bmr_kcal_per_day: Option<u16>,
    pub amr_kcal_per_day: Option<u16>,
    pub bmi: Option<f64>,
    pub body_fat_kg: Option<f64>,
    pub body_water_kg: Option<f64>,
    pub muscle_kg: Option<f64>,
}

pub(super) fn decode(sample: &[u8; 22]) -> Composition {
    let word = |offset: usize| {
        Some(u16::from_be_bytes([sample[offset], sample[offset + 1]]))
            .filter(|&raw| raw != 0 && raw != u16::MAX)
    };
    let tenths = |raw: u16| f64::from(raw) / 10.0;
    let per_mille = |offset| word(offset).filter(|&raw| raw <= 1000);
    let weight = word(4);
    let mass = |share: Option<u16>| {
        let centi_kg = (u32::from(weight?) * 50 * u32::from(share?) + 5000) / 10_000;
        Some(f64::from(centi_kg) / 100.0)
    };
    let stamp = u32::from_be_bytes([sample[0], sample[1], sample[2], sample[3]]) & 0x7fff_ffff;
    let (fat, water, muscle) = (per_mille(8), per_mille(10), per_mille(12));
    Composition {
        measured_at: DateTime::from_timestamp_secs(i64::from(stamp))
            .expect("31-bit seconds fit in chrono"),
        impedance_ohm: word(6),
        body_fat_pct: fat.map(tenths),
        body_water_pct: water.map(tenths),
        muscle_pct: muscle.map(tenths),
        bone_mass_kg: word(14).map(|raw| f64::from(raw) / 20.0),
        bmr_kcal_per_day: word(16),
        amr_kcal_per_day: word(18),
        bmi: word(20).map(tenths),
        body_fat_kg: mass(fat),
        body_water_kg: mass(water),
        muscle_kg: mass(muscle),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: u32 = 1_783_684_800;

    fn frame(stamp: u32, words: [u16; 9]) -> [u8; 22] {
        let mut data = [0; 22];
        data[..4].copy_from_slice(&stamp.to_be_bytes());
        for (bytes, value) in data[4..].as_chunks_mut::<2>().0.iter_mut().zip(words) {
            *bytes = value.to_be_bytes();
        }
        data
    }

    fn json(sample: &[u8; 22]) -> serde_json::Value {
        serde_json::to_value(decode(sample)).unwrap()
    }

    #[test]
    fn sentinels_and_impossible_percentages_decode_as_missing() {
        let stamp = 0x8000_0000 + NOON;
        let sample = frame(
            stamp,
            [1000, 0, 1001, u16::MAX, 0, u16::MAX, 0, u16::MAX, 0],
        );
        assert_eq!(
            json(&sample),
            serde_json::json!({
                "measured_at":"2026-07-10T12:00:00Z","impedance_ohm":null,"body_fat_pct":null,
                "body_water_pct":null,"muscle_pct":null,"bone_mass_kg":null,
                "bmr_kcal_per_day":null,"amr_kcal_per_day":null,"bmi":null,
                "body_fat_kg":null,"body_water_kg":null,"muscle_kg":null
            })
        );
    }

    #[test]
    fn missing_weight_keeps_percentages_without_fabricating_masses() {
        for weight in [0, u16::MAX] {
            let composition = decode(&frame(
                NOON,
                [weight, 512, 1000, 570, 410, 56, 1410, 2240, 201],
            ));
            assert_eq!(composition.body_fat_pct, Some(100.0));
            assert_eq!(composition.muscle_pct, Some(41.0));
            assert_eq!(
                (
                    composition.body_fat_kg,
                    composition.body_water_kg,
                    composition.muscle_kg
                ),
                (None, None, None)
            );
        }
    }

    #[test]
    fn derived_masses_round_to_the_nearest_ten_grams() {
        let composition = decode(&frame(NOON, [1617, 512, 223, 1000, 1, 56, 1410, 2240, 201]));
        assert_eq!(composition.body_fat_kg, Some(18.03));
        assert_eq!(composition.body_water_kg, Some(80.85));
        assert_eq!(composition.muscle_kg, Some(0.08));
    }
}
