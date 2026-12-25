//! A level that moves: never in a step, always along a curve, and planned ahead where the
//! music's own beat says when.

use std::collections::VecDeque;

/// One move, in samples of the player's clock.
#[derive(Debug, Clone, Copy)]
struct Move {
    start: u64,
    length: u64,
    from: f32,
    to: f32,
}

/// Its moves so far and to come, in order. Before the first, it stands where that starts.
#[derive(Debug, Clone)]
pub struct Line {
    moves: VecDeque<Move>,
    /// Up from nothing and down to nothing go by equal power, which is what sounds even;
    /// between two levels, and always for a line in decibels, by half a cosine.
    decibels: bool,
}

impl Line {
    pub fn at(level: f32) -> Line {
        Line { moves: VecDeque::from([Move { start: 0, length: 0, from: level, to: level }]), decibels: false }
    }

    /// The same for a level in decibels, where 0 is no change and not silence.
    pub fn decibels(level: f32) -> Line {
        Line { decibels: true, ..Line::at(level) }
    }

    pub fn value(&self, now: u64) -> f32 {
        let step = self.moves.iter().rev().find(|step| step.start <= now).unwrap_or(&self.moves[0]);
        if now >= step.start + step.length {
            return step.to;
        }
        let along = (now.saturating_sub(step.start)) as f32 / step.length as f32;
        let quarter = along * std::f32::consts::FRAC_PI_2;
        match (self.decibels, step.from == 0.0, step.to == 0.0) {
            (false, true, _) => step.to * quarter.sin(),
            (false, _, true) => step.from * quarter.cos(),
            _ => step.from + (step.to - step.from) * (0.5 - 0.5 * (along * std::f32::consts::PI).cos()),
        }
    }

    /// From `start` on, go to `to`. What was planned for later than that no longer is.
    pub fn go(&mut self, start: u64, length: u64, to: f32) {
        let from = self.value(start);
        self.forget_after(start);
        self.moves.push_back(Move { start, length, from, to });
    }

    /// Stand at `level` from `start` on. Only for a layer that is silent then.
    pub fn jump(&mut self, start: u64, level: f32) {
        self.forget_after(start);
        self.moves.push_back(Move { start, length: 0, from: level, to: level });
    }

    /// Nothing planned from `start` on is to happen.
    pub fn forget_after(&mut self, start: u64) {
        while self.moves.len() > 1 && self.moves.back().is_some_and(|step| step.start >= start) {
            self.moves.pop_back();
        }
    }

    /// It is at nothing, and stays there.
    pub fn is_over(&self, now: u64) -> bool {
        self.moves.back().is_some_and(|step| step.to == 0.0 && now >= step.start + step.length)
    }

    /// Drop the moves that are behind `now`.
    pub fn tidy(&mut self, now: u64) {
        while self.moves.len() > 1 && self.moves[1].start <= now {
            self.moves.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_never_steps_even_when_it_is_turned_round_half_way() {
        let mut line = Line::at(1.0);
        line.go(100, 1000, 0.0);
        line.go(600, 1000, 1.0);
        let mut before = line.value(0);
        for now in 0..2000 {
            let level = line.value(now);
            assert!((level - before).abs() < 0.004, "{before} to {level} at {now}");
            before = level;
        }
        assert_eq!(line.value(1600), 1.0);
        line.tidy(1700);
        assert_eq!((line.moves.len(), line.value(1700)), (1, 1.0));
    }

    #[test]
    fn what_is_planned_can_be_taken_back() {
        let mut line = Line::at(1.0);
        line.go(500, 100, 0.0);
        assert!(!line.is_over(550) && line.is_over(600));
        line.forget_after(400);
        assert_eq!(line.value(1000), 1.0);
        assert!(!line.is_over(1000));
    }

    #[test]
    fn in_decibels_nothing_is_no_change_and_is_come_back_to_evenly() {
        let mut line = Line::decibels(-10.0);
        line.go(0, 100, 0.0);
        assert!((line.value(50) + 5.0).abs() < 0.01);
    }
}
