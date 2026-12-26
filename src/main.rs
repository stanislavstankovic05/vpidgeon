use std::net;
use std::net::Ipv4Addr;
use std::thread;

use crate::data::User;
use crate::tui::App;
mod chat;
mod client;
mod cripto;
pub mod data;
mod gui;
mod server;
#[cfg(test)]
mod tests;
mod tui;
fn main() {
    // let mut user: data::User = User {
    //     private_ip: (Ipv4Addr::new(0, 0, 0, 0)),
    //     public_ip: (Ipv4Addr::new(0, 0, 0, 0)),
    // };

    //    user.instance_user();

    if std::env::args().any(|argument| argument == "--gui") {
        match gui::run() {
            Ok(_) => {}
            Err(err) => println!("Couldnt open the window: {}", err),
        }
    } else {
        ratatui::run(|terminal| App::inst().run(terminal));
    }
}
