//! Clamped lookups: the design's overflow rule (design.md "Rules: clamp what retail overflows").

use serde::{Deserialize, Serialize};

/// An indexed table whose lookup clamps the index to its last entry, where retail reads past
/// the end (deviations.md D-T1..D-T4). Never empty (checked by `Rules::validate`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Table<T>(pub Vec<T>);

impl<T: Copy> Table<T> {
    /// Entry `i`, or the last entry when `i` is past the end.
    pub fn get(&self, i: usize) -> T {
        self.0[i.min(self.0.len() - 1)]
    }

    /// As `get`, with negative indices clamped to the first entry.
    pub fn at(&self, i: i32) -> T {
        self.get(i.max(0) as usize)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Index of the last entry: inputs at or past it all read the same value.
    pub fn last_index(&self) -> usize {
        self.0.len() - 1
    }
}

/// A step function over thresholds, as the retail band tables (condition bonus, strength bonus,
/// armour cut): `[[from, value], ...]` in ascending `from`. Inputs below the first threshold take
/// the first value; there is no end to overflow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bands(pub Vec<(i32, i32)>);

impl Bands {
    pub fn get(&self, x: i32) -> i32 {
        self.0
            .iter()
            .rev()
            .find(|&&(from, _)| x >= from)
            .unwrap_or(&self.0[0])
            .1
    }

    /// The index of the band `x` falls in (0 below the first threshold).
    pub fn index(&self, x: i32) -> usize {
        self.0.iter().rposition(|&(from, _)| x >= from).unwrap_or(0)
    }

    /// The bands as `(from, to, value)`, `to` inclusive (`None` for the open last band).
    pub fn ranges(&self) -> impl Iterator<Item = (i32, Option<i32>, i32)> + '_ {
        self.0
            .iter()
            .enumerate()
            .map(|(i, &(from, v))| (from, self.0.get(i + 1).map(|n| n.0 - 1), v))
    }

    pub(crate) fn is_sorted(&self) -> bool {
        !self.0.is_empty() && self.0.windows(2).all(|w| w[0].0 < w[1].0)
    }
}

/// An inclusive `[min, max]` range, as the retail `rand_range` takes it.
pub type Range = [i32; 2];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_clamps_past_end_and_below_zero() {
        let t = Table(vec![1, 2, 3]);
        assert_eq!(t.get(0), 1);
        assert_eq!(t.get(2), 3);
        assert_eq!(t.get(3), 3);
        assert_eq!(t.get(usize::MAX), 3);
        assert_eq!(t.at(-5), 1);
    }

    #[test]
    fn bands_step() {
        let b = Bands(vec![(0, -10), (11, 0), (31, 10)]);
        assert_eq!(b.get(-3), -10);
        assert_eq!(b.get(10), -10);
        assert_eq!(b.get(11), 0);
        assert_eq!(b.get(30), 0);
        assert_eq!(b.get(1000), 10);
        let r: Vec<_> = b.ranges().collect();
        assert_eq!(
            r,
            vec![(0, Some(10), -10), (11, Some(30), 0), (31, None, 10)]
        );
    }
}
