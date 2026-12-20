//! List scheduling of remaining tasks onto parallel worker slots.

use super::RemainingTask;
use crate::TaskId;
use std::collections::HashMap;

/// Makespan of one run. `workers` of 0 is treated as 1.
///
/// Dependencies whose ids are not in `remaining` are ignored. When a cycle leaves
/// every unfinished task blocked and no task is running, the unfinished task that
/// appears first in `remaining` starts, and its still-open dependencies are ignored
/// for that start.
pub(super) fn makespan(remaining: &[RemainingTask], durations: &[f64], workers: u32) -> f64 {
    if remaining.is_empty() {
        return 0.0;
    }
    let slots = usize::try_from(workers.max(1)).unwrap_or(1);
    let mut state = Schedule::new(remaining, durations, slots);
    state.run()
}

struct Schedule<'a> {
    remaining: &'a [RemainingTask],
    durations: &'a [f64],
    index_of: HashMap<TaskId, usize>,
    started: Vec<bool>,
    finished: Vec<bool>,
    finish_at: Vec<f64>,
    slot_free: Vec<f64>,
    ignore_deps: Vec<bool>,
}

impl<'a> Schedule<'a> {
    fn new(remaining: &'a [RemainingTask], durations: &'a [f64], slots: usize) -> Self {
        let n = remaining.len();
        let index_of = remaining
            .iter()
            .enumerate()
            .map(|(index, task)| (task.id, index))
            .collect();
        Self {
            remaining,
            durations,
            index_of,
            started: vec![false; n],
            finished: vec![false; n],
            finish_at: vec![0.0; n],
            slot_free: vec![0.0; slots],
            ignore_deps: vec![false; n],
        }
    }

    fn run(&mut self) -> f64 {
        let mut time = 0.0;
        let n = self.remaining.len();
        let mut done = 0;
        while done < n {
            self.complete_finished(time);
            self.start_ready(time);
            done = self.finished_count();
            if done >= n {
                break;
            }
            if !self.any_running() {
                if !self.mark_cycle_break() {
                    break;
                }
                continue;
            }
            time = self.next_finish(time);
        }
        self.finish_at.iter().copied().fold(0.0_f64, f64::max)
    }

    fn complete_finished(&mut self, time: f64) {
        for index in 0..self.remaining.len() {
            if self.started[index] && !self.finished[index] && self.finish_at[index] <= time {
                self.finished[index] = true;
            }
        }
    }

    fn start_ready(&mut self, time: f64) {
        loop {
            let Some(slot) = self.free_slot(time) else {
                return;
            };
            let Some(index) = self.next_ready() else {
                return;
            };
            self.start(index, slot, time);
        }
    }

    fn next_ready(&self) -> Option<usize> {
        (0..self.remaining.len()).find(|&index| !self.started[index] && self.is_ready(index))
    }

    fn is_ready(&self, index: usize) -> bool {
        if self.ignore_deps[index] {
            return true;
        }
        let Some(task) = self.remaining.get(index) else {
            return true;
        };
        task.depends_on
            .iter()
            .all(|dep| match self.index_of.get(dep) {
                Some(&dep_index) => self.finished[dep_index],
                None => true,
            })
    }

    fn start(&mut self, index: usize, slot: usize, time: f64) {
        let duration = self.durations.get(index).copied().unwrap_or(0.0).max(0.0);
        self.started[index] = true;
        self.finish_at[index] = time + duration;
        if let Some(free) = self.slot_free.get_mut(slot) {
            *free = time + duration;
        }
    }

    fn free_slot(&self, time: f64) -> Option<usize> {
        self.slot_free.iter().position(|free| *free <= time)
    }

    fn any_running(&self) -> bool {
        (0..self.remaining.len()).any(|index| self.started[index] && !self.finished[index])
    }

    fn finished_count(&self) -> usize {
        self.finished.iter().filter(|done| **done).count()
    }

    fn next_finish(&self, time: f64) -> f64 {
        (0..self.remaining.len())
            .filter(|&index| self.started[index] && !self.finished[index])
            .map(|index| self.finish_at[index])
            .fold(f64::INFINITY, f64::min)
            .max(time)
    }

    fn mark_cycle_break(&mut self) -> bool {
        let Some(index) = (0..self.remaining.len()).find(|&index| !self.started[index]) else {
            return false;
        };
        self.ignore_deps[index] = true;
        true
    }
}
