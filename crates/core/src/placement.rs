//! Finding room for more standing passengers.
//!
//! New spots go only on the straight line between two existing standing spots
//! on the same floor, so they stay inside the area the bus's author used.

use crate::cabin::PassPos;

/// Spots further apart than this are not joined: something may be between them.
const MAX_GAP: f64 = 1.2;
/// Floors closer than this in height count as the same floor.
const SAME_FLOOR: f64 = 0.05;
/// A new spot keeps at least this distance from a seated passenger, seen from above.
const SEAT_CLEARANCE: f64 = 0.3;
/// Limits for the spacing read from the bus, in metres.
const SPACING_RANGE: (f64, f64) = (0.25, 0.5);

fn distance(a: &PassPos, b: &PassPos) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn same_floor(a: &PassPos, b: &PassPos) -> bool {
    (a.z - b.z).abs() <= SAME_FLOOR
}

/// How close this bus's author lets standing passengers be: the tenth
/// percentile of each spot's distance to its nearest neighbour.
pub fn spacing(standing: &[PassPos]) -> Option<f64> {
    let mut nearest: Vec<f64> = standing
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            standing
                .iter()
                .enumerate()
                .filter(|&(j, b)| i != j && same_floor(a, b))
                .map(|(_, b)| distance(a, b))
                // Two spots in one place say nothing about spacing.
                .filter(|d| *d > 0.01)
                .min_by(f64::total_cmp)
        })
        .collect();
    nearest.sort_by(f64::total_cmp);
    let value = *nearest.get(nearest.len() / 10)?;
    Some(value.clamp(SPACING_RANGE.0, SPACING_RANGE.1))
}

/// All the extra standing spots that fit, emptiest gaps first. Taking the
/// first `n` of them spreads `n` passengers out.
pub fn extra_spots(all: &[PassPos]) -> Vec<PassPos> {
    let (mut standing, seated): (Vec<PassPos>, Vec<PassPos>) =
        all.iter().copied().partition(PassPos::is_standing);
    let Some(spacing) = spacing(&standing) else {
        return Vec::new();
    };

    // New spots open new lines between people, so go on until nothing fits:
    // after adding everyone there must be no room left.
    let original = standing.len();
    loop {
        let before = standing.len();
        fill(&mut standing, &seated, spacing);
        if standing.len() == before {
            return standing.split_off(original);
        }
    }
}

/// One round: appends to `standing` what fits between the spots it has now.
fn fill(standing: &mut Vec<PassPos>, seated: &[PassPos], spacing: f64) {
    let mut candidates = Vec::new();
    for (i, a) in standing.iter().enumerate() {
        for b in &standing[i + 1..] {
            let gap = distance(a, b);
            if !same_floor(a, b) || gap > MAX_GAP {
                continue;
            }
            let steps = (gap / 0.05).ceil() as usize;
            for step in 1..steps {
                let t = step as f64 / steps as f64;
                let from = if t <= 0.5 { a } else { b };
                candidates.push(PassPos {
                    x: a.x + (b.x - a.x) * t,
                    y: a.y + (b.y - a.y) * t,
                    z: from.z,
                    seat_height: 0.0,
                    rotation: from.rotation,
                    line: 0,
                });
            }
        }
    }
    candidates.retain(|c| {
        !seated
            .iter()
            .any(|s| (s.z - c.z).abs() < 1.2 && distance(s, c) < SEAT_CLEARANCE)
    });

    // Repeatedly take the candidate furthest from everyone already placed.
    let room = |c: &PassPos, people: &[PassPos]| {
        people
            .iter()
            .filter(|p| (p.z - c.z).abs() < 0.5)
            .map(|p| distance(p, c))
            .fold(f64::INFINITY, f64::min)
    };
    let mut open: Vec<(f64, PassPos)> = candidates
        .into_iter()
        .map(|c| (room(&c, standing), c))
        .collect();
    loop {
        // The tolerance covers the rounding of saved coordinates.
        open.retain(|(free, _)| *free >= spacing - 1e-4);
        let Some(&(_, best)) = open.iter().max_by(|a, b| a.0.total_cmp(&b.0)) else {
            return;
        };
        standing.push(best);
        for (free, c) in &mut open {
            if (best.z - c.z).abs() < 0.5 {
                *free = free.min(distance(&best, c));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(x: f64, y: f64) -> PassPos {
        PassPos {
            x,
            y,
            z: 1.0,
            seat_height: 0.0,
            rotation: 90.0,
            line: 0,
        }
    }

    /// Four people 0.4 m apart, then a hole, then one more.
    fn aisle() -> Vec<PassPos> {
        [0.0, 0.4, 0.8, 1.2, 2.3].map(|y| standing(0.0, y)).to_vec()
    }

    #[test]
    fn fills_only_the_gap_and_keeps_the_spacing() {
        let extra = extra_spots(&aisle());
        assert_eq!(extra.len(), 1);
        assert!(extra[0].y >= 1.6 && extra[0].y <= 1.9, "{}", extra[0].y);
        assert_eq!((extra[0].z, extra[0].rotation), (1.0, 90.0));
    }

    #[test]
    fn nothing_more_fits_after_adding_everyone() {
        let mut spots = vec![];
        for (x, y) in [(0.0, 0.0), (0.0, 0.3), (1.0, 0.0), (1.0, 1.1), (0.0, 1.1)] {
            spots.push(standing(x, y));
        }
        let extra = extra_spots(&spots);
        assert!(!extra.is_empty());
        spots.extend(extra);
        assert!(extra_spots(&spots).is_empty());
    }

    #[test]
    fn a_seat_in_the_gap_blocks_it() {
        let mut spots = aisle();
        spots.push(PassPos {
            seat_height: 0.4,
            z: 1.4,
            ..standing(0.0, 1.75)
        });
        assert!(extra_spots(&spots).is_empty());
    }

    #[test]
    fn different_floors_are_not_joined() {
        let mut spots = aisle();
        spots[4].z = 1.5;
        assert!(extra_spots(&spots).is_empty());
    }

    #[test]
    fn no_standing_spots_means_no_room() {
        assert!(extra_spots(&[]).is_empty());
    }
}
