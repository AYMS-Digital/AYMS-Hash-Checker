//! Formatting of file sizes, transfer speeds and durations for display.

use std::time::Duration;

/// Formats a byte count with binary units (KiB, MiB, ...) and one decimal.
pub fn format_file_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut size = bytes as f64 / 1024.0;
    let mut unit_index = 0;
    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }
    format!("{size:.1} {}", UNITS[unit_index])
}

/// Formats a duration as `m:ss` or `h:mm:ss`, rounded up to full seconds.
pub fn format_duration(duration: Duration) -> String {
    let mut total_seconds = duration.as_secs();
    if duration.subsec_nanos() > 0 {
        total_seconds += 1;
    }
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Estimates the remaining time from the bytes processed so far.
/// Returns `None` until there is enough data for a meaningful estimate.
pub fn estimate_remaining(
    processed_bytes: u64,
    total_bytes: u64,
    elapsed: Duration,
) -> Option<Duration> {
    if processed_bytes == 0 || elapsed.as_secs_f64() < 0.5 || processed_bytes >= total_bytes {
        return None;
    }
    let bytes_per_second = processed_bytes as f64 / elapsed.as_secs_f64();
    let remaining_bytes = (total_bytes - processed_bytes) as f64;
    Some(Duration::from_secs_f64(remaining_bytes / bytes_per_second))
}

/// Average speed in bytes per second, or `None` right after the start.
pub fn bytes_per_second(processed_bytes: u64, elapsed: Duration) -> Option<u64> {
    let seconds = elapsed.as_secs_f64();
    (seconds >= 0.5).then(|| (processed_bytes as f64 / seconds) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_sizes_are_formatted_with_binary_units() {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(1023), "1023 B");
        assert_eq!(format_file_size(1536), "1.5 KiB");
        assert_eq!(format_file_size(5 * 1024 * 1024 * 1024), "5.0 GiB");
    }

    #[test]
    fn durations_are_formatted() {
        assert_eq!(format_duration(Duration::from_secs(0)), "0:00");
        assert_eq!(format_duration(Duration::from_millis(1_200)), "0:02");
        assert_eq!(format_duration(Duration::from_secs(75)), "1:15");
        assert_eq!(format_duration(Duration::from_secs(3_725)), "1:02:05");
    }

    #[test]
    fn remaining_time_is_estimated_from_progress() {
        let remaining = estimate_remaining(250, 1_000, Duration::from_secs(10)).unwrap();
        assert_eq!(remaining, Duration::from_secs(30));
        assert_eq!(estimate_remaining(0, 1_000, Duration::from_secs(10)), None);
        assert_eq!(
            estimate_remaining(100, 1_000, Duration::from_millis(100)),
            None
        );
        assert_eq!(
            estimate_remaining(1_000, 1_000, Duration::from_secs(10)),
            None
        );
    }

    #[test]
    fn speed_needs_some_elapsed_time() {
        assert_eq!(bytes_per_second(1_000, Duration::from_secs(2)), Some(500));
        assert_eq!(bytes_per_second(1_000, Duration::from_millis(10)), None);
    }
}
