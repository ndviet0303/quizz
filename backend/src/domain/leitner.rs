//! Leitner box derived from the SM-2 interval (design D14); never stored.

pub fn box_for(interval_days: i32) -> u8 {
    match interval_days {
        ..=0 => 1,
        1..=3 => 2,
        4..=7 => 3,
        8..=21 => 4,
        _ => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::box_for;

    #[test]
    fn boundaries() {
        let got: Vec<u8> = [0, 1, 3, 4, 7, 8, 21, 22, 400].map(box_for).into();
        assert_eq!(got, [1, 2, 2, 3, 3, 4, 4, 5, 5]);
    }

    #[test]
    fn box_after_easy_chain_and_reset() {
        use crate::domain::sm2::{Progress, Rating, next_review};
        let now = chrono::Utc::now();
        let eight = Progress {
            interval_days: 8,
            repetitions: 3,
            ..Progress::initial(now)
        };
        assert_eq!(box_for(eight.interval_days), 4);
        let reset = next_review(Some(&eight), Rating::Again, now);
        assert_eq!(box_for(reset.interval_days), 1);
    }
}
