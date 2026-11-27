//! Merge the two Zwift Ride halves into one logical input and derive edges.
//!
//! The left half normally tunnels the right half's buttons, but depending on
//! firmware and setup either half can be the only one delivering events, so
//! the app connects to both and merges before edge detection.

use std::time::{Duration, Instant};

use crate::ble::RideSide;
use crate::protocol::ride::{BTN_KNOWN, RideButton, RideInput};

/// A repeated shift from the other link within this window is a duplicate.
pub const DUPLICATE_GUARD: Duration = Duration::from_millis(120);
/// Both shifters within this window mean a SRAM-style front shift.
pub const SRAM_CHORD_WINDOW: Duration = Duration::from_millis(45);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MergedInput {
    pub pressed: u32,
    pub levers: [i32; 4],
}

impl MergedInput {
    pub fn buttons(&self) -> Vec<RideButton> {
        RideButton::ALL
            .into_iter()
            .filter(|button| self.pressed & button.mask() != 0)
            .collect()
    }
}

pub fn merge(left: Option<RideInput>, right: Option<RideInput>) -> MergedInput {
    let mut merged = MergedInput::default();
    for input in [left, right].into_iter().flatten() {
        merged.pressed |= input.pressed & BTN_KNOWN;
        for (slot, value) in merged.levers.iter_mut().zip(input.levers) {
            if value.abs() > slot.abs() {
                *slot = value;
            }
        }
    }
    merged
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonEdge {
    pub button: RideButton,
    pub pressed: bool,
    /// Half that last reported the button as down.
    pub side: Option<RideSide>,
}

#[derive(Debug, Clone, Default)]
pub struct ButtonTracker {
    prev: u32,
    last_side: [Option<RideSide>; 16],
}

impl ButtonTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update(
        &mut self,
        merged: &MergedInput,
        left: Option<RideInput>,
        right: Option<RideInput>,
    ) -> Vec<ButtonEdge> {
        for (side, input) in [(RideSide::Left, left), (RideSide::Right, right)] {
            if let Some(input) = input {
                for button in input.buttons() {
                    self.last_side[button.index()] = Some(side);
                }
            }
        }

        let mut edges = Vec::new();
        for button in RideButton::ALL {
            let mask = button.mask();
            let was = self.prev & mask != 0;
            let now = merged.pressed & mask != 0;
            if was != now {
                edges.push(ButtonEdge {
                    button,
                    pressed: now,
                    side: if now {
                        self.last_side[button.index()]
                    } else {
                        None
                    },
                });
            }
        }
        self.prev = merged.pressed;
        edges
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// Suppresses the same shift command arriving twice inside the guard window.
#[derive(Debug, Clone, Default)]
pub struct ShiftGuard {
    last: Option<(u8, Instant)>,
}

impl ShiftGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns true when `key` has not already been executed within [`DUPLICATE_GUARD`].
    pub fn allow_key(&mut self, key: u8, now: Instant) -> bool {
        if let Some((last, at)) = self.last {
            if last == key && now.duration_since(at) < DUPLICATE_GUARD {
                return false;
            }
        }
        self.last = Some((key, now));
        true
    }

    /// `harder = true` for up-shifts. Returns true when the shift is fresh.
    pub fn allow(&mut self, harder: bool, now: Instant) -> bool {
        self.allow_key(u8::from(harder), now)
    }

    pub fn clear(&mut self) {
        self.last = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordAction {
    Pending,
    ToggleRing,
    /// The previous press fell outside the chord window and must shift before
    /// the newly queued press is considered.
    Single(bool),
}

#[derive(Debug, Clone, Copy)]
struct ChordPress {
    left: bool,
    at: Instant,
}

/// Detects the SRAM-style "press both shifters" front shift while deferring a
/// single cassette shift by [`SRAM_CHORD_WINDOW`].
#[derive(Debug, Clone, Default)]
pub struct SramChord {
    pending: Option<ChordPress>,
}

impl SramChord {
    pub fn press(&mut self, left: bool, now: Instant) -> ChordAction {
        if let Some(pending) = self.pending {
            let elapsed = now.duration_since(pending.at);
            if pending.left != left && elapsed <= SRAM_CHORD_WINDOW {
                self.pending = None;
                return ChordAction::ToggleRing;
            }
            if elapsed >= SRAM_CHORD_WINDOW {
                // The tick loop may not have consumed the first press yet. Emit
                // it now and queue this press so a second single is not lost.
                self.pending = Some(ChordPress { left, at: now });
                return ChordAction::Single(pending.left);
            }
        }
        self.pending = Some(ChordPress { left, at: now });
        ChordAction::Pending
    }

    pub fn due(&self, now: Instant) -> bool {
        self.pending
            .map(|pending| now.duration_since(pending.at) >= SRAM_CHORD_WINDOW)
            .unwrap_or(false)
    }

    /// Consume the deferred single shift.
    pub fn take(&mut self) -> Option<bool> {
        self.pending.take().map(|pending| pending.left)
    }

    pub fn clear(&mut self) {
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::ride::{BTN_KNOWN, RideButton, RideInput};

    fn input(pressed: u32, levers: [i32; 4]) -> RideInput {
        RideInput {
            raw_map: !pressed,
            pressed: pressed & BTN_KNOWN,
            levers,
        }
    }

    #[test]
    fn duplicate_presses_merge_to_one_bit() {
        let merged = merge(
            Some(input(RideButton::ShiftUpR.mask(), [0; 4])),
            Some(input(RideButton::ShiftUpR.mask(), [0; 4])),
        );
        assert_eq!(merged.pressed, RideButton::ShiftUpR.mask());
        assert_eq!(merged.buttons(), vec![RideButton::ShiftUpR]);
    }

    #[test]
    fn held_on_one_half_stays_pressed() {
        let left_holds = merge(
            Some(input(RideButton::ShiftUpL.mask(), [0; 4])),
            Some(input(0, [0; 4])),
        );
        assert_ne!(left_holds.pressed & RideButton::ShiftUpL.mask(), 0);
        let right_holds = merge(
            Some(input(0, [0; 4])),
            Some(input(RideButton::ShiftUpL.mask(), [0; 4])),
        );
        assert_ne!(right_holds.pressed & RideButton::ShiftUpL.mask(), 0);
    }

    #[test]
    fn right_half_alone_works() {
        let merged = merge(
            None,
            Some(input(
                RideButton::ShiftUpR.mask() | RideButton::ShiftDownR.mask(),
                [0; 4],
            )),
        );
        assert_ne!(merged.pressed & RideButton::ShiftUpR.mask(), 0);
        assert_ne!(merged.pressed & RideButton::ShiftDownR.mask(), 0);
    }

    #[test]
    fn levers_take_largest_deflection() {
        let merged = merge(
            Some(input(0, [20, 0, 0, 0])),
            Some(input(0, [-70, 55, 0, 0])),
        );
        assert_eq!(merged.levers, [-70, 55, 0, 0]);
    }

    #[test]
    fn edges_are_derived_from_merged_state_only_once() {
        let left = input(RideButton::ShiftUpR.mask(), [0; 4]);
        let right = input(RideButton::ShiftUpR.mask(), [0; 4]);
        let merged = merge(Some(left), Some(right));
        let mut tracker = ButtonTracker::new();
        let edges = tracker.update(&merged, Some(left), Some(right));
        assert_eq!(
            edges,
            vec![ButtonEdge {
                button: RideButton::ShiftUpR,
                pressed: true,
                side: Some(RideSide::Right),
            }]
        );
        assert!(tracker.update(&merged, Some(left), Some(right)).is_empty());
        let released = merge(Some(input(0, [0; 4])), Some(input(0, [0; 4])));
        let edges = tracker.update(&released, Some(input(0, [0; 4])), Some(input(0, [0; 4])));
        assert_eq!(edges.len(), 1);
        assert!(!edges[0].pressed);
        assert_eq!(edges[0].side, None);
    }

    #[test]
    fn tracker_attributes_the_half_that_reported_the_button() {
        let left = input(RideButton::Z.mask(), [0; 4]);
        let right = input(0, [0; 4]);
        let merged = merge(Some(left), Some(right));
        let mut tracker = ButtonTracker::new();
        let edges = tracker.update(&merged, Some(left), Some(right));
        assert_eq!(edges[0].side, Some(RideSide::Left));
    }

    #[test]
    fn duplicate_tunneled_shift_is_guarded() {
        let now = Instant::now();
        let mut guard = ShiftGuard::new();
        assert!(guard.allow(true, now));
        assert!(!guard.allow(true, now + Duration::from_millis(10)));
        assert!(guard.allow(false, now + Duration::from_millis(20)));
        assert!(guard.allow(true, now + Duration::from_millis(200)));
    }

    #[test]
    fn sram_chord_cancels_single_shift() {
        let now = Instant::now();
        let mut chord = SramChord::default();
        assert_eq!(chord.press(true, now), ChordAction::Pending);
        assert_eq!(
            chord.press(false, now + Duration::from_millis(20)),
            ChordAction::ToggleRing
        );
        assert!(!chord.due(now + Duration::from_millis(100)));
        assert_eq!(chord.take(), None);
    }

    #[test]
    fn sram_single_shift_fires_after_window() {
        let now = Instant::now();
        let mut chord = SramChord::default();
        assert_eq!(chord.press(false, now), ChordAction::Pending);
        assert!(!chord.due(now + Duration::from_millis(10)));
        assert!(chord.due(now + Duration::from_millis(50)));
        assert_eq!(chord.take(), Some(false));
    }

    #[test]
    fn sram_second_single_after_window_keeps_the_first_shift() {
        let now = Instant::now();
        let mut chord = SramChord::default();
        assert_eq!(chord.press(true, now), ChordAction::Pending);
        assert_eq!(
            chord.press(false, now + Duration::from_millis(50)),
            ChordAction::Single(true)
        );
        assert!(chord.due(now + Duration::from_millis(100)));
        assert_eq!(chord.take(), Some(false));
    }
}
