//! Punto de entrada. La app se arma en [`app::run`].

mod app;
mod bench;
mod input;
mod pages;
mod theme;
mod ui;
mod window;

fn main() {
    app::run();
}
