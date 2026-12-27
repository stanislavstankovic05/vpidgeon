use crate::chat::{Incoming, MAX_MESSAGE, close_all, send_to_all, start_readers};
use crate::client::join_server;
use crate::data::{ChatMessage, Connection, Message, User};
use crate::server::{host_chat, vm_address};
use crate::tui::ScreenStates;
use ::image::imageops::FilterType;
use iced::widget::{
    Row, button, canvas, column, container, image, row, scrollable, stack, text, text_input,
};
use iced::{
    Border, Center, Color, ContentFit, Element, Fill, Font, Length, Point, Rectangle, Renderer,
    Size, Subscription, Task, Theme, color, mouse,
};
use rand::distr::SampleString;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

const WOOD: Color = color!(0x2a1b12);
const WOOD_LINE: Color = color!(0x1c110a);
const GOLD: Color = color!(0xc9a24b);
const CREAM: Color = color!(0xf0e3c4);
const WINE: Color = color!(0x7a1f24);
const PAPER: Color = color!(0xf7e9cf);
const INK: Color = color!(0x33231a);

type JoinResult = std::result::Result<(String, Vec<Connection>), String>;

#[derive(Debug, Clone)]
pub enum Action {
    DirectChat,
    GroupChat,
    OpenJoin,
    AddressChanged(String),
    CodeChanged(String),
    KeyChanged(String),
    Join,
    Copy(String),
    InputChanged(String),
    Send,
    Back,
    Tick,
}

pub struct Gui {
    pub screen: ScreenStates,
    pub user: User,
    pub logo: image::Handle,
    pub scroll: Vec<image::Handle>,
    pub port: String,
    pub max_members: String,
    pub address: String,
    pub code: String,
    pub psk: String,
    pub status: String,
    pub waiting_since: Instant,
    pub is_lead: bool,
    pub join_result: Option<Receiver<JoinResult>>,
    pub peers: Option<Arc<Vec<Connection>>>,
    pub incoming: Option<Receiver<Incoming>>,
    pub messages: Vec<ChatMessage>,
    pub input: String,
}

pub fn run() -> iced::Result {
    iced::application(Gui::new, Gui::update, Gui::view)
        .title("VPidgeon")
        .theme(Gui::theme)
        .subscription(Gui::subscription)
        .window_size((520.0, 640.0))
        .run()
}

impl Gui {
    pub fn new() -> Self {
        Self {
            screen: ScreenStates::Main,
            user: User::default(),
            logo: image::Handle::from_bytes(include_bytes!("../assets/avatar.png").as_slice()),
            scroll: cut_scroll(),
            port: String::new(),
            max_members: String::new(),
            address: String::new(),
            code: String::new(),
            psk: String::new(),
            status: String::new(),
            waiting_since: Instant::now(),
            is_lead: false,
            join_result: None,
            peers: None,
            incoming: None,
            messages: Vec::new(),
            input: String::new(),
        }
    }

    pub fn theme(&self) -> Theme {
        Theme::custom(
            "Medieval",
            iced::theme::Palette {
                background: WOOD,
                text: CREAM,
                primary: GOLD,
                success: color!(0x4f6b3a),
                warning: GOLD,
                danger: WINE,
            },
        )
    }

    pub fn subscription(&self) -> Subscription<Action> {
        iced::time::every(Duration::from_millis(100)).map(|_| Action::Tick)
    }

    pub fn update(&mut self, action: Action) -> Task<Action> {
        match action {
            Action::DirectChat => self.start_chat("2"),
            Action::GroupChat => self.start_chat("20"),
            Action::OpenJoin => self.open_join(),
            Action::AddressChanged(value) => self.address = value,
            Action::CodeChanged(value) => self.code = value,
            Action::KeyChanged(value) => self.psk = value,
            Action::Join => self.join_chat(),
            Action::Copy(value) => return iced::clipboard::write(value),
            Action::InputChanged(value) => {
                if value.chars().count() <= MAX_MESSAGE {
                    self.input = value;
                }
            }
            Action::Send => self.send_message(),
            Action::Back => self.go_back(),
            Action::Tick => {
                self.check_join();
                self.check_messages();
            }
        }
        Task::none()
    }

    fn start_chat(&mut self, max_members: &str) {
        self.max_members = String::from(max_members);
        self.port = rand::random_range(20000..30000).to_string();
        self.code = rand::distr::Alphabetic.sample_string(&mut rand::rng(), 5);
        self.psk = rand::distr::Alphanumeric.sample_string(&mut rand::rng(), 26);
        self.waiting_since = Instant::now();
        self.is_lead = true;
        self.screen = ScreenStates::Waiting;
        match vm_address(self.port.as_str()) {
            Ok(address) => self.address = address,
            Err(message) => {
                self.address = String::new();
                self.status = message;
                return;
            }
        }
        self.start_connection();
    }

    fn open_join(&mut self) {
        self.address = String::new();
        self.code = String::new();
        self.psk = String::new();
        self.status = String::new();
        self.is_lead = false;
        self.screen = ScreenStates::Join;
    }

    fn join_chat(&mut self) {
        if self.join_result.is_some() {
            return;
        }
        if self.address.is_empty() || self.code.is_empty() || self.psk.is_empty() {
            self.status = String::from("Fill the address, the code and the pre-shared key");
            return;
        }
        if !self.address.contains(":") {
            self.status = String::from("Write the port too, like xx.xx.xx.xx:xxxxx");
            return;
        }
        self.start_connection();
    }

    fn start_connection(&mut self) {
        self.status = String::from("Waiting for the other peers...");

        let (sender, receiver) = channel();
        let is_lead = self.is_lead;
        let port = self.port.clone();
        let max_members = self.max_members.clone();
        let address = String::from(self.address.trim());
        let code = String::from(self.code.trim());
        let psk = String::from(self.psk.trim());
        std::thread::spawn(move || {
            let result = if is_lead {
                host_chat(
                    port.as_str(),
                    code.as_str(),
                    psk.as_str(),
                    max_members.as_str(),
                )
            } else {
                join_server(address.as_str(), code.as_str(), psk.as_str())
            };
            let _ = sender.send(result);
        });
        self.join_result = Some(receiver);
    }

    fn check_join(&mut self) {
        let result = match &self.join_result {
            Some(receiver) => match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    Err(String::from("The connection thread stopped"))
                }
            },
            None => return,
        };
        self.join_result = None;
        match result {
            Ok((message, peers)) => {
                self.status = message;
                if !peers.is_empty() {
                    self.open_chat(peers);
                }
            }
            Err(message) => self.status = message,
        }
    }

    pub fn open_chat(&mut self, peers: Vec<Connection>) {
        let peers = Arc::new(peers);
        let (sender, receiver) = channel();
        start_readers(&peers, self.is_lead, sender);
        self.peers = Some(peers);
        self.incoming = Some(receiver);
        self.messages.clear();
        self.input.clear();
        self.screen = ScreenStates::Messaging;
    }

    fn check_messages(&mut self) {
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
            self.add_message(item.name, item.content, false);
        }
    }

    fn send_message(&mut self) {
        if self.input.trim().is_empty() {
            return;
        }
        let content = std::mem::take(&mut self.input);
        let name = self.user.name.clone();
        let errors = match &self.peers {
            Some(peers) => send_to_all(peers, None, name.as_str(), content.as_str()),
            None => Vec::new(),
        };
        self.add_message(name, content, true);
        for error in errors {
            self.add_message(String::from("system"), error, false);
        }
    }

    fn add_message(&mut self, name: String, content: String, mine: bool) {
        let mut sender = self.user.clone();
        sender.name = name;
        let message = Message {
            sender,
            reply_to: None,
            content,
        };
        self.messages.push(ChatMessage { message, mine });
    }

    fn go_back(&mut self) {
        match &self.peers {
            Some(peers) => close_all(peers),
            None => {}
        }
        self.peers = None;
        self.incoming = None;
        self.join_result = None;
        self.messages.clear();
        self.screen = ScreenStates::Main;
    }

    pub fn view(&self) -> Element<'_, Action> {
        let page = match self.screen {
            ScreenStates::Main => self.render_main(),
            ScreenStates::Waiting => self.render_waiting(),
            ScreenStates::Join => self.render_join(),
            ScreenStates::Messaging => self.render_chat(),
        };
        stack![
            canvas(Wall).width(Fill).height(Fill),
            container(page).padding(34).center(Fill),
        ]
        .into()
    }

    fn render_main(&self) -> Element<'_, Action> {
        column![
            image(self.logo.clone())
                .width(220)
                .height(220)
                .filter_method(image::FilterMethod::Nearest),
            text("VPidgeon").size(44).color(GOLD),
            text(String::from("Username: ") + self.user.name.as_str()),
            big_button("Direct chat", Action::DirectChat),
            big_button("Group chat", Action::GroupChat),
            big_button("Join", Action::OpenJoin),
        ]
        .spacing(14)
        .align_x(Center)
        .into()
    }

    fn render_waiting(&self) -> Element<'_, Action> {
        let mut time = String::new();
        if self.join_result.is_some() {
            let seconds = self.waiting_since.elapsed().as_secs();
            time = format!("{:02}:{:02}", seconds / 60, seconds % 60);
        }
        column![
            text("Send these to the others").size(28).color(GOLD),
            scroll(
                &self.scroll,
                column![
                    copy_row("Server ip:port", self.address.as_str()),
                    copy_row("Code", self.code.as_str()),
                    copy_row("Pre-shared key", self.psk.as_str()),
                ]
                .spacing(18)
                .into()
            ),
            text(time).size(28),
            text(self.status.as_str()).center(),
            small_button("Back", Action::Back),
        ]
        .spacing(18)
        .align_x(Center)
        .into()
    }

    fn render_join(&self) -> Element<'_, Action> {
        column![
            text("Join a chat").size(28).color(GOLD),
            text_input("Server ip:port", self.address.as_str())
                .on_input(Action::AddressChanged)
                .on_submit(Action::Join)
                .font(Font::MONOSPACE)
                .style(paper_input)
                .padding(12),
            text_input("Code", self.code.as_str())
                .on_input(Action::CodeChanged)
                .on_submit(Action::Join)
                .font(Font::MONOSPACE)
                .style(paper_input)
                .padding(12),
            text_input("Pre-shared key", self.psk.as_str())
                .on_input(Action::KeyChanged)
                .on_submit(Action::Join)
                .font(Font::MONOSPACE)
                .style(paper_input)
                .padding(12),
            big_button("Join", Action::Join),
            text(self.status.as_str()).center(),
            small_button("Back", Action::Back),
        ]
        .spacing(14)
        .align_x(Center)
        .into()
    }

    fn render_chat(&self) -> Element<'_, Action> {
        let mut list = column![].spacing(12).width(Fill);
        for chat_message in &self.messages {
            list = list.push(render_message(
                &self.scroll,
                &chat_message.message,
                chat_message.mine,
            ));
        }
        column![
            row![
                text("Messages").size(28).color(GOLD).width(Fill),
                small_button("Leave", Action::Back),
            ]
            .align_y(Center),
            scrollable(list)
                .anchor_bottom()
                .spacing(8)
                .height(Fill)
                .width(Fill),
            row![
                text_input("Write a message", self.input.as_str())
                    .on_input(Action::InputChanged)
                    .on_submit(Action::Send)
                    .style(paper_input)
                    .padding(12),
                button("Send")
                    .on_press(Action::Send)
                    .style(wax_button)
                    .padding(12),
            ]
            .spacing(8),
        ]
        .spacing(14)
        .into()
    }
}

fn big_button(label: &str, action: Action) -> Element<'_, Action> {
    button(text(label).size(20).width(Fill).center())
        .on_press(action)
        .style(wax_button)
        .padding(12)
        .width(300)
        .into()
}

fn small_button(label: &str, action: Action) -> Element<'_, Action> {
    button(label).on_press(action).style(wax_button).into()
}

fn copy_row<'a>(label: &'a str, value: &'a str) -> Element<'a, Action> {
    row![
        column![
            text(label).size(14).color(WINE),
            text(value).size(16).font(Font::MONOSPACE).color(INK),
        ]
        .width(Fill),
        small_button("Copy", Action::Copy(String::from(value))),
    ]
    .align_y(Center)
    .into()
}

fn render_message<'a>(
    pieces: &[image::Handle],
    message: &'a Message,
    mine: bool,
) -> Element<'a, Action> {
    if message.sender.name == "system" && !mine {
        return container(text(message.content.as_str()).size(14))
            .center_x(Fill)
            .into();
    }
    if mine {
        let letter = scroll(pieces, letter_text(message));
        return container(container(letter).max_width(340))
            .align_right(Fill)
            .into();
    }
    let letter = scroll(
        pieces,
        column![
            text(message.sender.name.as_str()).size(14).color(WINE),
            letter_text(message),
        ]
        .spacing(2)
        .into(),
    );
    container(container(letter).max_width(340))
        .align_left(Fill)
        .into()
}

fn letter_text(message: &Message) -> Element<'_, Action> {
    text(message.content.as_str())
        .color(INK)
        .wrapping(text::Wrapping::WordOrGlyph)
        .into()
}

fn cut_scroll() -> Vec<image::Handle> {
    let sprite = ::image::load_from_memory(include_bytes!("../assets/scroll.png")).unwrap();
    let mut pieces: Vec<image::Handle> = Vec::new();
    for (y, rows, height) in [(0, 14, 28), (14, 4, 400), (18, 14, 28)] {
        for (x, columns, width) in [(0, 10, 20), (10, 12, 400), (22, 10, 20)] {
            let piece = sprite
                .crop_imm(x, y, columns, rows)
                .resize_exact(width, height, FilterType::Nearest)
                .to_rgba8();
            pieces.push(image::Handle::from_rgba(width, height, piece.into_raw()));
        }
    }
    pieces
}

fn scroll<'a>(pieces: &[image::Handle], content: Element<'a, Action>) -> Element<'a, Action> {
    let background = column![
        scroll_row(&pieces[0..3], Length::Fixed(28.0)),
        scroll_row(&pieces[3..6], Fill),
        scroll_row(&pieces[6..9], Length::Fixed(28.0)),
    ];
    let paper = container(container("").width(Fill).height(Fill).style(paper_color));
    stack![container(content).padding([26.0, 24.0])]
        .push_under(background)
        .push_under(paper.padding([4.0, 10.0]))
        .into()
}

fn paper_color(_theme: &Theme) -> container::Style {
    container::background(PAPER)
}

fn scroll_row<'a>(pieces: &[image::Handle], height: Length) -> Row<'a, Action> {
    row![
        scroll_piece(&pieces[0], Length::Fixed(20.0), height),
        scroll_piece(&pieces[1], Fill, height),
        scroll_piece(&pieces[2], Length::Fixed(20.0), height),
    ]
}

fn scroll_piece<'a>(piece: &image::Handle, width: Length, height: Length) -> Element<'a, Action> {
    image(piece.clone())
        .filter_method(image::FilterMethod::Nearest)
        .content_fit(ContentFit::Fill)
        .width(width)
        .height(height)
        .into()
}

fn wax_button(_theme: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered => color!(0x96292f),
        button::Status::Pressed => color!(0x5c1519),
        _ => WINE,
    };
    button::Style {
        background: Some(background.into()),
        text_color: CREAM,
        border: Border {
            color: GOLD,
            width: 1.5,
            radius: 3.0.into(),
        },
        ..button::Style::default()
    }
}

fn paper_input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let width = match status {
        text_input::Status::Focused { .. } => 2.5,
        _ => 1.5,
    };
    text_input::Style {
        background: CREAM.into(),
        border: Border {
            color: GOLD,
            width,
            radius: 3.0.into(),
        },
        value: INK,
        placeholder: color!(0x8a7560),
        ..text_input::default(theme, status)
    }
}

struct Wall;

impl canvas::Program<Action> for Wall {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let mut y = 64.0;
        while y < bounds.height {
            frame.fill_rectangle(Point::new(0.0, y), Size::new(bounds.width, 2.0), WOOD_LINE);
            y = y + 64.0;
        }

        for (gap, width) in [(10.0, 2.5), (16.0, 1.0)] {
            let border = canvas::Path::rectangle(
                Point::new(gap, gap),
                Size::new(bounds.width - gap * 2.0, bounds.height - gap * 2.0),
            );
            let gold = canvas::Stroke::default().with_color(GOLD).with_width(width);
            frame.stroke(&border, gold);
        }
        for x in [13.0, bounds.width - 13.0] {
            for y in [13.0, bounds.height - 13.0] {
                let corner = canvas::Path::circle(Point::new(x, y), 7.0);
                frame.fill(&corner, WINE);
                let gold = canvas::Stroke::default().with_color(GOLD).with_width(2.0);
                frame.stroke(&corner, gold);
            }
        }
        vec![frame.into_geometry()]
    }
}
