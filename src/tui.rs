use crate::{
    chat::{close_all, send_to_all, start_readers, Incoming, MAX_MESSAGE},
    data::{Message, Connection, User},
    client::join_server,
    server::create_server,
    server::vm_address,
    tui::ScreenStates::Main,
};
use crossterm::event::{self, Event, KeyCode, KeyEvent};
use local_ip_address::*;
use num::*;
use rand::{
    distr::{Distribution, SampleString},
    *,
};
use ratatui::{
    layout::*,
    style::Stylize,
    symbols::block,
    widgets::{Paragraph, Wrap},
};
use ratatui::{
    widgets::{Block, Borders},
    *,
};
use std::{
    option,
    path::absolute,
    str::FromStr,
    time::{Duration, Instant},
};
use whoami::*;
use x25519_dalek::*;
/*
       _______________________________________________
       |Username:_____        |           ip:_______
       |----------------------------------------------
       |
       |1. direct connection
       |2. groupe
       |                                     version
       -----------------------------------------------

       _______________________________________________
       |
       |
       |
       |
       |Message block
       |message block
       |---------------------------------------------
       | write messsage.
       -----------------------------------------------


       _______________________________________________
       |
       |
       |
       |                Waiting
       |                ?_ time | code:
       |
       |
       -----------------------------------------------

*/

const LOGO: [&str; 8] = [
    r" \`-.",
    r"  \  `.      __",
    r"   \   \___/ o`>",
    r"    `.        /",
    r"      `-.__.-'",
    r"        _||_",
    r"       |\__/|",
    r"       |____|",
];

#[derive(Default, PartialEq)]
pub enum ScreenStates {
    #[default]
    Main,
    Waiting,
    Messaging,
    Join,
}

#[derive(Default)]
pub struct App {
    should_quit: bool,
    screen: ScreenStates,
    messages: Vec<Message>,
    user: User,
    chat_option: i32,
    input: String,
    join_code: String,
    vm_port: String,
    vm_address: String,
    waiting_since: Option<Instant>,
    vm_status: String,
    join_ip: String,
    join_password: String,
    psk: String,
    join_field: i32,
    scroll: usize,
    join_status: String,
    join_result: Option<
        std::sync::mpsc::Receiver<std::result::Result<(String, Vec<Connection>), String>>,
    >,
    peers: Vec<Connection>,
    is_lead: bool,
    chat_peers: Option<std::sync::Arc<Vec<Connection>>>,
    incoming: Option<std::sync::mpsc::Receiver<Incoming>>,
}

impl App {
    pub fn get_pc_name() -> String {
        let username = whoami::username();
        let name = username.unwrap();
        name
    }

    pub fn get_ip() {
        //to do
        return;
    }

    pub fn inst() -> Self {
        Self {
            should_quit: false,
            screen: Main,
            messages: Vec::new(),
            user: User::default(),
            chat_option: 0,
            input: String::new(),
            join_code: String::new(),
            vm_port: String::new(),
            vm_address: String::new(),
            waiting_since: None,
            vm_status: String::new(),
            join_ip: String::new(),
            join_password: String::new(),
            psk: String::new(),
            join_field: 0,
            scroll: 0,
            join_status: String::new(),
            join_result: None,
            peers: Vec::new(),
            is_lead: false,
            chat_peers: None,
            incoming: None,
        }
    }

    /*
     * border around the whole page, returns the area inside it
     */
    fn render_border(&self, frame: &mut Frame) -> Rect {
        frame.render_widget(
            Block::new().borders(Borders::ALL).title(" VPidgeon "),
            frame.area(),
        );

        let layout_border = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints(vec![Constraint::Percentage((100))])
            .split(frame.area());

        layout_border[0]
    }

    fn render_logo(&self, frame: &mut Frame, area: Rect) {
        let mut width = 0;
        for line in LOGO {
            if line.len() > width {
                width = line.len();
            }
        }
        let width = width as u16;
        let height = LOGO.len() as u16;
        if area.width < width || area.height < height {
            return;
        }
        let logo_area = Rect::new(
            area.x + (area.width - width) / 2,
            area.y + (area.height - height) / 2,
            width,
            height,
        );

        let mut lines: Vec<ratatui::text::Line> = Vec::new();
        for line in LOGO {
            lines.push(ratatui::text::Line::from(line));
        }
        frame.render_widget(Paragraph::new(lines), logo_area);
    }

    fn render_main(&self, frame: &mut Frame) {
        let area = self.render_border(frame);

        /*
         * split the area in header, body, footer
         */
        let header = Constraint::Length((4));
        let footer = Constraint::Length((3));
        let body = Constraint::Min((0));

        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![header, body, footer])
            .split(area);

        /*
         * split the header in username on the left, ip on the right
         */
        let layout_header = Layout::default()
            .direction(Direction::Horizontal)
            .margin(1)
            .constraints(vec![Constraint::Min((0)), Constraint::Length((20))])
            .split(layout[0]);

        let layout_body = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Length((1)),
                Constraint::Length((3)),
                Constraint::Length((3)),
                Constraint::Length((3)),
                Constraint::Min((0)),
            ])
            .split(layout[1]);

        let header_string = String::from(
            String::from("Welcome to VPidgeon. Choose your chatting option\nUsername: ")
                + self.user.name.as_str(),
        );

        frame.render_widget(Block::new().borders(Borders::ALL), layout[0]);

        frame.render_widget(Paragraph::new(header_string), layout_header[0]);

        frame.render_widget(
            Paragraph::new(String::from("ip: ") + self.user.private_ip.to_string().as_str())
                .alignment(Alignment::Right),
            layout_header[1],
        );

        let block1 = Paragraph::new("1. Direct chat").block(Block::new().borders(Borders::ALL));
        frame.render_widget(
            if self.chat_option == 0 {
                block1.block(Block::new().borders(Borders::ALL).red())
            } else {
                block1
            },
            layout_body[1],
        );
        let block2 = Paragraph::new("2. Group chat").block(Block::new().borders(Borders::ALL));
        frame.render_widget(
            if self.chat_option == 1 {
                block2.block(Block::new().borders(Borders::ALL).red())
            } else {
                block2
            },
            layout_body[2],
        );

        let block3 = Paragraph::new("3. Join").block(Block::new().borders(Borders::ALL));
        frame.render_widget(
            if self.chat_option == 2 {
                block3.block(Block::new().borders(Borders::ALL).red())
            } else {
                block3
            },
            layout_body[3],
        );

        self.render_logo(frame, layout_body[4]);

        frame.render_widget(
            Paragraph::new("Version 0.0.1")
                .block(Block::new().borders(Borders::ALL))
                .alignment(Alignment::Right),
            layout[2],
        );
    }

    /*
     * copy of the dummy .env with the generated code, it is uploaded to the vm
     */
    fn write_vm_env(&self) -> std::result::Result<(), String> {
        let template = String::from(include_str!("../vm_env.template"));
        //option 0 is the direct chat, option 1 is the group chat
        let mut seconds = "100";
        let mut max_members = "20";
        if self.chat_option == 0 {
            seconds = "100";
            max_members = "2";
        }
        let vm_env = template
            .replace("CHANGE_ME", self.join_code.as_str())
            .replace("CHANGE_PORT", self.vm_port.as_str())
            .replace("CHANGE_TIMEOUT", seconds)
            .replace("CHANGE_MAX", max_members);
        let env_path = match crate::data::config_path("vm.env") {
            Ok(path) => path,
            Err(message) => {
                return Err(message);
            }
        };
        match std::fs::write(&env_path, vm_env) {
            Ok(_) => Ok(()),
            Err(err) => Err(String::from("Couldnt write vm.env: ") + err.to_string().as_str()),
        }
    }

    pub fn render_single(&self, frame: &mut Frame) {}
    pub fn render_group(&self, frame: &mut Frame) {}

    pub fn render_wainting(&self, frame: &mut Frame) {
        let area = self.render_border(frame);

        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![Constraint::Length((4)), Constraint::Min((0))])
            .split(area);

        /*
         * center the waiting text in the middle of the body
         */
        let layout_body = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Min((0)),
                Constraint::Length((5)),
                Constraint::Min((0)),
            ])
            .split(layout[1]);

        frame.render_widget(
            Paragraph::new(
                String::from("VPidgeon - Terminal Messaging app\nUsername: ")
                    + self.user.name.as_str(),
            )
            .block(Block::new().borders(Borders::ALL)),
            layout[0],
        );

        let seconds = match self.waiting_since {
            Some(waiting_since) => waiting_since.elapsed().as_secs(),
            _ => 0,
        };
        let time_string = format!("{:02}:{:02}", seconds / 60, seconds % 60);

        frame.render_widget(
            Paragraph::new(
                String::from("Waiting to create conection....\n")
                    + time_string.as_str()
                    + " | Connection code: "
                    + self.join_code.as_str()
                    + "\nServer ip:port: "
                    + self.vm_address.as_str()
                    + "\nPre-shared key: "
                    + self.psk.as_str()
                    + "\n"
                    + self.vm_status.as_str(),
            )
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            layout_body[1],
        );
    }

    pub fn render_join(&self, frame: &mut Frame) {
        let area = self.render_border(frame);

        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![
                Constraint::Length((4)),
                Constraint::Length((3)),
                Constraint::Length((3)),
                Constraint::Length((3)),
                Constraint::Length((3)),
                Constraint::Min((0)),
            ])
            .split(area);

        frame.render_widget(
            Paragraph::new(
                String::from("Join a chat. Write the server ip:port, the password and the pre-shared key\nUsername: ")
                    + self.user.name.as_str(),
            )
            .block(Block::new().borders(Borders::ALL)),
            layout[0],
        );

        let ip_block = Paragraph::new(self.join_ip.as_str())
            .block(Block::new().borders(Borders::ALL).title(" Server ip:port "));
        frame.render_widget(
            if self.join_field == 0 {
                ip_block.block(Block::new().borders(Borders::ALL).title(" Server ip:port ").red())
            } else {
                ip_block
            },
            layout[1],
        );

        let password_block = Paragraph::new(self.join_password.as_str())
            .block(Block::new().borders(Borders::ALL).title(" Password "));
        frame.render_widget(
            if self.join_field == 1 {
                password_block.block(Block::new().borders(Borders::ALL).title(" Password ").red())
            } else {
                password_block
            },
            layout[2],
        );

        let psk_block = Paragraph::new(self.psk.as_str())
            .block(Block::new().borders(Borders::ALL).title(" Pre-shared key "));
        frame.render_widget(
            if self.join_field == 2 {
                psk_block.block(
                    Block::new()
                        .borders(Borders::ALL)
                        .title(" Pre-shared key ")
                        .red(),
                )
            } else {
                psk_block
            },
            layout[3],
        );

        frame.render_widget(
            Paragraph::new(
                String::from(self.join_status.as_str())
                    + "\nTab: switch field | Enter: join | Esc: back",
            )
            .wrap(Wrap { trim: true }),
            layout[4],
        );

        if self.join_field == 0 {
            frame.set_cursor_position((
                layout[1].x + 1 + self.join_ip.chars().count() as u16,
                layout[1].y + 1,
            ));
        } else if self.join_field == 1 {
            frame.set_cursor_position((
                layout[2].x + 1 + self.join_password.chars().count() as u16,
                layout[2].y + 1,
            ));
        } else {
            frame.set_cursor_position((
                layout[3].x + 1 + self.psk.chars().count() as u16,
                layout[3].y + 1,
            ));
        }
    }

    fn wrap_text(text: &str, width: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut current = String::new();
        let mut count = 0;
        for character in text.chars() {
            if count == width {
                lines.push(current);
                current = String::new();
                count = 0;
            }
            current.push(character);
            count = count + 1;
        }
        lines.push(current);
        lines
    }

    pub fn render_messaging(&self, frame: &mut Frame) {
        let area = self.render_border(frame);

        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints(vec![Constraint::Min((0)), Constraint::Length((3))])
            .split(area);

        let width = layout[0].width.saturating_sub(2) as usize;
        let visible = layout[0].height.saturating_sub(2) as usize;

        let end = self.messages.len().saturating_sub(self.scroll);

        let mut lines: Vec<ratatui::text::Line> = Vec::new();
        for message in self.messages[..end].iter() {
            let text = message.sender.name.clone() + ": " + message.content.as_str();
            let parts = App::wrap_text(text.as_str(), width);
            for part in parts {
                if message.sender.name == self.user.name {
                    lines.push(ratatui::text::Line::from(part).right_aligned().green());
                } else {
                    lines.push(ratatui::text::Line::from(part));
                }
            }
        }

        let start = lines.len().saturating_sub(visible);
        let shown: Vec<ratatui::text::Line> = lines[start..].to_vec();

        let mut title = String::from(" Messages ");
        if self.scroll > 0 {
            title = String::from(" Messages (scrolled up, Down goes back) ");
        }

        frame.render_widget(
            Paragraph::new(shown).block(Block::new().borders(Borders::ALL).title(title)),
            layout[0],
        );

        frame.render_widget(
            Paragraph::new(self.input.as_str()).block(
                Block::new()
                    .borders(Borders::ALL)
                    .title(" Write message | Enter: send | Up/Down: scroll | Esc: back "),
            ),
            layout[1],
        );

        frame.set_cursor_position((
            layout[1].x + 1 + self.input.chars().count() as u16,
            layout[1].y + 1,
        ));
    }

    pub fn run_main(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        loop {
            terminal.draw(|frame| self.render_main(frame))?;
            let key_event = event::read().unwrap().as_key_press_event();

            let key_code: KeyCode;
            match key_event {
                Some(key_event) => {
                    //print!("{:?}", key_event);
                    key_code = key_event.code;
                }
                _ => {
                    key_code = KeyCode::Null;
                    //print!("do nothing, no key recorded");
                }
            }

            //stop the app
            if key_code == KeyCode::Esc {
                self.should_quit = true;
                return Ok(());
            }
            match key_code {
                KeyCode::Down => {
                    self.chat_option = (self.chat_option + 1) % 3;
                    //print!("pressed down {} ", self.chat_option);
                }
                KeyCode::Up => {
                    //println!("before up {}\n", self.chat_option);
                    self.chat_option = (self.chat_option - 1 + 3) % 3;
                    //println!("pressed up {}\n", self.chat_option);
                }
                KeyCode::Enter => {
                    self.screen = ScreenStates::Waiting;
                    match self.chat_option {
                        0 => {
                            terminal.clear();
                            self.screen = ScreenStates::Waiting;
                            return Ok(());
                            //terminal.draw(|frame| self.render_single(frame))?;
                        }
                        1 => {
                            terminal.clear();
                            self.screen = ScreenStates::Waiting;
                            return Ok(());
                            //terminal.draw(|frame| self.render_group(frame))?;
                        }
                        2 => {
                            terminal.clear();
                            self.screen = ScreenStates::Join;
                            return Ok(());
                            //terminal.draw(|frame| self.render_wainting(frame))?;
                        }
                        _ => {
                            print!("")
                        }
                    }
                }
                _ => {}
            }
        }
    }
    pub fn run_waiting(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        self.join_code = rand::distr::Alphabetic.sample_string(&mut rand::rng(), 5);
        self.psk = rand::distr::Alphanumeric.sample_string(&mut rand::rng(), 26);
        self.vm_port = rand::random_range(20000..30000).to_string();
        self.vm_address = String::new();
        self.waiting_since = Some(Instant::now());
        //draw once before connecting, because create_server blocks until it ends
        self.vm_status = String::from("Starting the server on the VM...");
        terminal.draw(|frame| self.render_wainting(frame))?;
        //option 2 is Join, the joiner has no vm to start
        if self.chat_option == 2 {
            self.vm_status = String::new();
        } else {
            let started = match vm_address(self.vm_port.as_str()) {
                Ok(address) => {
                    self.vm_address = address;
                    terminal.draw(|frame| self.render_wainting(frame))?;
                    match self.write_vm_env() {
                        Ok(_) => create_server(),
                        Err(message) => Err(message),
                    }
                }
                Err(message) => Err(message),
            };
            match started {
                Ok(message) => {
                    self.vm_status = message + ", waiting for the other peers...";
                    let (sender, receiver) = std::sync::mpsc::channel();
                    let address = self.vm_address.clone();
                    let code = self.join_code.clone();
                    let psk = self.psk.clone();
                    self.is_lead = true;
                    std::thread::spawn(move || {
                        let result = join_server(address.as_str(), code.as_str(), psk.as_str());
                        let _ = sender.send(result);
                    });
                    self.join_result = Some(receiver);
                }
                Err(message) => {
                    self.vm_status = message;
                }
            }
        }
        loop {
            terminal.draw(|frame| self.render_wainting(frame))?;
            match self.poll_join() {
                Some(message) => {
                    self.vm_status = message;
                    if !self.peers.is_empty() {
                        self.open_chat();
                        self.screen = ScreenStates::Messaging;
                        return Ok(());
                    }
                }
                None => {}
            }
            let key_code: KeyCode;
            //wait at most half a second for a key, so the timer keeps moving
            if event::poll(Duration::from_millis(500))? {
                let key_event = event::read().unwrap().as_key_press_event();
                match key_event {
                    Some(key_event) => {
                        //print!("RECORD EVENT HERE {:?}\n", key_event);
                        key_code = key_event.code;
                    }
                    _ => {
                        key_code = KeyCode::Null;
                        //print!("do nothing, no key recorded");
                    }
                }
            } else {
                key_code = KeyCode::Null;
            }
            match key_code {
                KeyCode::Esc => {
                    self.join_result = None;
                    self.peers.clear();
                    self.screen = ScreenStates::Main;
                    return Ok(());
                }
                //no connection yet, Enter opens the messaging page to test it
                KeyCode::Enter => {
                    self.screen = ScreenStates::Messaging;
                    return Ok(());
                }
                _ => {
                    print!("");
                }
            }
        }
    }
    fn poll_join(&mut self) -> Option<String> {
        let mut answer = None;
        match &self.join_result {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => {
                    answer = Some(result);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    answer = Some(Err(String::from("The connection thread stopped")));
                }
                Err(_) => {}
            },
            None => {}
        }
        match answer {
            Some(result) => {
                self.join_result = None;
                match result {
                    Ok((message, peers)) => {
                        self.peers = peers;
                        Some(message)
                    }
                    Err(message) => Some(message),
                }
            }
            None => None,
        }
    }
    pub fn run_join(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        loop {
            terminal.draw(|frame| self.render_join(frame))?;

            match self.poll_join() {
                Some(message) => {
                    self.join_status = message;
                    if !self.peers.is_empty() {
                        self.open_chat();
                        self.screen = ScreenStates::Messaging;
                        return Ok(());
                    }
                }
                None => {}
            }

            let key_code: KeyCode;
            if event::poll(Duration::from_millis(500))? {
                let key_event = event::read().unwrap().as_key_press_event();
                match key_event {
                    Some(key_event) => {
                        key_code = key_event.code;
                    }
                    _ => {
                        key_code = KeyCode::Null;
                    }
                }
            } else {
                key_code = KeyCode::Null;
            }

            let joining = self.join_result.is_some();
            match key_code {
                KeyCode::Esc => {
                    self.join_result = None;
                    self.peers.clear();
                    self.screen = ScreenStates::Main;
                    return Ok(());
                }
                KeyCode::Tab | KeyCode::Up | KeyCode::Down => {
                    self.join_field = (self.join_field + 1) % 3;
                }
                KeyCode::Char(character) => {
                    if !joining {
                        if self.join_field == 0 {
                            self.join_ip.push(character);
                        } else if self.join_field == 1 {
                            self.join_password.push(character);
                        } else {
                            self.psk.push(character);
                        }
                    }
                }
                KeyCode::Backspace => {
                    if !joining {
                        if self.join_field == 0 {
                            self.join_ip.pop();
                        } else if self.join_field == 1 {
                            self.join_password.pop();
                        } else {
                            self.psk.pop();
                        }
                    }
                }
                KeyCode::Enter => {
                    if !joining {
                        if self.join_ip.is_empty()
                            || self.join_password.is_empty()
                            || self.psk.is_empty()
                        {
                            self.join_status =
                                String::from("Fill the ip, the password and the pre-shared key");
                        } else if !self.join_ip.contains(":") {
                            self.join_status =
                                String::from("Write the port too, like 34.1.2.3:27413");
                        } else {
                            let (sender, receiver) = std::sync::mpsc::channel();
                            let ip = self.join_ip.clone();
                            let password = self.join_password.clone();
                            let psk = self.psk.clone();
                            self.is_lead = false;
                            std::thread::spawn(move || {
                                let result = join_server(ip.as_str(), password.as_str(), psk.as_str());
                                let _ = sender.send(result);
                            });
                            self.join_result = Some(receiver);
                            self.join_status =
                                String::from("Connected, waiting for the other peers...");
                        }
                    }
                }
                _ => {}
            }
        }
    }
    /*
     * the handshake is done, the peers are kept in an Arc so the reader threads can share them
     */
    fn open_chat(&mut self) {
        let peers = std::sync::Arc::new(std::mem::take(&mut self.peers));
        let (sender, receiver) = std::sync::mpsc::channel();
        start_readers(&peers, self.is_lead, sender);
        self.chat_peers = Some(peers);
        self.incoming = Some(receiver);
        self.messages.clear();
        self.scroll = 0;
        self.input.clear();
    }

    fn close_chat(&mut self) {
        match &self.chat_peers {
            Some(peers) => close_all(peers),
            None => {}
        }
        self.chat_peers = None;
        self.incoming = None;
        self.messages.clear();
    }

    fn add_message(&mut self, name: String, content: String) {
        let mut sender = User::default();
        sender.name = name;
        self.messages.push(Message {
            sender,
            reply_to: None,
            content,
        });
    }

    pub fn run_messaging(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        loop {
            terminal.draw(|frame| self.render_messaging(frame))?;

            //messages from the other peers
            let mut received: Vec<Incoming> = Vec::new();
            match &self.incoming {
                Some(receiver) => {
                    while let Ok(item) = receiver.try_recv() {
                        received.push(item);
                    }
                }
                None => {}
            }
            for item in received {
                self.add_message(item.name, item.content);
            }

            let key_code: KeyCode;
            //wait at most a bit for a key, so the new messages are shown
            if event::poll(Duration::from_millis(100))? {
                let key_event = event::read().unwrap().as_key_press_event();
                match key_event {
                    Some(key_event) => {
                        key_code = key_event.code;
                    }
                    _ => {
                        key_code = KeyCode::Null;
                    }
                }
            } else {
                key_code = KeyCode::Null;
            }
            match key_code {
                KeyCode::Esc => {
                    self.close_chat();
                    self.screen = ScreenStates::Main;
                    return Ok(());
                }
                KeyCode::Char(character) => {
                    if self.input.chars().count() < MAX_MESSAGE {
                        self.input.push(character);
                    }
                }
                KeyCode::Backspace => {
                    self.input.pop();
                }
                KeyCode::Up => {
                    if self.scroll + 1 < self.messages.len() {
                        self.scroll = self.scroll + 1;
                    }
                }
                KeyCode::Down => {
                    if self.scroll > 0 {
                        self.scroll = self.scroll - 1;
                    }
                }
                KeyCode::Enter => {
                    if !self.input.is_empty() {
                        let text = self.input.clone();
                        self.input.clear();
                        self.scroll = 0;
                        self.add_message(self.user.name.clone(), text.clone());

                        let mut errors: Vec<String> = Vec::new();
                        match &self.chat_peers {
                            Some(peers) => {
                                errors = send_to_all(peers, None, self.user.name.as_str(), text.as_str());
                            }
                            None => {}
                        }
                        for error in errors {
                            self.add_message(String::from("system"), error);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> std::io::Result<()> {
        loop {
            if self.should_quit {
                break;
            }
            match self.screen {
                ScreenStates::Main => self.run_main(terminal)?,
                ScreenStates::Waiting => self.run_waiting(terminal)?,
                ScreenStates::Messaging => self.run_messaging(terminal)?,
                ScreenStates::Join => self.run_join(terminal)?,
            }
        }
        Ok(())
    }
}
