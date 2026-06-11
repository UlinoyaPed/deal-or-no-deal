use crate::game::{Case, CaseState, Game, GamePhase};
use crate::money::{
    MONEY_AMOUNTS_CENTS, MoneyBand, format_compact_money, format_money, money_band,
};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
        MouseButton, MouseEvent, MouseEventKind,
    },
    execute, queue,
    style::{
        Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
    },
    terminal::{
        self, BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate,
        EnterAlternateScreen, LeaveAlternateScreen,
    },
};
use std::io::{self, Stdout, Write};

const BOARD_COLUMNS: usize = 6;
const CASE_WIDTH: u16 = 11;
const CASE_HEIGHT: u16 = 3;
const CASE_GAP_X: u16 = 1;
const CASE_GAP_Y: u16 = 0;
const FULL_LAYOUT_WIDTH: u16 = 112;

struct Ui {
    hitboxes: Vec<Hitbox>,
    last_size: Option<(u16, u16)>,
    header_lines: [Option<CachedLine>; 3],
    full_stats_lines: [Option<CachedLine>; 6],
    compact_stats_lines: [Option<CachedLine>; 2],
    footer_lines: [Option<CachedLine>; 3],
    board_title_line: Option<CachedLine>,
    case_cache: Vec<Option<CachedCase>>,
}

#[derive(Clone, PartialEq, Eq)]
struct CachedLine {
    x: u16,
    text: String,
    fg: Color,
    bg: Color,
    bold: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct CachedCase {
    rect: Rect,
    id: usize,
    amount_cents: u64,
    state: CaseState,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            hitboxes: Vec::new(),
            last_size: None,
            header_lines: [None, None, None],
            full_stats_lines: [None, None, None, None, None, None],
            compact_stats_lines: [None, None],
            footer_lines: [None, None, None],
            board_title_line: None,
            case_cache: Vec::new(),
        }
    }
}

#[derive(Clone, Copy)]
struct Hitbox {
    rect: Rect,
    action: Action,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: u16,
    y: u16,
    width: u16,
    height: u16,
}

#[derive(Clone, Copy)]
enum Action {
    Case(usize),
    Deal,
    NoDeal,
    RevealAll,
    Restart,
    Quit,
}

struct TerminalSession;

impl TerminalSession {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture, Hide)?;
        Ok(Self)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(
            io::stdout(),
            Show,
            DisableMouseCapture,
            LeaveAlternateScreen
        );
    }
}

impl Rect {
    fn contains(self, x: u16, y: u16) -> bool {
        x >= self.x
            && x < self.x.saturating_add(self.width)
            && y >= self.y
            && y < self.y.saturating_add(self.height)
    }
}

pub fn run(mut game: Game) -> io::Result<()> {
    let _session = TerminalSession::enter()?;
    let mut stdout = io::stdout();
    let mut ui = Ui::default();
    let mut input = String::new();

    loop {
        ui.draw(&mut stdout, &game, &input)?;

        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if !handle_key(key, &mut game, &mut input) {
                    break;
                }
            }
            Event::Mouse(mouse) => {
                if !handle_mouse(mouse, &ui, &mut game, &mut input) {
                    break;
                }
            }
            Event::Resize(_, _) => {}
            _ => {}
        }
    }

    Ok(())
}

impl Ui {
    fn draw(&mut self, stdout: &mut Stdout, game: &Game, input: &str) -> io::Result<()> {
        self.hitboxes.clear();
        let (width, height) = terminal::size()?;
        let resized = self.last_size != Some((width, height));
        self.last_size = Some((width, height));

        queue!(stdout, BeginSynchronizedUpdate)?;
        let result = self.draw_frame(stdout, game, input, width, height, resized);
        queue!(stdout, EndSynchronizedUpdate)?;
        stdout.flush()?;

        result
    }

    fn draw_frame(
        &mut self,
        stdout: &mut Stdout,
        game: &Game,
        input: &str,
        width: u16,
        height: u16,
        resized: bool,
    ) -> io::Result<()> {
        if resized {
            queue!(stdout, Clear(ClearType::All))?;
            self.header_lines = [None, None, None];
            self.full_stats_lines = [None, None, None, None, None, None];
            self.compact_stats_lines = [None, None];
            self.footer_lines = [None, None, None];
            self.board_title_line = None;
            self.case_cache.clear();
        }

        if width < 78 || height < 24 {
            if resized {
                queue!(stdout, Clear(ClearType::All))?;
            }
            draw_line(
                stdout,
                2,
                2,
                "终端窗口太小。请至少调整到 78x24；112x30 以上能看到完整金额阶梯。",
                width,
                Color::Yellow,
                Color::Reset,
                true,
            )?;
            return Ok(());
        }

        let footer_y = height.saturating_sub(3);

        self.draw_header(stdout, game, width)?;
        self.draw_board(stdout, game, 2, 4)?;

        if width >= FULL_LAYOUT_WIDTH {
            self.draw_money_ladder(stdout, game, 76, 4)?;
            if footer_y > 24 {
                self.draw_stats(stdout, game, 76, 18, width)?;
            } else {
                self.draw_compact_stats(stdout, game, 76, 18, width)?;
            }
        } else {
            let stats_y = footer_y.saturating_sub(2);
            self.draw_compact_stats(stdout, game, 2, stats_y, width)?;
        }

        self.draw_footer(stdout, game, input, footer_y, width)
    }

    fn draw_header(
        &mut self,
        stdout: &mut Stdout,
        game: &Game,
        terminal_width: u16,
    ) -> io::Result<()> {
        draw_cached_line(
            stdout,
            2,
            0,
            "Deal or No Deal",
            terminal_width,
            Color::Yellow,
            Color::Reset,
            true,
            &mut self.header_lines[0],
        )?;
        draw_cached_line(
            stdout,
            2,
            1,
            &phase_line(game),
            terminal_width,
            Color::White,
            Color::Reset,
            false,
            &mut self.header_lines[1],
        )?;
        draw_cached_line(
            stdout,
            2,
            2,
            game.message(),
            terminal_width,
            Color::Cyan,
            Color::Reset,
            false,
            &mut self.header_lines[2],
        )
    }

    fn draw_board(&mut self, stdout: &mut Stdout, game: &Game, x: u16, y: u16) -> io::Result<()> {
        draw_cached_line(
            stdout,
            x,
            y - 1,
            "箱子区",
            x + CASE_WIDTH * BOARD_COLUMNS as u16,
            Color::White,
            Color::Reset,
            true,
            &mut self.board_title_line,
        )?;
        if self.case_cache.len() != game.cases().len() {
            self.case_cache = vec![None; game.cases().len()];
        }

        for (index, case) in game.cases().iter().enumerate() {
            let row = index / BOARD_COLUMNS;
            let column = index % BOARD_COLUMNS;
            let rect = Rect {
                x: x + column as u16 * (CASE_WIDTH + CASE_GAP_X),
                y: y + row as u16 * (CASE_HEIGHT + CASE_GAP_Y),
                width: CASE_WIDTH,
                height: CASE_HEIGHT,
            };

            self.hitboxes.push(Hitbox {
                rect,
                action: Action::Case(case.id),
            });
            draw_case(stdout, rect, case, &mut self.case_cache[index])?;
        }

        Ok(())
    }

    fn draw_money_ladder(
        &self,
        stdout: &mut Stdout,
        game: &Game,
        x: u16,
        y: u16,
    ) -> io::Result<()> {
        draw_text(
            stdout,
            x,
            y - 1,
            "金额阶梯：绿=大额 洋红=特大",
            Color::White,
            Color::Reset,
            true,
        )?;

        let opened_amounts = game.opened_amounts();
        let (left, right) = MONEY_AMOUNTS_CENTS.split_at(13);

        for row in 0..13 {
            draw_amount_entry(stdout, x, y + row as u16, left[row], &opened_amounts)?;
            draw_amount_entry(stdout, x + 24, y + row as u16, right[row], &opened_amounts)?;
        }

        Ok(())
    }

    fn draw_stats(
        &mut self,
        stdout: &mut Stdout,
        game: &Game,
        x: u16,
        y: u16,
        terminal_width: u16,
    ) -> io::Result<()> {
        draw_cached_line(
            stdout,
            x,
            y,
            "直观信息",
            terminal_width,
            Color::White,
            Color::Reset,
            true,
            &mut self.full_stats_lines[0],
        )?;

        let max_remaining_cents = game.max_remaining_cents().unwrap_or(0);
        let max_remaining = format_money(max_remaining_cents);
        let expected_value = format_money(game.expected_value_cents());
        let big_prizes = format!(
            "{}/{}",
            game.big_prizes_remaining(),
            game.total_big_prizes()
        );

        draw_cached_line(
            stdout,
            x,
            y + 1,
            &format!("最高未开: {max_remaining}"),
            terminal_width,
            color_for_money(max_remaining_cents),
            Color::Reset,
            amount_is_large(max_remaining_cents),
            &mut self.full_stats_lines[1],
        )?;
        draw_cached_line(
            stdout,
            x,
            y + 2,
            &format!("平均值:   {expected_value}"),
            terminal_width,
            Color::Yellow,
            Color::Reset,
            false,
            &mut self.full_stats_lines[2],
        )?;
        draw_cached_line(
            stdout,
            x,
            y + 3,
            &format!("大奖还剩: {big_prizes}"),
            terminal_width,
            Color::Magenta,
            Color::Reset,
            false,
            &mut self.full_stats_lines[3],
        )?;

        if let Some(last_opened) = game.last_opened() {
            let (fg, bg, bold) = opened_amount_style(last_opened.amount_cents);
            draw_cached_line(
                stdout,
                x,
                y + 4,
                &format!(
                    "刚打开:   #{:02} -> {}",
                    last_opened.case_id,
                    format_money(last_opened.amount_cents)
                ),
                terminal_width,
                fg,
                bg,
                bold,
                &mut self.full_stats_lines[4],
            )?;
        } else {
            draw_cached_line(
                stdout,
                x,
                y + 4,
                "",
                terminal_width,
                Color::Reset,
                Color::Reset,
                false,
                &mut self.full_stats_lines[4],
            )?;
        }

        if let GamePhase::BankerOffer { offer_cents } = game.phase() {
            let (fg, bg, bold) = offer_amount_style(offer_cents);
            draw_cached_line(
                stdout,
                x,
                y + 5,
                &format!("银行报价: {}", format_money(offer_cents)),
                terminal_width,
                fg,
                bg,
                bold,
                &mut self.full_stats_lines[5],
            )?;
        } else {
            draw_cached_line(
                stdout,
                x,
                y + 5,
                "",
                terminal_width,
                Color::Reset,
                Color::Reset,
                false,
                &mut self.full_stats_lines[5],
            )?;
        }

        Ok(())
    }

    fn draw_compact_stats(
        &mut self,
        stdout: &mut Stdout,
        game: &Game,
        x: u16,
        y: u16,
        terminal_width: u16,
    ) -> io::Result<()> {
        let max_remaining_cents = game.max_remaining_cents().unwrap_or(0);
        let max_remaining = format_money(max_remaining_cents);
        let expected_value = format_money(game.expected_value_cents());
        let big_prizes = format!(
            "{}/{}",
            game.big_prizes_remaining(),
            game.total_big_prizes()
        );

        draw_cached_line(
            stdout,
            x,
            y,
            &format!("最高: {max_remaining}   平均: {expected_value}   大奖: {big_prizes}"),
            terminal_width,
            color_for_money(max_remaining_cents),
            Color::Reset,
            true,
            &mut self.compact_stats_lines[0],
        )?;

        if let GamePhase::BankerOffer { offer_cents } = game.phase() {
            let (fg, bg, bold) = offer_amount_style(offer_cents);
            draw_cached_line(
                stdout,
                x,
                y + 1,
                &format!("银行报价: {}", format_money(offer_cents)),
                terminal_width,
                fg,
                bg,
                bold,
                &mut self.compact_stats_lines[1],
            )?;
        } else {
            draw_cached_line(
                stdout,
                x,
                y + 1,
                "",
                terminal_width,
                Color::Reset,
                Color::Reset,
                false,
                &mut self.compact_stats_lines[1],
            )?;
        }

        Ok(())
    }

    fn draw_footer(
        &mut self,
        stdout: &mut Stdout,
        game: &Game,
        input: &str,
        y: u16,
        terminal_width: u16,
    ) -> io::Result<()> {
        draw_cached_line(
            stdout,
            2,
            y,
            "O=已开 U=未开后揭示 MY=你的箱子 | A 揭示全部, R 重开, Q 退出",
            terminal_width,
            Color::DarkGrey,
            Color::Reset,
            false,
            &mut self.footer_lines[0],
        )?;

        match game.phase() {
            GamePhase::ChoosingPlayerCase | GamePhase::OpeningCases => {
                draw_cached_line(
                    stdout,
                    2,
                    y + 1,
                    &format!("当前输入箱号: {input}"),
                    terminal_width,
                    Color::White,
                    Color::Reset,
                    true,
                    &mut self.footer_lines[1],
                )?;
                draw_cached_line(
                    stdout,
                    2,
                    y + 2,
                    "",
                    terminal_width,
                    Color::Reset,
                    Color::Reset,
                    false,
                    &mut self.footer_lines[2],
                )?;
            }
            GamePhase::BankerOffer { .. } => {
                draw_cached_line(
                    stdout,
                    2,
                    y + 1,
                    "",
                    terminal_width,
                    Color::Reset,
                    Color::Reset,
                    false,
                    &mut self.footer_lines[1],
                )?;
                self.draw_button(stdout, 2, y + 1, "DEAL", Color::Green, Action::Deal)?;
                self.draw_button(stdout, 13, y + 1, "NO DEAL", Color::Red, Action::NoDeal)?;
                draw_cached_line(
                    stdout,
                    2,
                    y + 2,
                    "",
                    terminal_width,
                    Color::Reset,
                    Color::Reset,
                    false,
                    &mut self.footer_lines[2],
                )?;
            }
            GamePhase::Finished { .. } => {
                self.draw_finished_summary(stdout, game, 2, y + 1, terminal_width)?;
                if has_hidden_finished_cases(game) {
                    self.draw_button(
                        stdout,
                        43,
                        y + 1,
                        "REVEAL ALL",
                        Color::DarkMagenta,
                        Action::RevealAll,
                    )?;
                    self.draw_button(stdout, 59, y + 1, "RESTART", Color::Blue, Action::Restart)?;
                    self.draw_button(stdout, 73, y + 1, "QUIT", Color::DarkGrey, Action::Quit)?;
                } else {
                    self.draw_button(stdout, 43, y + 1, "RESTART", Color::Blue, Action::Restart)?;
                    self.draw_button(stdout, 57, y + 1, "QUIT", Color::DarkGrey, Action::Quit)?;
                }
            }
        }

        Ok(())
    }

    fn draw_finished_summary(
        &mut self,
        stdout: &mut Stdout,
        game: &Game,
        x: u16,
        y: u16,
        terminal_width: u16,
    ) -> io::Result<()> {
        if let GamePhase::Finished {
            prize_cents,
            accepted_offer_cents,
        } = game.phase()
        {
            let (fg, bg, bold) = offer_amount_style(prize_cents);
            let reveal_hint = if has_hidden_finished_cases(game) {
                " | A 揭示全部"
            } else {
                " | 全部已揭示"
            };
            let result = if accepted_offer_cents.is_some() {
                format!(
                    "最终奖金: {} (接受报价){reveal_hint}",
                    format_money(prize_cents)
                )
            } else {
                format!(
                    "最终奖金: {} (保留自己的箱子){reveal_hint}",
                    format_money(prize_cents)
                )
            };
            draw_cached_line(
                stdout,
                x,
                y,
                &result,
                terminal_width,
                fg,
                bg,
                bold,
                &mut self.footer_lines[1],
            )?;

            if let Some(player_case) = game.player_case() {
                let (fg, bg, bold) = offer_amount_style(player_case.amount_cents);
                draw_cached_line(
                    stdout,
                    x,
                    y + 1,
                    &format!(
                        "你的 #{:02} 箱子: {}",
                        player_case.id,
                        format_money(player_case.amount_cents)
                    ),
                    terminal_width,
                    fg,
                    bg,
                    bold,
                    &mut self.footer_lines[2],
                )?;
            }
        }

        Ok(())
    }

    fn draw_button(
        &mut self,
        stdout: &mut Stdout,
        x: u16,
        y: u16,
        label: &str,
        color: Color,
        action: Action,
    ) -> io::Result<()> {
        let text = format!("  {label}  ");
        let rect = Rect {
            x,
            y,
            width: text.len() as u16,
            height: 1,
        };
        self.hitboxes.push(Hitbox { rect, action });
        draw_text(stdout, x, y, &text, Color::White, color, true)
    }

    fn action_at(&self, x: u16, y: u16) -> Option<Action> {
        self.hitboxes
            .iter()
            .find(|hitbox| hitbox.rect.contains(x, y))
            .map(|hitbox| hitbox.action)
    }
}

fn handle_key(key: KeyEvent, game: &mut Game, input: &mut String) -> bool {
    match key.code {
        KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => return false,
        KeyCode::Char('r') | KeyCode::Char('R') => {
            *game = Game::new();
            input.clear();
        }
        KeyCode::Char('d') | KeyCode::Char('D')
            if matches!(game.phase(), GamePhase::BankerOffer { .. }) =>
        {
            game.accept_offer();
            input.clear();
        }
        KeyCode::Char('n') | KeyCode::Char('N')
            if matches!(game.phase(), GamePhase::BankerOffer { .. }) =>
        {
            game.reject_offer();
            input.clear();
        }
        KeyCode::Char('a') | KeyCode::Char('A')
            if matches!(game.phase(), GamePhase::Finished { .. }) =>
        {
            game.reveal_all_cases();
            input.clear();
        }
        KeyCode::Char(ch) if ch.is_ascii_digit() && accepts_case_input(game) => {
            if input.len() < 2 {
                input.push(ch);
            }
        }
        KeyCode::Backspace if accepts_case_input(game) => {
            input.pop();
        }
        KeyCode::Enter if accepts_case_input(game) => submit_case_input(game, input),
        _ => {}
    }

    true
}

fn handle_mouse(mouse: MouseEvent, ui: &Ui, game: &mut Game, input: &mut String) -> bool {
    let MouseEventKind::Down(MouseButton::Left) = mouse.kind else {
        return true;
    };

    let Some(action) = ui.action_at(mouse.column, mouse.row) else {
        return true;
    };

    match action {
        Action::Case(case_id) => {
            input.clear();
            game.select_case(case_id);
        }
        Action::Deal => game.accept_offer(),
        Action::NoDeal => game.reject_offer(),
        Action::RevealAll => game.reveal_all_cases(),
        Action::Restart => {
            *game = Game::new();
            input.clear();
        }
        Action::Quit => return false,
    }

    true
}

fn accepts_case_input(game: &Game) -> bool {
    matches!(
        game.phase(),
        GamePhase::ChoosingPlayerCase | GamePhase::OpeningCases
    )
}

fn has_hidden_finished_cases(game: &Game) -> bool {
    matches!(game.phase(), GamePhase::Finished { .. })
        && game
            .cases()
            .iter()
            .any(|case| matches!(case.state, CaseState::Available | CaseState::Player))
}

fn submit_case_input(game: &mut Game, input: &mut String) {
    if input.is_empty() {
        game.set_message("请输入箱子编号，或直接用鼠标点击箱子。");
        return;
    }

    match input.parse::<usize>() {
        Ok(case_id) => game.select_case(case_id),
        Err(_) => game.set_message("请输入有效的箱子编号。"),
    }

    input.clear();
}

fn phase_line(game: &Game) -> String {
    match game.phase() {
        GamePhase::ChoosingPlayerCase => "阶段：选择你的箱子".to_string(),
        GamePhase::OpeningCases => format!(
            "阶段：第 {} 轮开箱    本轮进度：{}/{}    还需打开：{}",
            game.round_number(),
            game.opened_this_round(),
            game.open_target(),
            game.remaining_to_open()
        ),
        GamePhase::BankerOffer { offer_cents } => {
            format!(
                "阶段：银行家报价    当前报价：{}",
                format_money(offer_cents)
            )
        }
        GamePhase::Finished { .. } => "阶段：游戏结束".to_string(),
    }
}

fn draw_case(
    stdout: &mut Stdout,
    rect: Rect,
    case: &Case,
    cache: &mut Option<CachedCase>,
) -> io::Result<()> {
    let next = CachedCase {
        rect,
        id: case.id,
        amount_cents: case.amount_cents,
        state: case.state,
    };

    if cache.as_ref() == Some(&next) {
        return Ok(());
    }

    let (fg, bg, label) = match case.state {
        CaseState::Available => (
            Color::White,
            Color::DarkBlue,
            format!("CASE {:02}", case.id),
        ),
        CaseState::Player => (Color::Black, Color::Yellow, format!("MY {:02}", case.id)),
        CaseState::Opened => {
            let (fg, bg, _) = opened_amount_style(case.amount_cents);
            (
                fg,
                bg,
                format!("O {}", format_compact_money(case.amount_cents)),
            )
        }
        CaseState::RevealedUnopened => {
            let (fg, bg, _) = revealed_unopened_style(case.amount_cents);
            (
                fg,
                bg,
                format!("U {}", format_compact_money(case.amount_cents)),
            )
        }
        CaseState::RevealedPlayer => {
            let (fg, bg, _) = revealed_player_style(case.amount_cents);
            (
                fg,
                bg,
                format!("MY {}", format_compact_money(case.amount_cents)),
            )
        }
    };

    let inner_width = rect.width.saturating_sub(2) as usize;
    let border = format!("+{}+", "-".repeat(inner_width));
    let middle = format!("|{}|", center_pad(&label, inner_width));

    draw_text(stdout, rect.x, rect.y, &border, fg, bg, false)?;
    draw_text(stdout, rect.x, rect.y + 1, &middle, fg, bg, true)?;
    draw_text(stdout, rect.x, rect.y + 2, &border, fg, bg, false)?;

    *cache = Some(next);

    Ok(())
}

fn draw_amount_entry(
    stdout: &mut Stdout,
    x: u16,
    y: u16,
    amount_cents: u64,
    opened_amounts: &[u64],
) -> io::Result<()> {
    let is_opened = opened_amounts.contains(&amount_cents);
    let status = if is_opened { "OUT" } else { "IN " };
    let color = amount_ladder_color(amount_cents, is_opened);
    let label = format!("{:<14} {status}", format_money(amount_cents));

    draw_text(
        stdout,
        x,
        y,
        &label,
        color,
        Color::Reset,
        amount_is_large(amount_cents),
    )
}

fn color_for_money(amount_cents: u64) -> Color {
    match money_band(amount_cents) {
        MoneyBand::Tiny => Color::Grey,
        MoneyBand::Small => Color::Cyan,
        MoneyBand::Medium => Color::Yellow,
        MoneyBand::Large => Color::Green,
        MoneyBand::Jackpot => Color::Magenta,
    }
}

fn amount_ladder_color(amount_cents: u64, is_opened: bool) -> Color {
    match (money_band(amount_cents), is_opened) {
        (MoneyBand::Jackpot, true) => Color::Red,
        (MoneyBand::Large, true) => Color::DarkYellow,
        (_, true) => Color::DarkGrey,
        _ => color_for_money(amount_cents),
    }
}

fn opened_amount_style(amount_cents: u64) -> (Color, Color, bool) {
    match money_band(amount_cents) {
        MoneyBand::Jackpot => (Color::White, Color::DarkRed, true),
        MoneyBand::Large => (Color::Black, Color::DarkYellow, true),
        MoneyBand::Medium => (Color::Yellow, Color::Black, false),
        _ => (Color::DarkGrey, Color::Black, false),
    }
}

fn revealed_unopened_style(amount_cents: u64) -> (Color, Color, bool) {
    match money_band(amount_cents) {
        MoneyBand::Jackpot => (Color::White, Color::DarkMagenta, true),
        MoneyBand::Large => (Color::Black, Color::Green, true),
        MoneyBand::Medium => (Color::Yellow, Color::DarkGrey, false),
        _ => (Color::White, Color::DarkGrey, false),
    }
}

fn revealed_player_style(amount_cents: u64) -> (Color, Color, bool) {
    match money_band(amount_cents) {
        MoneyBand::Jackpot => (Color::White, Color::DarkMagenta, true),
        MoneyBand::Large => (Color::Black, Color::Green, true),
        _ => (Color::Black, Color::Yellow, true),
    }
}

fn offer_amount_style(amount_cents: u64) -> (Color, Color, bool) {
    match money_band(amount_cents) {
        MoneyBand::Jackpot => (Color::White, Color::DarkMagenta, true),
        MoneyBand::Large => (Color::Black, Color::Green, true),
        MoneyBand::Medium => (Color::Yellow, Color::Reset, true),
        _ => (Color::White, Color::Reset, false),
    }
}

fn amount_is_large(amount_cents: u64) -> bool {
    matches!(
        money_band(amount_cents),
        MoneyBand::Large | MoneyBand::Jackpot
    )
}

fn center_pad(text: &str, width: usize) -> String {
    let text = if text.len() > width {
        &text[..width]
    } else {
        text
    };
    let total_padding = width.saturating_sub(text.len());
    let left_padding = total_padding / 2;
    let right_padding = total_padding - left_padding;

    format!(
        "{}{}{}",
        " ".repeat(left_padding),
        text,
        " ".repeat(right_padding)
    )
}

fn draw_text(
    stdout: &mut Stdout,
    x: u16,
    y: u16,
    text: &str,
    fg: Color,
    bg: Color,
    bold: bool,
) -> io::Result<()> {
    queue!(
        stdout,
        MoveTo(x, y),
        SetForegroundColor(fg),
        SetBackgroundColor(bg)
    )?;

    if bold {
        queue!(stdout, SetAttribute(Attribute::Bold))?;
    }

    queue!(
        stdout,
        Print(text),
        SetAttribute(Attribute::Reset),
        ResetColor
    )
}

fn draw_line(
    stdout: &mut Stdout,
    x: u16,
    y: u16,
    text: &str,
    _terminal_width: u16,
    fg: Color,
    bg: Color,
    bold: bool,
) -> io::Result<()> {
    queue!(
        stdout,
        MoveTo(x, y),
        SetForegroundColor(fg),
        SetBackgroundColor(bg)
    )?;

    if bold {
        queue!(stdout, SetAttribute(Attribute::Bold))?;
    }

    queue!(
        stdout,
        Print(text),
        SetAttribute(Attribute::Reset),
        ResetColor,
        Clear(ClearType::UntilNewLine)
    )
}

fn draw_cached_line(
    stdout: &mut Stdout,
    x: u16,
    y: u16,
    text: &str,
    terminal_width: u16,
    fg: Color,
    bg: Color,
    bold: bool,
    cache: &mut Option<CachedLine>,
) -> io::Result<()> {
    let next = CachedLine {
        x,
        text: text.to_string(),
        fg,
        bg,
        bold,
    };

    if cache.as_ref() == Some(&next) {
        return Ok(());
    }

    draw_line(stdout, x, y, text, terminal_width, fg, bg, bold)?;
    *cache = Some(next);

    Ok(())
}
