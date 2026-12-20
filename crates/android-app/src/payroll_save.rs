//! App-private, atomic checkpoint for closed contracts.
use company_game::drill::shift::Payroll;
use std::{
    fs, io,
    path::Path,
    time::{Duration, Instant},
};
const FILE: &str = "payroll-noon-v1";
pub fn load(dir: &Path) -> io::Result<Payroll> {
    match fs::read_to_string(dir.join(FILE)) {
        Ok(s) => Payroll::decode(&s).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "invalid payroll checkpoint")
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Payroll::default()),
        Err(e) => Err(e),
    }
}
pub fn store(dir: &Path, record: &Payroll) -> io::Result<()> {
    crate::storage::replace(&dir.join(FILE), &record.encode())
}

/// A failed write must never advance the last durable checkpoint.
pub struct Checkpoint {
    saved: Payroll,
    retry_at: Option<Instant>,
}

impl Checkpoint {
    pub fn new(saved: Payroll) -> Self {
        Self {
            saved,
            retry_at: None,
        }
    }

    pub fn retry_in(&self, now: Instant) -> Option<Duration> {
        self.retry_at.map(|at| at.saturating_duration_since(now))
    }

    /// Return None when idle so the event loop can skip redrawing the terminal.
    pub fn flush(&mut self, dir: &Path, current: &Payroll, now: Instant) -> Option<io::Result<()>> {
        if self.saved == *current {
            self.retry_at = None;
            return None;
        }
        if self.retry_at.is_some_and(|at| now < at) {
            return None;
        }
        let result = store(dir, current);
        if result.is_ok() {
            self.saved = current.clone();
            self.retry_at = None;
        } else {
            self.retry_at = Some(now + Duration::from_secs(5));
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retries_latest_record_after_storage_recovers() {
        let dir = std::env::temp_dir().join(format!("noon-retry-{}", std::process::id()));
        let mut record = Payroll::default();
        let mut checkpoint = Checkpoint::new(record.clone());
        let now = Instant::now();
        assert!(checkpoint.flush(&dir, &record, now).is_none());
        record.cash = 80;
        assert!(checkpoint.flush(&dir, &record, now).unwrap().is_err());
        let retry = now + checkpoint.retry_in(now).unwrap();
        assert!(retry > now);
        fs::create_dir_all(&dir).unwrap();
        record.cash = 160;
        assert!(checkpoint.flush(&dir, &record, now).is_none());
        checkpoint.flush(&dir, &record, retry).unwrap().unwrap();
        assert_eq!(load(&dir).unwrap(), record);
        assert_eq!(checkpoint.retry_in(retry), None);
        assert!(checkpoint.flush(&dir, &record, retry).is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn atomic_round_trip_and_bad_data() {
        let dir = std::env::temp_dir().join(format!("noon-payroll-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut record = Payroll::default();
        record.cash = 80;
        store(&dir, &record).unwrap();
        assert_eq!(load(&dir).unwrap(), record);
        fs::write(dir.join(FILE), "broken").unwrap();
        assert!(load(&dir).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
