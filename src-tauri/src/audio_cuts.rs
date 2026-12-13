// Prefer a nearby pause before each target; fall back to a timed cut when
// there is no pause, including the final stretch of uninterrupted speech.
pub fn cut_points(silences: &[f64], duration: f64, seconds: i32) -> Vec<f64> {
    let length = f64::from(seconds);
    if length <= 0.0 || !duration.is_finite() {
        return Vec::new();
    }
    let mut points = Vec::new();
    let mut last = 0.0;
    while last + length < duration {
        let target = last + length;
        let earliest = target - 30.0_f64.min(length / 2.0);
        let next = silences
            .iter()
            .copied()
            .filter(|s| s.is_finite() && *s >= earliest && *s <= target)
            .max_by(|a, b| a.total_cmp(b))
            .unwrap_or(target);
        points.push(next);
        last = next;
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuts_uninterrupted_speech_and_tail() {
        assert_eq!(cut_points(&[], 750.0, 300), vec![300.0, 600.0]);
        assert_eq!(cut_points(&[290.0], 950.0, 300), vec![290.0, 590.0, 890.0]);
    }
    #[test]
    fn prefers_nearby_silence_without_tiny_chunks() {
        assert_eq!(
            cut_points(&[2.0, 280.0, 295.0, 588.0], 700.0, 300),
            vec![295.0, 588.0]
        );
        assert_eq!(cut_points(&[2.0, 650.0], 700.0, 300), vec![300.0, 600.0]);
    }
    #[test]
    fn short_and_exact_length_tracks_need_no_cut() {
        assert!(cut_points(&[], 299.0, 300).is_empty());
        assert!(cut_points(&[], 300.0, 300).is_empty());
        assert_eq!(cut_points(&[], 600.0, 300), vec![300.0]);
    }
}
