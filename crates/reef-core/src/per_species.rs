//! Counts per species in saves and configs: a list, in which one from before some species existed has fewer entries.
//! For fields that are arrays in the order of a species' `ALL`: `#[serde(with = "crate::per_species")]`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The entries of `given`, and nothing for the species that came later.
pub(crate) fn padded<T: Copy + Default, const N: usize>(given: &[T]) -> [T; N] {
    std::array::from_fn(|k| given.get(k).copied().unwrap_or_default())
}

pub(crate) fn serialize<S: Serializer, T: Serialize, const N: usize>(
    counts: &[T; N],
    s: S,
) -> Result<S::Ok, S::Error> {
    counts.as_slice().serialize(s)
}

pub(crate) fn deserialize<'de, D, T, const N: usize>(d: D) -> Result<[T; N], D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Copy + Default,
{
    Ok(padded(&Vec::<T>::deserialize(d)?))
}
