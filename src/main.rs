use std::{io, iter::zip};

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let boxes_available = MONEY_AMOUNTS_CENTS;

    loop {
        for (i, b) in zip(1..=boxes_available.len(), boxes_available) {
            println!("{i} {b}");
        }

        println!("选择一个箱子");
        let mut input = String::new();

        io::stdin().read_line(&mut input).expect("读取失败");

        let input: usize = match input.trim().parse() {
            Ok(input) => input,
            Err(_) => {
                println!("请输入有效的箱子编号");
                continue;
            }
        };

        let Some(hand) = input
            .checked_sub(1)
            .and_then(|index| boxes_available.get(index))
        else {
            println!("请选择 1 到 {} 之间的箱子编号", boxes_available.len());
            continue;
        };

        println!("你选择的箱子金额是 {hand} 分");
        break;
    }

    Ok(())
}
