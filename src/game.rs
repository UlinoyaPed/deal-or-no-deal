use crate::money::MONEY_AMOUNTS_CENTS;
use rand::{rng, seq::SliceRandom};

const OPEN_COUNTS: [usize; 9] = [6, 5, 4, 3, 2, 1, 1, 1, 1];
const OFFER_PERCENTAGES: [u64; 9] = [35, 45, 55, 65, 75, 85, 92, 98, 105];
const BIG_PRIZE_CENTS: u64 = 10_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaseState {
    Available,
    Player,
    Opened,
    RevealedUnopened,
    RevealedPlayer,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub id: usize,
    pub amount_cents: u64,
    pub state: CaseState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LastOpened {
    pub case_id: usize,
    pub amount_cents: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GamePhase {
    ChoosingPlayerCase,
    OpeningCases,
    BankerOffer {
        offer_cents: u64,
    },
    Finished {
        prize_cents: u64,
        accepted_offer_cents: Option<u64>,
    },
}

pub struct Game {
    cases: Vec<Case>,
    phase: GamePhase,
    round_index: usize,
    opened_this_round: usize,
    message: String,
    last_opened: Option<LastOpened>,
}

impl Game {
    pub fn new() -> Self {
        let mut amounts = MONEY_AMOUNTS_CENTS;
        amounts.shuffle(&mut rng());
        Self::from_amounts(amounts)
    }

    fn from_amounts(amounts: [u64; 26]) -> Self {
        let cases = amounts
            .into_iter()
            .enumerate()
            .map(|(index, amount_cents)| Case {
                id: index + 1,
                amount_cents,
                state: CaseState::Available,
            })
            .collect();

        Self {
            cases,
            phase: GamePhase::ChoosingPlayerCase,
            round_index: 0,
            opened_this_round: 0,
            message: "先选择你的箱子；金额会隐藏到最后。".to_string(),
            last_opened: None,
        }
    }

    pub fn cases(&self) -> &[Case] {
        &self.cases
    }

    pub fn phase(&self) -> GamePhase {
        self.phase
    }

    pub fn round_number(&self) -> usize {
        self.round_index + 1
    }

    pub fn open_target(&self) -> usize {
        OPEN_COUNTS[self.round_index].min(self.available_case_count())
    }

    pub fn opened_this_round(&self) -> usize {
        self.opened_this_round
    }

    pub fn remaining_to_open(&self) -> usize {
        self.open_target().saturating_sub(self.opened_this_round)
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = message.into();
    }

    pub fn last_opened(&self) -> Option<LastOpened> {
        self.last_opened
    }

    pub fn expected_value_cents(&self) -> u64 {
        let (total, count) = self.remaining_total_and_count();

        if count == 0 { 0 } else { total / count as u64 }
    }

    pub fn max_remaining_cents(&self) -> Option<u64> {
        self.cases
            .iter()
            .filter(|case| {
                matches!(
                    case.state,
                    CaseState::Available
                        | CaseState::Player
                        | CaseState::RevealedUnopened
                        | CaseState::RevealedPlayer
                )
            })
            .map(|case| case.amount_cents)
            .max()
    }

    pub fn big_prizes_remaining(&self) -> usize {
        self.cases
            .iter()
            .filter(|case| {
                matches!(
                    case.state,
                    CaseState::Available
                        | CaseState::Player
                        | CaseState::RevealedUnopened
                        | CaseState::RevealedPlayer
                ) && case.amount_cents >= BIG_PRIZE_CENTS
            })
            .count()
    }

    pub fn total_big_prizes(&self) -> usize {
        MONEY_AMOUNTS_CENTS
            .iter()
            .filter(|&&amount| amount >= BIG_PRIZE_CENTS)
            .count()
    }

    pub fn opened_amounts(&self) -> Vec<u64> {
        self.cases
            .iter()
            .filter(|case| case.state == CaseState::Opened)
            .map(|case| case.amount_cents)
            .collect()
    }

    pub fn player_case(&self) -> Option<&Case> {
        self.cases
            .iter()
            .find(|case| matches!(case.state, CaseState::Player | CaseState::RevealedPlayer))
    }

    pub fn select_case(&mut self, case_id: usize) {
        match self.phase {
            GamePhase::ChoosingPlayerCase => self.choose_player_case(case_id),
            GamePhase::OpeningCases => self.open_case(case_id),
            GamePhase::BankerOffer { .. } => {
                self.message = "先决定 Deal 或 No Deal，再继续开箱。".to_string();
            }
            GamePhase::Finished { .. } => {
                self.message = "游戏已经结束；按 A 可以揭示所有箱子，按 R 重新开始。".to_string();
            }
        }
    }

    pub fn reveal_all_cases(&mut self) {
        if !matches!(self.phase, GamePhase::Finished { .. }) {
            self.message = "游戏结束后才能揭示所有箱子。".to_string();
            return;
        }

        for case in &mut self.cases {
            case.state = match case.state {
                CaseState::Available => CaseState::RevealedUnopened,
                CaseState::Player => CaseState::RevealedPlayer,
                state => state,
            };
        }

        self.message =
            "所有箱子已揭示：OPENED 是游戏中打开过的箱子，UNOPEN 是结局后揭示的未开箱子。"
                .to_string();
    }

    pub fn accept_offer(&mut self) {
        let GamePhase::BankerOffer { offer_cents } = self.phase else {
            self.message = "现在还没有银行家报价。".to_string();
            return;
        };

        self.phase = GamePhase::Finished {
            prize_cents: offer_cents,
            accepted_offer_cents: Some(offer_cents),
        };
        self.message = "Deal! 你接受了银行家的报价。".to_string();
    }

    pub fn reject_offer(&mut self) {
        let GamePhase::BankerOffer { .. } = self.phase else {
            self.message = "现在没有可拒绝的报价。".to_string();
            return;
        };

        if self.round_index + 1 >= OPEN_COUNTS.len() {
            self.finish_with_player_case();
            return;
        }

        self.round_index += 1;
        self.opened_this_round = 0;
        self.last_opened = None;
        self.phase = GamePhase::OpeningCases;
        self.message = format!(
            "No Deal。第 {} 轮开始，还要打开 {} 个箱子。",
            self.round_number(),
            self.open_target()
        );
    }

    fn choose_player_case(&mut self, case_id: usize) {
        let Ok(index) = self.validate_available_case(case_id) else {
            return;
        };

        self.cases[index].state = CaseState::Player;
        self.phase = GamePhase::OpeningCases;
        self.message = format!(
            "你选择了 {} 号箱子。现在打开其他箱子，别碰自己的箱子。",
            self.cases[index].id
        );
    }

    fn open_case(&mut self, case_id: usize) {
        let Ok(index) = self.validate_available_case(case_id) else {
            return;
        };

        // 玩家自己的箱子永远不会走到这里；validate_available_case 会把它挡住。
        self.cases[index].state = CaseState::Opened;
        self.opened_this_round += 1;
        self.last_opened = Some(LastOpened {
            case_id,
            amount_cents: self.cases[index].amount_cents,
        });
        self.message = format!("打开了 {} 号箱子。", case_id);

        if self.remaining_to_open() == 0 {
            let offer_cents = calculate_offer_cents(&self.cases, self.round_index);
            self.phase = GamePhase::BankerOffer { offer_cents };
            self.message = "银行家来电。看报价，再决定 Deal or No Deal。".to_string();
        }
    }

    fn validate_available_case(&mut self, case_id: usize) -> Result<usize, ()> {
        let Some(index) = case_id
            .checked_sub(1)
            .filter(|&index| index < self.cases.len())
        else {
            self.message = format!("请选择 1 到 {} 之间的箱子编号。", self.cases.len());
            return Err(());
        };

        match self.cases[index].state {
            CaseState::Available => Ok(index),
            CaseState::Player => {
                self.message = "这是你的箱子，不能打开。".to_string();
                Err(())
            }
            CaseState::Opened => {
                self.message = "这个箱子已经打开过了。".to_string();
                Err(())
            }
            CaseState::RevealedUnopened | CaseState::RevealedPlayer => {
                self.message = "这个箱子已经在结局后揭示了。".to_string();
                Err(())
            }
        }
    }

    fn finish_with_player_case(&mut self) {
        let prize_cents = self
            .player_case()
            .map(|case| case.amount_cents)
            .expect("player case should exist before final reveal");

        self.phase = GamePhase::Finished {
            prize_cents,
            accepted_offer_cents: None,
        };
        self.message = "No Deal 到底。揭晓你的箱子。".to_string();
    }

    fn available_case_count(&self) -> usize {
        self.cases
            .iter()
            .filter(|case| case.state == CaseState::Available)
            .count()
    }

    fn remaining_total_and_count(&self) -> (u64, usize) {
        self.cases
            .iter()
            .filter(|case| {
                matches!(
                    case.state,
                    CaseState::Available
                        | CaseState::Player
                        | CaseState::RevealedUnopened
                        | CaseState::RevealedPlayer
                )
            })
            .fold((0, 0), |(total, count), case| {
                (total + case.amount_cents, count + 1)
            })
    }
}

pub fn calculate_offer_cents(cases: &[Case], round_index: usize) -> u64 {
    let (remaining_total, remaining_count) = cases
        .iter()
        .filter(|case| case.state != CaseState::Opened)
        .fold((0, 0), |(total, count), case| {
            (total + case.amount_cents, count + 1)
        });

    if remaining_count == 0 {
        return 0;
    }

    // 银行家报价 = 剩余未开金额的期望值 * 当前轮次比例。
    // 剩余金额包含玩家自己的隐藏箱子。
    let expected_value = remaining_total / remaining_count as u64;
    let percentage = OFFER_PERCENTAGES[round_index.min(OFFER_PERCENTAGES.len() - 1)];

    expected_value * percentage / 100
}

#[cfg(test)]
mod tests {
    use super::*;

    fn predictable_game() -> Game {
        Game::from_amounts(MONEY_AMOUNTS_CENTS)
    }

    #[test]
    fn player_case_stays_hidden_after_selection() {
        let mut game = predictable_game();

        game.select_case(1);

        assert_eq!(game.cases()[0].state, CaseState::Player);
        assert_eq!(game.phase(), GamePhase::OpeningCases);
        assert_eq!(game.remaining_to_open(), 6);
    }

    #[test]
    fn blocks_opening_player_case() {
        let mut game = predictable_game();

        game.select_case(1);
        game.select_case(1);

        assert_eq!(game.cases()[0].state, CaseState::Player);
        assert_eq!(game.opened_this_round(), 0);
        assert_eq!(game.message(), "这是你的箱子，不能打开。");
    }

    #[test]
    fn moves_to_banker_offer_after_round_target() {
        let mut game = predictable_game();

        game.select_case(1);
        for case_id in 2..=7 {
            game.select_case(case_id);
        }

        assert!(matches!(game.phase(), GamePhase::BankerOffer { .. }));
        assert_eq!(game.opened_this_round(), 6);
    }

    #[test]
    fn rejecting_offer_advances_round() {
        let mut game = predictable_game();

        game.select_case(1);
        for case_id in 2..=7 {
            game.select_case(case_id);
        }
        game.reject_offer();

        assert_eq!(game.round_number(), 2);
        assert_eq!(game.remaining_to_open(), 5);
        assert_eq!(game.phase(), GamePhase::OpeningCases);
    }

    #[test]
    fn reveal_all_after_finish_distinguishes_opened_and_unopened_cases() {
        let mut game = predictable_game();

        game.select_case(1);
        for case_id in 2..=7 {
            game.select_case(case_id);
        }
        game.accept_offer();
        game.reveal_all_cases();

        assert_eq!(game.cases()[0].state, CaseState::RevealedPlayer);
        assert_eq!(game.cases()[1].state, CaseState::Opened);
        assert_eq!(game.cases()[7].state, CaseState::RevealedUnopened);
        assert!(game.message().contains("UNOPEN"));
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
}
