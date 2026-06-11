use rand::{rng, seq::SliceRandom};
use std::io;

// 金额统一用“分”存储，避免用 f64 表示钱时出现浮点误差。
const MONEY_AMOUNTS_CENTS: [u64; 26] = [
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

const OPEN_COUNTS: [usize; 9] = [6, 5, 4, 3, 2, 1, 1, 1, 1];
const OFFER_PERCENTAGES: [u64; 9] = [35, 45, 55, 65, 75, 85, 92, 98, 105];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CaseState {
    Available,
    Player,
    Opened,
}

#[derive(Clone, Debug)]
struct Case {
    id: usize,
    amount_cents: u64,
    state: CaseState,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 初始化游戏：随机打乱金额，再分配到固定编号的箱子里。
    let mut cases = create_cases();

    println!("欢迎来到 Deal or No Deal!");
    print_board(&cases);

    // 玩家自己的箱子会一直隐藏金额，直到游戏结束才揭晓。
    let player_index = choose_case(&cases, "请选择你的箱子")?;
    cases[player_index].state = CaseState::Player;
    println!(
        "你选择了 {} 号箱子。它会一直保持神秘。",
        cases[player_index].id
    );

    // 每轮打开固定数量的非玩家箱子，然后进入银行家报价。
    for (round_index, &open_count) in OPEN_COUNTS.iter().enumerate() {
        let open_count = open_count.min(available_case_count(&cases));

        println!(
            "\n第 {} 轮：请打开 {} 个箱子。",
            round_index + 1,
            open_count
        );
        for opened_this_round in 1..=open_count {
            print_board(&cases);
            let prompt = format!("请选择要打开的箱子 ({opened_this_round}/{open_count})");
            let case_index = choose_case(&cases, &prompt)?;

            cases[case_index].state = CaseState::Opened;
            println!(
                "打开 {} 号箱子：{}",
                cases[case_index].id,
                format_money(cases[case_index].amount_cents)
            );
        }

        println!("\n这一轮结束。");
        print_remaining_amounts(&cases);

        // 银行家报价 = 剩余未开金额的期望值 * 当前轮次比例。
        // 剩余金额包含玩家自己的隐藏箱子。
        let offer_cents = calculate_offer_cents(&cases, round_index);
        println!("银行家报价：{}", format_money(offer_cents));

        if ask_deal_or_no_deal()? {
            let player_case = player_case(&cases);
            println!("\nDeal!");
            println!("你拿走了 {}。", format_money(offer_cents));
            println!(
                "你的 {} 号箱子里原本是 {}。",
                player_case.id,
                format_money(player_case.amount_cents)
            );
            return Ok(());
        }

        println!("No Deal，继续！");
    }

    // v1 不提供换箱：拒绝所有报价后，玩家直接保留自己的箱子。
    let player_case = player_case(&cases);
    println!("\n所有报价都被拒绝了。");
    println!(
        "揭晓你的 {} 号箱子：{}",
        player_case.id,
        format_money(player_case.amount_cents)
    );
    println!("最终奖金：{}", format_money(player_case.amount_cents));

    Ok(())
}

fn create_cases() -> Vec<Case> {
    let mut amounts = MONEY_AMOUNTS_CENTS;
    amounts.shuffle(&mut rng());

    amounts
        .into_iter()
        .enumerate()
        .map(|(index, amount_cents)| Case {
            id: index + 1,
            amount_cents,
            state: CaseState::Available,
        })
        .collect()
}

fn available_case_count(cases: &[Case]) -> usize {
    cases
        .iter()
        .filter(|case| case.state == CaseState::Available)
        .count()
}

fn choose_case(cases: &[Case], prompt: &str) -> io::Result<usize> {
    loop {
        println!("{prompt}");

        let input = read_line()?;
        let case_id: usize = match input.parse() {
            Ok(case_id) => case_id,
            Err(_) => {
                println!("请输入有效的箱子编号。");
                continue;
            }
        };

        match validate_case_choice(cases, case_id) {
            Ok(index) => return Ok(index),
            Err(message) => println!("{message}"),
        }
    }
}

fn validate_case_choice(cases: &[Case], case_id: usize) -> Result<usize, String> {
    let Some(index) = case_id.checked_sub(1).filter(|&index| index < cases.len()) else {
        return Err(format!("请选择 1 到 {} 之间的箱子编号。", cases.len()));
    };

    match cases[index].state {
        CaseState::Available => Ok(index),
        // 玩家自己的箱子不能被打开，否则核心悬念会提前结束。
        CaseState::Player => Err("这是你的箱子，不能打开。".to_string()),
        CaseState::Opened => Err("这个箱子已经打开过了。".to_string()),
    }
}

fn ask_deal_or_no_deal() -> io::Result<bool> {
    loop {
        println!("Deal or No Deal? 输入 deal/d 或 no deal/n");

        match read_line()?.to_lowercase().as_str() {
            "deal" | "d" => return Ok(true),
            "no deal" | "nodeal" | "no-deal" | "n" => return Ok(false),
            _ => println!("请输入 deal/d 或 no deal/n。"),
        }
    }
}

fn read_line() -> io::Result<String> {
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().to_string())
}

fn calculate_offer_cents(cases: &[Case], round_index: usize) -> u64 {
    let remaining_amounts = cases
        .iter()
        .filter(|case| case.state != CaseState::Opened)
        .map(|case| case.amount_cents);

    let mut remaining_count = 0;
    let remaining_total = remaining_amounts.fold(0, |total, amount| {
        remaining_count += 1;
        total + amount
    });

    if remaining_count == 0 {
        return 0;
    }

    let expected_value = remaining_total / remaining_count;
    let percentage = OFFER_PERCENTAGES[round_index.min(OFFER_PERCENTAGES.len() - 1)];

    expected_value * percentage / 100
}

fn print_board(cases: &[Case]) {
    println!("\n箱子状态：");

    for row in cases.chunks(4) {
        for case in row {
            print!("{:<18}", board_label(case));
        }
        println!();
    }
}

fn board_label(case: &Case) -> String {
    match case.state {
        CaseState::Available => format!("[{:02}]", case.id),
        CaseState::Player => format!("[{:02}:你的]", case.id),
        CaseState::Opened => format!("[{:02}:{}]", case.id, format_money(case.amount_cents)),
    }
}

fn print_remaining_amounts(cases: &[Case]) {
    let mut amounts: Vec<u64> = cases
        .iter()
        .filter(|case| case.state != CaseState::Opened)
        .map(|case| case.amount_cents)
        .collect();
    amounts.sort_unstable();

    println!("剩余金额：");
    for row in amounts.chunks(4) {
        for amount in row {
            print!("{:<14}", format_money(*amount));
        }
        println!();
    }
}

fn player_case(cases: &[Case]) -> &Case {
    cases
        .iter()
        .find(|case| case.state == CaseState::Player)
        .expect("player case should be selected before rounds start")
}

fn format_money(cents: u64) -> String {
    let dollars = cents / 100;
    let remaining_cents = cents % 100;
    let dollars = format_with_commas(dollars);

    if remaining_cents == 0 {
        format!("${dollars}")
    } else {
        format!("${dollars}.{remaining_cents:02}")
    }
}

fn format_with_commas(number: u64) -> String {
    let raw = number.to_string();
    let mut formatted = String::new();

    for (index, digit) in raw.chars().enumerate() {
        if index > 0 && (raw.len() - index) % 3 == 0 {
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
    fn calculates_offer_from_remaining_expected_value() {
        let cases = vec![
            Case {
                id: 1,
                amount_cents: 100_000,
                state: CaseState::Available,
            },
            Case {
                id: 2,
                amount_cents: 200_000,
                state: CaseState::Player,
            },
            Case {
                id: 3,
                amount_cents: 300_000,
                state: CaseState::Opened,
            },
        ];

        assert_eq!(calculate_offer_cents(&cases, 0), 52_500);
        assert_eq!(calculate_offer_cents(&cases, 8), 157_500);
    }

    #[test]
    fn validates_case_choice_state() {
        let cases = vec![
            Case {
                id: 1,
                amount_cents: 100,
                state: CaseState::Available,
            },
            Case {
                id: 2,
                amount_cents: 200,
                state: CaseState::Player,
            },
            Case {
                id: 3,
                amount_cents: 300,
                state: CaseState::Opened,
            },
        ];

        assert_eq!(validate_case_choice(&cases, 1), Ok(0));
        assert!(validate_case_choice(&cases, 0).is_err());
        assert!(validate_case_choice(&cases, 2).is_err());
        assert!(validate_case_choice(&cases, 3).is_err());
        assert!(validate_case_choice(&cases, 4).is_err());
    }
}
