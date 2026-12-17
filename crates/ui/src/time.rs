//! Formatage d'horodatages en UTC (sans dépendance chrono).

/// `ms` Unix → « JJ/MM/AAAA HH:MM » (UTC).
pub fn format_ms(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{d:02}/{m:02}/{y:04} {:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60
    )
}

/// Jours depuis 1970-01-01 → (année, mois, jour) ; algorithme de H. Hinnant.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_dates() {
        assert_eq!(format_ms(0), "01/01/1970 00:00");
        // 2024-01-01T00:00:00Z = époque snowflake
        assert_eq!(format_ms(1_704_067_200_000), "01/01/2024 00:00");
        // 2024-02-29T13:45:59Z (année bissextile)
        assert_eq!(format_ms(1_709_214_359_000), "29/02/2024 13:45");
    }
}
