#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoneyBand {
    Tiny,
    Small,
    Medium,
    Large,
    Jackpot,
}

// 金额统一用“分”存储，避免用 f64 表示钱时出现浮点误差。
pub const MONEY_AMOUNTS_CENTS: [u64; 26] = [
    1,
    100,
    500,
    1_000,
    2_500,
    5_000,
    7_500,
    10_000,
    20_000,
    30_000,
    40_000,
    50_000,
    75_000,
    100_000,
    500_000,
    1_000_000,
    2_500_000,
    5_000_000,
    7_500_000,
    10_000_000,
    20_000_000,
    30_000_000,
    40_000_000,
    50_000_000,
    75_000_000,
    100_000_000,
];

pub fn format_money(cents: u64) -> String {
    let dollars = cents / 100;
    let remaining_cents = cents % 100;
    let dollars = format_with_commas(dollars);

    if remaining_cents == 0 {
        format!("${dollars}")
    } else {
        format!("${dollars}.{remaining_cents:02}")
    }
}

pub fn format_compact_money(cents: u64) -> String {
    let dollars = cents / 100;

    if cents < 100 {
        return format_money(cents);
    }

    if dollars >= 1_000_000 && dollars.is_multiple_of(1_000_000) {
        return format!("${}M", dollars / 1_000_000);
    }

    if dollars >= 1_000 && dollars.is_multiple_of(1_000) {
        return format!("${}K", dollars / 1_000);
    }

    format_money(cents)
}

pub fn money_band(cents: u64) -> MoneyBand {
    let dollars = cents / 100;

    match dollars {
        0..=99 => MoneyBand::Tiny,
        100..=999 => MoneyBand::Small,
        1_000..=99_999 => MoneyBand::Medium,
        100_000..=499_999 => MoneyBand::Large,
        _ => MoneyBand::Jackpot,
    }
}

fn format_with_commas(number: u64) -> String {
    let raw = number.to_string();
    let mut formatted = String::new();

    for (index, digit) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(digit);
    }

    formatted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_money_as_dollars() {
        assert_eq!(format_money(1), "$0.01");
        assert_eq!(format_money(100), "$1");
        assert_eq!(format_money(100_025), "$1,000.25");
        assert_eq!(format_money(100_000_000), "$1,000,000");
    }

    #[test]
    fn formats_compact_money_for_case_labels() {
        assert_eq!(format_compact_money(1), "$0.01");
        assert_eq!(format_compact_money(75_000), "$750");
        assert_eq!(format_compact_money(7_500_000), "$75K");
        assert_eq!(format_compact_money(100_000_000), "$1M");
    }

    #[test]
    fn groups_money_into_intuitive_bands() {
        assert_eq!(money_band(1), MoneyBand::Tiny);
        assert_eq!(money_band(75_000), MoneyBand::Small);
        assert_eq!(money_band(5_000_000), MoneyBand::Medium);
        assert_eq!(money_band(40_000_000), MoneyBand::Large);
        assert_eq!(money_band(100_000_000), MoneyBand::Jackpot);
    }
}
