//! App-private, atomic checkpoint for closed contracts.
use company_game::drill::shift::Payroll;
use std::{
    fs,
    io::{self, Write},
    path::Path,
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
    let path = dir.join(FILE);
    let tmp = path.with_extension("tmp");
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(record.encode().as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, &path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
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
