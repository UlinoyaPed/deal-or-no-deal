mod game;
mod money;
mod ui;

use game::Game;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    ui::run(Game::new())?;
    Ok(())
}
