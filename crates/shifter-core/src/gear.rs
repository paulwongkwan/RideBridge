//! Virtual drivetrain: Zwift-style gear ranges, rings, cassette and shift styles.

pub const RANGE_ROAD_SHIMANO_COMPACT: &str = "Road · Shimano 12s Compact 50/34 11-34";
pub const RANGE_ROAD_SHIMANO_RACE: &str = "Road · Shimano 12s Race 52/36 11-30";
pub const RANGE_ROAD_SRAM_CLIMB: &str = "Road · SRAM AXS 12s 46/33 10-36";
pub const RANGE_GRAVEL_GRX: &str = "Gravel · Shimano GRX 2x12 48/31 11-36";
pub const RANGE_MTB_SHIMANO_1X12: &str = "MTB · Shimano XT 1x12 32T 10-51";
pub const RANGE_MTB_SRAM_EAGLE: &str = "MTB · SRAM Eagle 1x12 32T 10-52";

pub const RANGE_MIXED: &str = "Mixed Terrain 1x24";
pub const RANGE_FLAT: &str = "Flat 53/39 10-28";
pub const RANGE_ALL_ROUND: &str = "All-Arounder 48/35 10-33";
pub const RANGE_CLIMB: &str = "Climbing 43/30 10-36";
pub const RANGE_CUSTOM: &str = "Custom";

pub const RATIO_MIN: f32 = 0.5;
pub const RATIO_MAX: f32 = 5.0;

/// Map a ratio into the configured FTMS resistance span. `bounds` are the
/// easiest and hardest raw ratios of the current drivetrain, so the full
/// resistance range is used for every gear preset rather than only for the
/// widest one.
pub fn ftms_resistance_percent(
    ratio: f32,
    bounds: (f32, f32),
    base_pct: f32,
    span_pct: f32,
    pressure: f32,
) -> f32 {
    let denominator = (bounds.1 - bounds.0).max(0.0001);
    let norm = ((ratio - bounds.0) / denominator).clamp(0.0, 1.0);
    (base_pct + span_pct * norm + pressure * 25.0).clamp(0.0, 100.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShiftCommand {
    Easier,
    Harder,
    RingEasier,
    RingHarder,
    CogEasier,
    CogHarder,
    ToggleRing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RangeSpec {
    pub name: String,
    /// Largest chainring first, as on a real crankset.
    pub rings: Vec<u32>,
    /// Smallest (hardest) cog first.
    pub cogs: Vec<u32>,
    /// Single-ring virtual cassette (Mixed Terrain), ratios easiest first.
    pub virtual_ratios: Option<Vec<f32>>,
}

impl RangeSpec {
    pub fn is_virtual(&self) -> bool {
        self.virtual_ratios.is_some()
    }

    pub fn description(&self) -> String {
        match &self.virtual_ratios {
            Some(ratios) => format!("1×{} virtual", ratios.len()),
            None => format!(
                "{}×{}, {}-{}",
                self.rings.len(),
                self.cogs.len(),
                self.cogs.first().copied().unwrap_or(0),
                self.cogs.last().copied().unwrap_or(0)
            ),
        }
    }

    fn positions(&self) -> Vec<(usize, usize)> {
        if let Some(ratios) = &self.virtual_ratios {
            return (0..ratios.len()).map(|index| (0, index)).collect();
        }
        let mut positions = Vec::with_capacity(self.rings.len() * self.cogs.len());
        for ring in 0..self.rings.len() {
            for cog in 0..self.cogs.len() {
                positions.push((ring, cog));
            }
        }
        positions
    }

    fn ratio_at(&self, ring: usize, cog: usize) -> f32 {
        if let Some(ratios) = &self.virtual_ratios {
            return ratios.get(cog).copied().unwrap_or(1.0);
        }
        let ring = self.rings.get(ring).copied().unwrap_or(1) as f32;
        let cog = self.cogs.get(cog).copied().unwrap_or(1) as f32;
        ring / cog
    }
}

pub fn ranges(custom_rings: &[u32], custom_cogs: &[u32]) -> Vec<RangeSpec> {
    let mut out = vec![
        RangeSpec {
            name: RANGE_ROAD_SHIMANO_COMPACT.to_string(),
            rings: vec![50, 34],
            cogs: vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_ROAD_SHIMANO_RACE.to_string(),
            rings: vec![52, 36],
            cogs: vec![11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 27, 30],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_ROAD_SRAM_CLIMB.to_string(),
            rings: vec![46, 33],
            cogs: vec![10, 11, 12, 13, 15, 17, 19, 21, 24, 28, 32, 36],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_GRAVEL_GRX.to_string(),
            rings: vec![48, 31],
            cogs: vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32, 36],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_MTB_SHIMANO_1X12.to_string(),
            rings: vec![32],
            cogs: vec![10, 12, 14, 16, 18, 21, 24, 28, 33, 39, 45, 51],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_MTB_SRAM_EAGLE.to_string(),
            rings: vec![32],
            cogs: vec![10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 52],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_MIXED.to_string(),
            rings: Vec::new(),
            cogs: Vec::new(),
            virtual_ratios: Some(
                (0..24)
                    .map(|index| 0.750 + (2.800 - 0.750) * index as f32 / 23.0)
                    .collect(),
            ),
        },
        RangeSpec {
            name: RANGE_FLAT.to_string(),
            rings: vec![53, 39],
            cogs: vec![10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_ALL_ROUND.to_string(),
            rings: vec![48, 35],
            cogs: vec![10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 33],
            virtual_ratios: None,
        },
        RangeSpec {
            name: RANGE_CLIMB.to_string(),
            rings: vec![43, 30],
            cogs: vec![10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 33, 36],
            virtual_ratios: None,
        },
    ];
    if !custom_rings.is_empty()
        && !custom_cogs.is_empty()
        && custom_rings
            .iter()
            .chain(custom_cogs)
            .all(|teeth| (1..=99).contains(teeth))
    {
        let mut rings = custom_rings.to_vec();
        rings.sort_unstable_by(|a, b| b.cmp(a));
        let mut cogs = custom_cogs.to_vec();
        cogs.sort_unstable();
        out.push(RangeSpec {
            name: RANGE_CUSTOM.to_string(),
            rings,
            cogs,
            virtual_ratios: None,
        });
    }
    out
}

#[derive(Clone, Debug)]
pub struct Drivetrain {
    range: RangeSpec,
    ring: usize,
    cog: usize,
    seq: usize,
    trim: f32,
}

impl Drivetrain {
    pub fn new(range: RangeSpec, trim: f32) -> Self {
        let mut drivetrain = Self {
            ring: 0,
            cog: 0,
            seq: 0,
            trim: trim.clamp(0.3, 2.0),
            range,
        };
        if drivetrain.range.is_virtual() {
            drivetrain.cog = drivetrain.positions().len() / 2;
        } else {
            drivetrain.ring = 0;
            drivetrain.cog = drivetrain.range.cogs.len() / 2;
        }
        drivetrain.sync_seq();
        drivetrain
    }

    pub fn range_name(&self) -> &str {
        &self.range.name
    }

    pub fn range(&self) -> &RangeSpec {
        &self.range
    }

    pub fn set_range(&mut self, range: RangeSpec) {
        let fraction = if self.count() > 1 {
            self.seq as f32 / (self.count() - 1) as f32
        } else {
            0.0
        };
        self.range = range;
        self.ring = 0;
        self.cog = 0;
        self.seq = 0;
        if self.range.is_virtual() {
            self.cog = self
                .range
                .virtual_ratios
                .as_ref()
                .map(|r| r.len())
                .unwrap_or(1)
                / 2;
        } else {
            self.cog = self.range.cogs.len() / 2;
        }
        self.sync_seq();
        if self.count() > 1 {
            self.seq =
                ((fraction * (self.count() - 1) as f32).round() as usize).min(self.count() - 1);
            self.set_from_seq();
        }
    }

    fn positions(&self) -> Vec<(usize, usize)> {
        self.range.positions()
    }

    fn ratio_at(&self, ring: usize, cog: usize) -> f32 {
        self.range.ratio_at(ring, cog)
    }

    fn sync_seq(&mut self) {
        let positions = self.sorted_positions();
        if let Some(index) = positions
            .iter()
            .position(|(ring, cog)| *ring == self.ring && *cog == self.cog)
        {
            self.seq = index;
        } else {
            self.seq = self.seq.min(positions.len().saturating_sub(1));
        }
    }

    fn set_from_seq(&mut self) {
        if let Some((ring, cog)) = self.sorted_positions().get(self.seq).copied() {
            self.ring = ring;
            self.cog = cog;
        }
    }

    fn sorted_positions(&self) -> Vec<(usize, usize)> {
        let mut positions = self.positions();
        positions.sort_by(|a, b| self.ratio_at(a.0, a.1).total_cmp(&self.ratio_at(b.0, b.1)));
        positions
    }

    pub fn shift_sequential(&mut self, harder: bool) -> bool {
        let positions = self.sorted_positions();
        if positions.is_empty() {
            return false;
        }
        let next = if harder {
            (self.seq + 1).min(positions.len() - 1)
        } else {
            self.seq.saturating_sub(1)
        };
        if next == self.seq {
            return false;
        }
        self.seq = next;
        let (ring, cog) = positions[next];
        self.ring = ring;
        self.cog = cog;
        true
    }

    pub fn shift_cog(&mut self, harder: bool) -> bool {
        if self.range.is_virtual() {
            return self.shift_sequential(harder);
        }
        let next = if harder {
            self.cog.saturating_sub(1)
        } else {
            (self.cog + 1).min(self.range.cogs.len().saturating_sub(1))
        };
        if next == self.cog {
            return false;
        }
        self.cog = next;
        self.sync_seq();
        true
    }

    pub fn shift_ring(&mut self, harder: bool) -> bool {
        if self.range.is_virtual() || self.range.rings.len() < 2 {
            return false;
        }
        let next = if harder {
            self.ring.saturating_sub(1)
        } else {
            (self.ring + 1).min(self.range.rings.len() - 1)
        };
        if next == self.ring {
            return false;
        }
        self.ring = next;
        self.sync_seq();
        true
    }

    pub fn toggle_ring(&mut self) -> bool {
        if self.range.is_virtual() || self.range.rings.len() < 2 {
            return false;
        }
        self.ring = (self.ring + 1) % self.range.rings.len();
        self.sync_seq();
        true
    }

    pub fn apply(&mut self, command: ShiftCommand) -> bool {
        match command {
            ShiftCommand::Easier => self.shift_sequential(false),
            ShiftCommand::Harder => self.shift_sequential(true),
            ShiftCommand::RingEasier => self.shift_ring(false),
            ShiftCommand::RingHarder => self.shift_ring(true),
            ShiftCommand::CogEasier => self.shift_cog(false),
            ShiftCommand::CogHarder => self.shift_cog(true),
            ShiftCommand::ToggleRing => self.toggle_ring(),
        }
    }

    pub fn trim(&self) -> f32 {
        self.trim
    }

    pub fn set_trim(&mut self, trim: f32) {
        self.trim = trim.clamp(0.3, 2.0);
    }

    pub fn ratio_raw(&self) -> f32 {
        self.ratio_at(self.ring, self.cog)
    }

    pub fn ratio(&self) -> f32 {
        (self.ratio_raw() * self.trim).clamp(RATIO_MIN, RATIO_MAX)
    }

    /// Easiest and hardest raw ratios in the current range, before trim.
    pub fn ratio_bounds(&self) -> (f32, f32) {
        let mut min = f32::INFINITY;
        let mut max = 0.0_f32;
        for (ring, cog) in self.positions() {
            let ratio = self.ratio_at(ring, cog);
            min = min.min(ratio);
            max = max.max(ratio);
        }
        if !min.is_finite() || max <= 0.0 {
            (RATIO_MIN, RATIO_MAX)
        } else {
            (min, max)
        }
    }

    pub fn ratio_x10000(&self) -> u32 {
        (self.ratio() * 10_000.0).round().max(1.0) as u32
    }

    pub fn index(&self) -> usize {
        self.seq
    }

    pub fn count(&self) -> usize {
        self.positions().len()
    }

    pub fn label(&self) -> String {
        match &self.range.virtual_ratios {
            Some(_) => format!("Gear {}", self.seq + 1),
            None => format!(
                "{} × {}",
                self.range.rings[self.ring], self.range.cogs[self.cog]
            ),
        }
    }

    pub fn front_label(&self) -> Option<String> {
        if self.range.is_virtual() {
            None
        } else {
            Some(format!("{}T", self.range.rings[self.ring]))
        }
    }

    pub fn cog_label(&self) -> Option<String> {
        if self.range.is_virtual() {
            None
        } else {
            Some(format!("{}T", self.range.cogs[self.cog]))
        }
    }

    pub fn is_virtual(&self) -> bool {
        self.range.is_virtual()
    }

    /// 1-based front chainring number (1 = smallest/easiest, N = largest/hardest).
    pub fn front_gear_number(&self) -> Option<usize> {
        if self.range.is_virtual() {
            None
        } else {
            Some(self.range.rings.len().saturating_sub(self.ring))
        }
    }

    pub fn front_gear_count(&self) -> Option<usize> {
        if self.range.is_virtual() {
            None
        } else {
            Some(self.range.rings.len())
        }
    }

    /// 1-based rear cog number (1 = largest/easiest, M = smallest/hardest).
    pub fn rear_gear_number(&self) -> Option<usize> {
        if self.range.is_virtual() {
            None
        } else {
            Some(self.range.cogs.len().saturating_sub(self.cog))
        }
    }

    pub fn rear_gear_count(&self) -> Option<usize> {
        if self.range.is_virtual() {
            None
        } else {
            Some(self.range.cogs.len())
        }
    }

    pub fn rings(&self) -> &[u32] {
        &self.range.rings
    }

    pub fn cogs(&self) -> &[u32] {
        &self.range.cogs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> RangeSpec {
        ranges(&[50, 34], &[11, 30])
            .into_iter()
            .find(|range| range.name == RANGE_FLAT)
            .unwrap()
    }

    fn by_name<'a>(sets: &'a [RangeSpec], name: &str) -> &'a RangeSpec {
        sets.iter().find(|set| set.name == name).unwrap()
    }

    #[test]
    fn ranges_match_zwift_and_real_groupset_specs() {
        let sets = ranges(&[46, 30], &[11, 32]);
        let names: Vec<_> = sets.iter().map(|set| set.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                RANGE_ROAD_SHIMANO_COMPACT,
                RANGE_ROAD_SHIMANO_RACE,
                RANGE_ROAD_SRAM_CLIMB,
                RANGE_GRAVEL_GRX,
                RANGE_MTB_SHIMANO_1X12,
                RANGE_MTB_SRAM_EAGLE,
                RANGE_MIXED,
                RANGE_FLAT,
                RANGE_ALL_ROUND,
                RANGE_CLIMB,
                RANGE_CUSTOM
            ]
        );
        let mixed = by_name(&sets, RANGE_MIXED);
        assert_eq!(mixed.virtual_ratios.as_ref().unwrap().len(), 24);
        assert!((mixed.virtual_ratios.as_ref().unwrap()[0] - 0.750).abs() < 1e-6);
        assert!((mixed.virtual_ratios.as_ref().unwrap()[23] - 2.800).abs() < 1e-3);

        let flat = by_name(&sets, RANGE_FLAT);
        assert_eq!(flat.rings, vec![53, 39]);
        assert_eq!(flat.cogs.first(), Some(&10));
        assert_eq!(flat.cogs.last(), Some(&28));

        let all_round = by_name(&sets, RANGE_ALL_ROUND);
        assert_eq!(all_round.rings, vec![48, 35]);
        assert_eq!(all_round.cogs.first(), Some(&10));
        assert_eq!(all_round.cogs.last(), Some(&33));

        let climb = by_name(&sets, RANGE_CLIMB);
        assert_eq!(climb.rings, vec![43, 30]);
        assert_eq!(climb.cogs.first(), Some(&10));
        assert_eq!(climb.cogs.last(), Some(&36));

        let road_compact = by_name(&sets, RANGE_ROAD_SHIMANO_COMPACT);
        assert_eq!(road_compact.rings, vec![50, 34]);
        assert_eq!(
            road_compact.cogs,
            vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34]
        );

        let road_race = by_name(&sets, RANGE_ROAD_SHIMANO_RACE);
        assert_eq!(road_race.rings, vec![52, 36]);
        assert_eq!(
            road_race.cogs,
            vec![11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 27, 30]
        );

        let sram_road = by_name(&sets, RANGE_ROAD_SRAM_CLIMB);
        assert_eq!(sram_road.rings, vec![46, 33]);
        assert_eq!(
            sram_road.cogs,
            vec![10, 11, 12, 13, 15, 17, 19, 21, 24, 28, 32, 36]
        );

        let grx = by_name(&sets, RANGE_GRAVEL_GRX);
        assert_eq!(grx.rings, vec![48, 31]);
        assert_eq!(
            grx.cogs,
            vec![11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32, 36]
        );

        let xt = by_name(&sets, RANGE_MTB_SHIMANO_1X12);
        assert_eq!(xt.rings, vec![32]);
        assert_eq!(
            xt.cogs,
            vec![10, 12, 14, 16, 18, 21, 24, 28, 33, 39, 45, 51]
        );

        let eagle = by_name(&sets, RANGE_MTB_SRAM_EAGLE);
        assert_eq!(eagle.rings, vec![32]);
        assert_eq!(
            eagle.cogs,
            vec![10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 52]
        );
    }

    #[test]
    fn sequential_shifts_through_sorted_ratios() {
        let mut drivetrain = Drivetrain::new(flat(), 1.0);
        let start = drivetrain.ratio_raw();
        assert!(drivetrain.shift_sequential(true));
        assert!(drivetrain.ratio_raw() > start);
        assert!(drivetrain.shift_sequential(false));
        assert!((drivetrain.ratio_raw() - start).abs() < 1e-6);
    }

    #[test]
    fn sequential_can_swap_chainrings() {
        let mut drivetrain = Drivetrain::new(flat(), 1.0);
        let mut ratios = Vec::new();
        for _ in 0..drivetrain.count() - 1 {
            ratios.push(drivetrain.ratio_raw());
            drivetrain.shift_sequential(true);
        }
        ratios.push(drivetrain.ratio_raw());
        assert!(ratios.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn cassette_and_ring_steps() {
        let mut drivetrain = Drivetrain::new(flat(), 1.0);
        let start = drivetrain.ratio_raw();
        assert!(drivetrain.shift_cog(true));
        assert!(drivetrain.ratio_raw() > start);
        assert!(drivetrain.shift_cog(false));
        assert!((drivetrain.ratio_raw() - start).abs() < 1e-6);
        assert!(drivetrain.shift_ring(false));
        assert!(drivetrain.ratio_raw() < start);
        assert!(drivetrain.toggle_ring());
        assert!((drivetrain.ratio_raw() - start).abs() < 1e-6);
    }

    #[test]
    fn virtual_range_has_no_rings() {
        let sets = ranges(&[50], &[11]);
        let mixed = by_name(&sets, RANGE_MIXED).clone();
        let mut drivetrain = Drivetrain::new(mixed, 1.0);
        assert!(!drivetrain.shift_ring(false));
        assert!(drivetrain.shift_cog(true));
        assert!(drivetrain.shift_sequential(true));
        assert_eq!(drivetrain.front_label(), None);
        assert_eq!(drivetrain.front_gear_number(), None);
        assert_eq!(drivetrain.rear_gear_number(), None);
    }

    #[test]
    fn single_ring_mtb_steps_rear_cogs_only() {
        let sets = ranges(&[50, 34], &[11, 30]);
        let xt = by_name(&sets, RANGE_MTB_SHIMANO_1X12).clone();
        let mut drivetrain = Drivetrain::new(xt, 1.0);
        assert!(!drivetrain.is_virtual());
        assert_eq!(drivetrain.front_gear_count(), Some(1));
        assert_eq!(drivetrain.rear_gear_count(), Some(12));
        assert!(!drivetrain.shift_ring(true));
        assert!(!drivetrain.shift_ring(false));
        assert!(!drivetrain.toggle_ring());

        while drivetrain.shift_cog(false) {}
        assert_eq!(drivetrain.rear_gear_number(), Some(1));
        assert_eq!(drivetrain.cog_label().as_deref(), Some("51T"));

        while drivetrain.shift_cog(true) {}
        assert_eq!(drivetrain.rear_gear_number(), Some(12));
        assert_eq!(drivetrain.cog_label().as_deref(), Some("10T"));
        let (min, max) = drivetrain.ratio_bounds();
        assert!((min - 32.0 / 51.0).abs() < 1e-5);
        assert!((max - 32.0 / 10.0).abs() < 1e-5);
    }

    #[test]
    fn front_and_rear_gear_numbers_match_2x_drivetrain() {
        let all_round = ranges(&[50, 34], &[11, 30])
            .into_iter()
            .find(|range| range.name == RANGE_ALL_ROUND)
            .unwrap();
        let mut drivetrain = Drivetrain::new(all_round, 1.0);
        assert!(!drivetrain.is_virtual());
        assert_eq!(drivetrain.front_gear_count(), Some(2));
        assert_eq!(drivetrain.rear_gear_count(), Some(12));

        // Walk to easiest front (small ring) and easiest rear (largest cog)
        while drivetrain.shift_ring(false) {}
        while drivetrain.shift_cog(false) {}
        assert_eq!(drivetrain.front_gear_number(), Some(1));
        assert_eq!(drivetrain.front_label().as_deref(), Some("35T"));
        assert_eq!(drivetrain.rear_gear_number(), Some(1));
        assert_eq!(drivetrain.cog_label().as_deref(), Some("33T"));

        // Shift rear harder by 1 -> rear 2
        assert!(drivetrain.shift_cog(true));
        assert_eq!(drivetrain.rear_gear_number(), Some(2));

        // Shift front harder by 1 -> front 2 (big ring)
        assert!(drivetrain.shift_ring(true));
        assert_eq!(drivetrain.front_gear_number(), Some(2));
        assert_eq!(drivetrain.front_label().as_deref(), Some("48T"));

        // Walk rear to hardest (smallest cog) -> rear 12
        while drivetrain.shift_cog(true) {}
        assert_eq!(drivetrain.rear_gear_number(), Some(12));
        assert_eq!(drivetrain.cog_label().as_deref(), Some("10T"));
    }

    #[test]
    fn range_swap_keeps_position() {
        let mut drivetrain = Drivetrain::new(flat(), 1.0);
        for _ in 0..10 {
            drivetrain.shift_sequential(true);
        }
        let before = drivetrain.index();
        drivetrain.set_range(
            ranges(&[50], &[11])
                .into_iter()
                .find(|range| range.name == RANGE_CLIMB)
                .unwrap(),
        );
        assert!(drivetrain.index() > 0);
        assert!(drivetrain.index() < drivetrain.count());
        assert_ne!(before, 0);
    }

    #[test]
    fn ratio_encoding_and_trim() {
        let mut drivetrain = Drivetrain::new(flat(), 1.0);
        drivetrain.set_trim(1.1);
        assert_eq!(
            drivetrain.ratio_x10000(),
            (drivetrain.ratio_raw() * 1.1 * 10_000.0).round() as u32
        );
        drivetrain.set_trim(1.0);
        assert_eq!(
            drivetrain.ratio_x10000(),
            (drivetrain.ratio_raw() * 10_000.0).round() as u32
        );
    }

    #[test]
    fn ratio_bounds_cover_the_whole_range() {
        let sets = ranges(&[53, 39], &[10, 11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 28]);
        let flat = Drivetrain::new(by_name(&sets, RANGE_FLAT).clone(), 1.0);
        let (min, max) = flat.ratio_bounds();
        assert!((min - 39.0 / 28.0).abs() < 1e-5);
        assert!((max - 53.0 / 10.0).abs() < 1e-5);
        assert!(flat.ratio() >= min && flat.ratio() <= max);

        let mixed = Drivetrain::new(by_name(&sets, RANGE_MIXED).clone(), 1.0);
        let (min, max) = mixed.ratio_bounds();
        assert!((min - 0.75).abs() < 1e-4);
        assert!((max - 2.80).abs() < 1e-3);
    }

    #[test]
    fn range_swap_sequence_matches_sorted_positions() {
        let drivetrain = {
            let mut value = Drivetrain::new(flat(), 1.0);
            for _ in 0..10 {
                value.shift_sequential(true);
            }
            value.set_range(
                ranges(&[50], &[11])
                    .into_iter()
                    .find(|range| range.name == RANGE_CLIMB)
                    .unwrap(),
            );
            value
        };
        assert_eq!(
            drivetrain.sorted_positions()[drivetrain.index()],
            (drivetrain.ring, drivetrain.cog)
        );
    }

    #[test]
    fn ftms_mapping_uses_the_detected_range() {
        let bounds = (39.0 / 28.0, 53.0 / 10.0);
        let base = 8.0;
        let span = 72.0;
        assert!((ftms_resistance_percent(bounds.0, bounds, base, span, 0.0) - 8.0).abs() < 1e-4);
        assert!((ftms_resistance_percent(bounds.1, bounds, base, span, 0.0) - 80.0).abs() < 1e-4);
        let mid = (bounds.0 + bounds.1) / 2.0;
        assert!((ftms_resistance_percent(mid, bounds, base, span, 0.0) - 44.0).abs() < 1e-3);
        assert_eq!(
            ftms_resistance_percent(bounds.1, bounds, base, span, 1.0),
            100.0
        );
        assert_eq!(ftms_resistance_percent(0.1, bounds, base, span, 0.0), 8.0);
    }
}
