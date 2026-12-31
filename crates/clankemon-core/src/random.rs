use serde::{Deserialize, Serialize};

/// Our own dice (SplitMix64). They're saved with the world, so the same start always gives the same story.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0 to just below 1.
    pub fn fraction(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn chance(&mut self, chance: f64) -> bool {
        self.fraction() < chance
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        from.get((self.fraction() * from.len() as f64) as usize)
    }

    /// One with a weight of 2 comes up twice as often as one with 1.
    pub fn pick_weighed<T: Copy>(&mut self, from: &[(T, f64)]) -> Option<T> {
        let mut at = self.fraction() * from.iter().map(|(_, weight)| weight).sum::<f64>();
        let found = from.iter().find(|(_, weight)| {
            at -= weight;
            at < 0.0
        });
        found.or(from.last()).map(|(it, _)| *it)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_dice_also_after_saving() {
        let mut a = Random::new(u64::MAX - 5);
        a.next();
        let mut b: Random = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!([a.next(), a.next()], [b.next(), b.next()]);
    }

    #[test]
    fn every_side_comes_up_equally_often() {
        let mut random = Random::new(1);
        let mut counts = [0; 6];
        for _ in 0..60_000 {
            counts[*random.pick(&[0, 1, 2, 3, 4, 5]).unwrap()] += 1;
        }
        assert!(counts.iter().all(|n| (9_500..10_500).contains(n)), "{counts:?}");
        assert_eq!(random.pick::<u8>(&[]), None);
    }

    #[test]
    fn a_heavier_side_comes_up_more_often() {
        let mut random = Random::new(1);
        let mut counts = [0; 3];
        for _ in 0..60_000 {
            counts[random.pick_weighed(&[(0, 1.0), (1, 2.0), (2, 3.0)]).unwrap()] += 1;
        }
        assert!((9_500..10_500).contains(&counts[0]), "{counts:?}");
        assert!((19_500..20_500).contains(&counts[1]), "{counts:?}");
        assert_eq!(random.pick_weighed::<u8>(&[]), None);
    }
}
