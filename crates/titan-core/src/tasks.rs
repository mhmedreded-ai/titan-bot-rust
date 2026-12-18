use chrono::{Duration, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TaskError {
    #[error("time format is not valid")]
    InvalidTimeFormat,
    #[error("task title cannot be empty")]
    EmptyTitle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskItem {
    pub title: String,
    pub due: NaiveDateTime,
}

/// Parses `'+10'` (minutes from `now`), `'HH:MM'` (next occurrence), or `'YYYY-MM-DD HH:MM'`.
pub fn parse_time(input: &str, now: NaiveDateTime) -> Result<NaiveDateTime, TaskError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(TaskError::InvalidTimeFormat);
    }
    if let Some(rest) = text.strip_prefix('+') {
        let mins: f64 = rest.trim().parse().map_err(|_| TaskError::InvalidTimeFormat)?;
        if !mins.is_finite() || mins < 0.0 {
            return Err(TaskError::InvalidTimeFormat);
        }
        let millis = (mins * 60_000.0).round() as i64;
        return Ok(now + Duration::milliseconds(millis));
    }
    if text.contains('-') {
        return NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M")
            .map_err(|_| TaskError::InvalidTimeFormat);
    }
    let clock = NaiveTime::parse_from_str(text, "%H:%M")
        .map_err(|_| TaskError::InvalidTimeFormat)?;
    let due = now.date().and_time(clock);
    if due > now {
        Ok(due)
    } else {
        Ok(due + Duration::days(1))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaskList {
    pub items: Vec<TaskItem>,
}

impl TaskList {
    pub fn add(&mut self, title: &str, when: &str, now: NaiveDateTime) -> Result<TaskItem, TaskError> {
        let clean = title.trim();
        if clean.is_empty() {
            return Err(TaskError::EmptyTitle);
        }
        let due = parse_time(when, now)?;
        let item = TaskItem {
            title: clean.to_string(),
            due,
        };
        self.items.push(item.clone());
        self.items.sort_by_key(|t| t.due);
        Ok(item)
    }

    pub fn remove(&mut self, index: usize) -> Option<TaskItem> {
        if index < self.items.len() {
            Some(self.items.remove(index))
        } else {
            None
        }
    }

    pub fn pop_due(&mut self, now: NaiveDateTime) -> Vec<TaskItem> {
        let mut due = Vec::new();
        let mut remaining = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            if item.due <= now {
                due.push(item);
            } else {
                remaining.push(item);
            }
        }
        self.items = remaining;
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn sample_now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 18)
            .unwrap()
            .and_hms_opt(14, 30, 0)
            .unwrap()
    }

    #[test]
    fn test_parse_time_variants() {
        let now = sample_now();

        // +10 minutes
        assert_eq!(
            parse_time("+10", now).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 18)
                .unwrap()
                .and_hms_opt(14, 40, 0)
                .unwrap()
        );

        // HH:MM later today
        assert_eq!(
            parse_time("18:30", now).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 18)
                .unwrap()
                .and_hms_opt(18, 30, 0)
                .unwrap()
        );

        // HH:MM earlier today -> rolls over to tomorrow
        assert_eq!(
            parse_time("09:15", now).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 19)
                .unwrap()
                .and_hms_opt(9, 15, 0)
                .unwrap()
        );

        // Full date & time
        assert_eq!(
            parse_time("2026-12-20 09:00", now).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 20)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap()
        );

        assert_eq!(parse_time("invalid", now), Err(TaskError::InvalidTimeFormat));
        assert_eq!(parse_time("", now), Err(TaskError::InvalidTimeFormat));
    }

    #[test]
    fn test_task_list_due_pop() {
        let now = sample_now();
        let mut list = TaskList::default();
        list.add("Drink water", "+5", now).unwrap();
        list.add("Stand up", "+30", now).unwrap();

        let later = now + Duration::minutes(10);
        let due = list.pop_due(later);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].title, "Drink water");
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].title, "Stand up");
    }
}
