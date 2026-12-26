//! Untimed commitments. A weekly allowance is capacity, never an appointment.
use super::*;
use chrono::{Datelike, Duration};
use std::collections::HashSet;

pub struct Rule<'a> {
    pub pending: bool,
    days: &'a str,
    minutes: usize,
}
pub fn rule(value: &str) -> Option<Rule<'_>> {
    let mut words = value.split_whitespace();
    let pending = match words.next()? {
        "pending" => true,
        "flex" => false,
        _ => return None,
    };
    let days = words.next()?;
    let minutes = words.next()?.parse().ok()?;
    (words.next().is_none() && (1..=1440).contains(&minutes) && constraints::valid_days(days))
        .then_some(Rule {
            pending,
            days,
            minutes,
        })
}
pub fn override_key(day: NaiveDate) -> String {
    format!("occurrence_{}", day.format("%Y%m%d"))
}
pub fn occurrence(value: &str) -> Option<(NaiveDate, &str)> {
    let (day, spec) = value.split_once(' ')?;
    let d = day.parse::<NaiveDate>().ok()?;
    (day == d.to_string()
        && (schedule::window(spec).is_some()
            || spec == "clear"
            || spec.parse::<usize>().is_ok_and(|n| n <= 1440)))
    .then_some((d, spec))
}
pub fn assigned(r: Row<'_>, d: NaiveDate) -> &str {
    r.f(&override_key(d))
}
pub fn choices<'a>(r: Row<'a>, advice: &'a planning::Advice) -> Option<(Rule<'a>, bool)> {
    if !r.f("start").is_empty() {
        return None;
    }
    let provisional = r.f("allocation").is_empty();
    let raw = if provisional {
        advice.calendar.get(r.id)?.as_str()
    } else {
        r.f("allocation")
    };
    Some((rule(raw)?, provisional))
}
pub fn warnings(a: &Files, advice: &planning::Advice, first: NaiveDate) -> Vec<String> {
    let mut lines = vec![];
    for r in rows(a)
        .into_iter()
        .filter(|r| r.active() && r.id.starts_with("C-"))
    {
        if r.f("repeat_until")
            .parse::<NaiveDate>()
            .is_ok_and(|d| d < first)
            || r.f("date").parse::<NaiveDate>().is_ok_and(|d| {
                d >= first + Duration::days(30)
                    || (d < first - Duration::days(1)
                        && r.f("repeats").is_empty()
                        && r.f("allocation").is_empty())
            })
        {
            continue;
        }
        if !r.f("start").is_empty() {
            if !schedule::valid_event_time(r) {
                lines.push(format!(
                    "Calendar: {} {} has invalid hours. Check the start and end.",
                    r.id, r.title
                ))
            }
            continue;
        }
        let Some((rule, guess)) = choices(r, advice) else {
            lines.push(format!("Calendar: {} {} has no usable start. What days and duration should be held, and who sets the time? No recurring time reserved.",r.id,r.title));
            continue;
        };
        if guess {
            lines.push(format!(
                "Calendar: {} {} provisional {}. Confirm the pattern or correct it.",
                r.id, r.title, advice.calendar[r.id]
            ));
        } else if rule.pending
            && let Some(d) = (0..7)
                .map(|n| first + Duration::days(n))
                .find(|d| rule.matches(r, *d) && !settled(r, *d))
        {
            let question = if intent::notice(r).is_none() {
                "How many days ahead will you know the time?"
            } else if due_question(r, first) {
                "Has the organizer confirmed a date and time?"
            } else {
                "Time to be confirmed."
            };
            lines.push(format!(
                "Calendar: {} {} awaiting assignment, {} min for week of {}. {question}",
                r.id,
                r.title,
                rule.minutes,
                monday(d)
            ))
        }
    }
    lines
}
pub fn due_question(r: Row, day: NaiveDate) -> bool {
    let Some(lead) = intent::notice(r) else {
        return false;
    };
    let Some(rule) = rule(r.f("allocation")).filter(|v| v.pending) else {
        return false;
    };
    (0..=lead)
        .map(|n| day + Duration::days(n))
        .any(|d| rule.matches(r, d) && !settled(r, d))
}
fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday().into())
}
pub fn replaces_assignment(r: Row, d: NaiveDate) -> bool {
    rule(r.f("allocation")).is_some_and(|v| v.pending)
        && (0..7)
            .map(|i| monday(d) + Duration::days(i))
            .any(|day| day != d && !assigned(r, day).is_empty())
}
fn settled(r: Row, d: NaiveDate) -> bool {
    (0..7)
        .map(|i| assigned(r, monday(d) + Duration::days(i)))
        .any(|s| schedule::window(s).is_some() || s == "0")
}
impl Rule<'_> {
    fn matches(&self, r: Row, d: NaiveDate) -> bool {
        if r.f("date").parse::<NaiveDate>().is_ok_and(|a| a > d)
            || r.f("repeat_until")
                .parse::<NaiveDate>()
                .is_ok_and(|a| a < d)
        {
            return false;
        }
        schedule::exception(r, d).unwrap_or_else(|| constraints::applies(self.days, d))
    }
}

pub struct Day<'a> {
    pub date: NaiveDate,
    pub all: &'a [Row<'a>],
    pub advice: &'a planning::Advice,
    pub changes: &'a rolling::DayChanges,
    pub transition: usize,
    pub held: &'a mut HashSet<(String, NaiveDate)>,
}
impl Day<'_> {
    pub fn place(
        &mut self,
        free: &mut [bool],
        budget: &mut usize,
        blocks: &mut Vec<String>,
        risks: &mut Vec<String>,
    ) -> (usize, usize) {
        let d = self.date;
        let mut pending = 0;
        let initial = *budget;
        for &r in self
            .all
            .iter()
            .filter(|r| r.active() && r.id.starts_with("C-"))
        {
            let Some((rule, guess)) = choices(r, self.advice) else {
                continue;
            };
            let value = assigned(r, d);
            if !rule.matches(r, d) || schedule::window(value).is_some() {
                continue;
            }
            let mut left = value
                .parse::<usize>()
                .ok()
                .filter(|n| *n <= 1440)
                .unwrap_or(rule.minutes);
            let label = if guess { "provisional" } else { "flexible" };
            let ranges = schedule::availability(self.all, r, d);
            let earliest = self.changes.earliest(r);
            let fits = |i: usize| {
                i >= earliest
                    && ranges
                        .iter()
                        .all(|v| v.iter().any(|&(s, e)| s <= i && i < e))
            };
            if rule.pending {
                let week = (r.id.to_string(), monday(d));
                if settled(r, d) || self.held.contains(&week) {
                    continue;
                }
                // Keep one contiguous opening free without announcing a time.
                if left > 0
                    && left <= *budget
                    && let Some(s) = free.windows(left).enumerate().rev().find_map(|(s, w)| {
                        (w.iter().all(|v| *v) && (s..s + left).all(fits)).then_some(s)
                    })
                {
                    free[s..s + left].fill(false);
                    pending += left;
                    *budget -= left;
                    self.held.insert(week);
                    risks.push(format!("Awaiting time: {} {} ({left} min capacity held once this week, no fixed slot)",r.id,r.title));
                } else if !(1..=(6 - d.weekday().num_days_from_monday()))
                    .any(|n| rule.matches(r, d + Duration::days(n.into())))
                {
                    risks.push(format!(
                        "Calendar shortfall: {} {} needs {left} min this week",
                        r.id, r.title
                    ))
                }
                continue;
            }
            let mut i = 0;
            while i < free.len() && left > 0 && *budget > 0 {
                if !free[i] || !fits(i) {
                    i += 1;
                    continue;
                }
                let start = i;
                while i < free.len() && free[i] && fits(i) && i - start < left.min(*budget) {
                    i += 1
                }
                let n = i - start;
                if n < left.min(15) {
                    continue;
                }
                blocks.push(format!(
                    "{}-{} {}@{d}-01 [{}] {}",
                    schedule::time(start),
                    schedule::time(i),
                    r.id,
                    label,
                    r.title
                ));
                let end = (i + self.transition).min(free.len());
                free[start.saturating_sub(self.transition)..end].fill(false);
                *budget -= n;
                left -= n;
            }
            if left > 0 {
                risks.push(format!(
                    "Calendar shortfall: {} {} needs {left} more min",
                    r.id, r.title
                ))
            }
        }
        (initial - *budget - pending, pending)
    }
}
pub fn allows_effort(r: Row, date: NaiveDate) -> bool {
    rule(r.f("allocation")).is_some_and(|v| !v.pending && v.matches(r, date))
}
