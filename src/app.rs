//! Průběh hry v čase: tahy AI, animace, vstup hráče.

use crate::ai::{CHARACTERS, Mood, View, decide};
use crate::args::Setup;
use crate::cards::Card;
use crate::eval::{Shown, best_five};
use crate::game::{Action, Game, Label, Legal, Street, Win};
use crate::lang::{Lang, Text};
use crate::sound::Sound;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use ratatui::crossterm::event::{KeyCode, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use ratatui::text::Span;

pub const HUMAN: usize = 0;
pub const SEATS: usize = 6;
/// Delší jméno by se nevešlo do rámečku hráče.
pub const NAME_MAX: usize = 12;
/// Kdy se na úvodní obrazovce začne otáčet první karta a po kolika sekundách další.
pub const INTRO_START: f64 = 0.4;
pub const INTRO_GAP: f64 = 0.15;
pub const INTRO_CARDS: usize = 5;
const DEFAULT_NAME: Text = ("Hráč", "Player");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    Title,
    /// Zadávání jména před první hrou.
    Name,
    Table,
    Over { place: usize },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Turn,
    Think,
    Collect,
    Board,
    Showdown,
    Award,
    HandOver,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Deck,
    Hole(usize, usize),
    Seat(usize),
    Bet(usize),
    Pot,
}

#[derive(Clone, Copy, Debug)]
pub enum Cargo {
    Card,
    Chips(u32),
}

/// Co udělá kliknutí.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Click {
    /// Totéž co stisk klávesy.
    Key(KeyCode),
    /// Nastaví částku navýšení (místo na posuvníku).
    Raise(u32),
}

/// Místo na obrazovce, na které jde kliknout. Vzniká při kreslení.
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub area: Rect,
    pub click: Click,
}

/// Karta nebo žetony letící po stole.
pub struct Flight {
    pub from: Spot,
    pub to: Spot,
    pub cargo: Cargo,
    pub start: f64,
    pub duration: f64,
}

pub struct LogLine {
    pub who: Option<usize>,
    pub event: Event,
}

/// Co se ve hře stalo. Do textu se převádí až při kreslení, takže se po
/// přepnutí jazyka přeloží celý průběh hry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    Hand(u32),
    Blinds(u32, u32),
    Street(Street, Vec<Card>),
    Did(Label),
    Shows([Card; 2]),
    /// Bez kombinace, když všichni ostatní složili.
    Wins(u32, Option<Shown>),
    Has(Shown),
    Out,
}

impl Event {
    pub fn text(&self, lang: Lang) -> String {
        let cards = |cards: &[Card]| {
            let names: Vec<String> =
                cards.iter().map(|c| format!("{}{}", c.rank_str(), c.suit.symbol())).collect();
            names.join(" ")
        };
        let money = |n: u32| lang.money(n);
        match self {
            Event::Hand(n) => format!("── {} {n} ──", lang.tr("Hra č.", "Hand no.")),
            Event::Blinds(sb, bb) => {
                format!("{} {sb}/{bb}", lang.tr("Blindy rostou na", "Blinds go up to"))
            }
            Event::Street(street, dealt) => format!("{street:?}: {}", cards(dealt)),
            Event::Did(label) => match *label {
                Label::Fold => lang.tr("skládá", "folds").into(),
                Label::Check => lang.tr("čeká (check)", "checks").into(),
                Label::Call(n) => format!("{} {}", lang.tr("dorovnává", "calls"), money(n)),
                Label::Bet(n) => format!("{} {}", lang.tr("sází", "bets"), money(n)),
                Label::Raise(n) => {
                    format!("{} {}", lang.tr("navyšuje na", "raises to"), money(n))
                }
                Label::AllIn(n) => format!("ALL-IN {}", money(n)),
            },
            Event::Shows(hole) => format!("{} {}", lang.tr("ukazuje", "shows"), cards(hole)),
            Event::Wins(n, hand) => {
                let hand = hand.as_ref().map(|h| format!(": {}", h.text(lang)));
                format!("{} {}{}", lang.tr("bere", "wins"), money(*n), hand.unwrap_or_default())
            }
            Event::Has(hand) => format!("{}: {}", lang.tr("má", "has"), hand.text(lang)),
            Event::Out => lang.tr("končí ve hře", "is out of the game").into(),
        }
    }
}

pub struct App {
    pub lang: Lang,
    pub setup: Setup,
    pub screen: Screen,
    pub game: Game,
    pub stage: Stage,
    /// Herní čas (zrychluje se podle nastavení), řídí průběh hry.
    pub clock: f64,
    /// Skutečný čas, řídí ozdobné animace.
    pub time: f64,
    pub flights: Vec<Flight>,
    pub hole_at: [[f64; 2]; SEATS],
    pub board_at: Vec<f64>,
    pub revealed: [bool; SEATS],
    pub bubbles: [Option<(Text, f64)>; SEATS],
    pub log: Vec<LogLine>,
    /// Rozpracované navýšení (celková částka), když hráč nastavuje sázku.
    pub raise: Option<u32>,
    pub hints: bool,
    pub help: bool,
    pub quitting: bool,
    pub speed: u32,
    /// Odhad šance hráče na výhru pro nápovědu.
    pub equity: Option<f32>,
    pub winning_cards: Vec<Card>,
    pub biggest_win: u32,
    pub should_quit: bool,
    pub sound: bool,
    /// Zvuky, které čekají na přehrání.
    pub sounds: Vec<Sound>,
    /// Jméno hráče tak, jak ho zadal (může být prázdné).
    pub name: String,
    tilt: [f32; SEATS],
    next_at: f64,
    rng: StdRng,
}

impl App {
    pub fn new(seed: u64, lang: Lang, setup: Setup) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut names = vec![lang.of(DEFAULT_NAME)];
        names.extend(CHARACTERS.iter().map(|c| lang.of(c.name)));
        let mut game = Game::new(&names, setup.chips, rng.random_range(0..SEATS));
        // Kdo nehraje, má u stolu prázdné místo, stejně jako vyřazený hráč.
        let absent = CHARACTERS.len() - setup.opponents as usize;
        for k in rand::seq::index::sample(&mut rng, CHARACTERS.len(), absent) {
            game.players[k + 1].stack = 0;
        }
        App {
            lang,
            setup,
            screen: Screen::Title,
            game,
            stage: Stage::Turn,
            clock: 0.0,
            time: 0.0,
            flights: Vec::new(),
            hole_at: [[0.0; 2]; SEATS],
            board_at: Vec::new(),
            revealed: [false; SEATS],
            bubbles: [None; SEATS],
            log: Vec::new(),
            raise: None,
            hints: false,
            help: false,
            quitting: false,
            speed: 1,
            equity: None,
            winning_cards: Vec::new(),
            biggest_win: 0,
            should_quit: false,
            sound: true,
            sounds: Vec::new(),
            name: String::new(),
            tilt: [0.0; SEATS],
            next_at: 0.0,
            rng,
        }
    }

    fn switch_language(&mut self) {
        self.lang = self.lang.other();
        for (i, p) in self.game.players.iter_mut().enumerate() {
            if i != HUMAN {
                p.name = self.lang.of(CHARACTERS[i - 1].name).into();
            } else if self.name.trim().is_empty() {
                p.name = self.lang.of(DEFAULT_NAME).into();
            }
        }
    }

    fn restart(&mut self) {
        let mut fresh = App::new(self.rng.random(), self.lang, self.setup);
        fresh.time = self.time;
        fresh.speed = self.speed;
        fresh.hints = self.hints;
        fresh.sound = self.sound;
        fresh.screen = Screen::Table;
        fresh.name = self.name.trim().to_string();
        if !fresh.name.is_empty() {
            fresh.game.players[HUMAN].name = fresh.name.clone();
        }
        *self = fresh;
        self.start_hand();
    }

    pub fn human_turn(&self) -> bool {
        self.screen == Screen::Table
            && self.stage == Stage::Turn
            && self.game.to_act == Some(HUMAN)
            && self.clock >= self.next_at
    }

    pub fn thinking(&self) -> Option<usize> {
        (self.stage == Stage::Think).then_some(self.game.to_act).flatten()
    }

    fn say(&mut self, who: Option<usize>, event: Event) {
        self.log.push(LogLine { who, event });
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    fn play(&mut self, sound: Sound) {
        if self.sound {
            self.sounds.push(sound);
        }
    }

    /// Zvuk karet, které se rozdávají po `gap` sekundách herního času.
    fn play_cards(&mut self, count: usize, gap: f64) {
        let gap_ms = (gap / self.pace() * 1000.0) as u32;
        self.play(Sound::Cards { count: count as u32, gap_ms });
    }

    /// Kolikrát rychleji než skutečný čas hra běží.
    fn pace(&self) -> f64 {
        // Po složení už není na co čekat, zbytek hry běží rychleji.
        let folded = !self.game.players[HUMAN].in_hand() && self.stage != Stage::HandOver;
        self.speed as f64 * if folded { 2.0 } else { 1.0 }
    }

    fn banter(&mut self, seat: usize, mood: Mood, chance: f32) {
        if seat != HUMAN && self.rng.random::<f32>() < chance {
            let line = CHARACTERS[seat - 1].line(mood, &mut self.rng);
            self.bubbles[seat] = Some((line, self.time + 3.0));
        }
    }

    fn fly(&mut self, from: Spot, to: Spot, cargo: Cargo, delay: f64, duration: f64) {
        self.flights.push(Flight { from, to, cargo, start: self.clock + delay, duration });
    }

    fn wait(&mut self, stage: Stage, seconds: f64) {
        self.stage = stage;
        self.next_at = self.clock + seconds;
    }

    fn start_hand(&mut self) {
        let old_blind = self.game.big_blind;
        self.game.start_hand(&mut self.rng);
        self.board_at.clear();
        self.flights.clear();
        self.winning_cards.clear();
        self.revealed = [false; SEATS];
        self.revealed[HUMAN] = true;
        self.equity = None;
        self.raise = None;
        for t in &mut self.tilt {
            *t *= 0.8;
        }

        let g = &self.game;
        let (hand, sb, bb) = (g.hand_no, g.small_blind, g.big_blind);
        let (sb_seat, bb_seat) = (g.small_blind_seat, g.big_blind_seat);
        self.say(None, Event::Hand(hand));
        if bb > old_blind {
            self.say(None, Event::Blinds(sb, bb));
        }

        let order: Vec<usize> = (1..=SEATS)
            .map(|k| (self.game.button + k) % SEATS)
            .filter(|&i| self.game.players[i].in_hand())
            .collect();
        let mut delay = 0.1;
        for round in 0..2 {
            for &i in &order {
                self.fly(Spot::Deck, Spot::Hole(i, round), Cargo::Card, delay, 0.3);
                self.hole_at[i][round] = self.clock + delay + 0.3;
                delay += 0.08;
            }
        }
        for i in [sb_seat, bb_seat] {
            let bet = self.game.players[i].bet;
            self.fly(Spot::Seat(i), Spot::Bet(i), Cargo::Chips(bet), 0.0, 0.35);
        }
        self.wait(Stage::Turn, delay + 0.4);
        self.play_cards(order.len() * 2, 0.08);
    }

    pub fn update(&mut self, dt: f64) {
        let before = self.time;
        self.time += dt;
        if self.screen == Screen::Title && before < INTRO_START && self.time >= INTRO_START {
            let gap_ms = (INTRO_GAP * 1000.0) as u32;
            self.play(Sound::Cards { count: INTRO_CARDS as u32, gap_ms });
        }
        for b in &mut self.bubbles {
            if b.is_some_and(|(_, until)| until < self.time) {
                *b = None;
            }
        }
        if self.screen != Screen::Table || self.help || self.quitting {
            return;
        }
        self.clock += dt * self.pace();
        let now = self.clock;
        self.flights.retain(|f| f.start + f.duration > now);
        if self.clock >= self.next_at {
            self.step();
        }
    }

    fn step(&mut self) {
        match self.stage {
            Stage::Turn => match self.game.to_act {
                None => self.wait(Stage::Collect, 0.25),
                Some(HUMAN) => {
                    if self.equity.is_none() {
                        self.equity = View::new(&self.game, HUMAN)
                            .map(|v| v.equity(1500, &mut self.rng));
                    }
                }
                Some(_) => {
                    let pause = self.rng.random_range(0.6..1.5);
                    self.wait(Stage::Think, pause);
                }
            },
            Stage::Think => {
                let i = self.game.to_act.expect("někdo přemýšlí");
                let view = View::new(&self.game, i).expect("hráč na tahu má karty");
                let style = &CHARACTERS[i - 1].style;
                let action = decide(&view, style, self.tilt[i], &mut self.rng);
                self.act(action);
            }
            Stage::Collect => self.collect(),
            Stage::Board => {
                self.game.next_street();
                self.equity = None;
                let fresh = self.game.board.len() - self.board_at.len();
                for k in 0..fresh {
                    self.board_at.push(self.clock + k as f64 * 0.18);
                }
                self.play_cards(fresh, 0.18);
                let cards = self.game.board[self.game.board.len() - fresh..].to_vec();
                self.say(None, Event::Street(self.game.street, cards));
                let pause = if self.all_in_runout() { 1.6 } else { 0.8 };
                self.wait(Stage::Turn, pause);
            }
            Stage::Showdown => {
                self.reveal_all();
                self.wait(Stage::Award, 1.3);
            }
            Stage::Award => self.award(),
            Stage::HandOver => {}
        }
    }

    /// Dál už se nesází, jen se dokládají karty.
    fn all_in_runout(&self) -> bool {
        self.game.live_count() > 1
            && self.game.players.iter().filter(|p| p.can_act()).count() < 2
    }

    fn reveal_all(&mut self) {
        for i in 0..SEATS {
            let p = &self.game.players[i];
            if let (true, false, Some(hole)) = (p.in_hand(), self.revealed[i], p.hole) {
                self.revealed[i] = true;
                self.say(Some(i), Event::Shows(hole));
            }
        }
    }

    fn collect(&mut self) {
        let mut pause = 0.1;
        for (i, bet) in self.game.bets() {
            pause = 0.5;
            self.fly(Spot::Bet(i), Spot::Pot, Cargo::Chips(bet), 0.0, 0.4);
        }
        self.game.collect();
        let next = if self.game.live_count() == 1 {
            Stage::Award
        } else if self.game.street == Street::River {
            Stage::Showdown
        } else {
            if self.all_in_runout() {
                self.reveal_all();
                pause = 1.0;
            }
            Stage::Board
        };
        self.wait(next, pause);
    }

    /// Zapíše výsledek hry: každý, kdo zůstal do konce, má jeden řádek s kombinací,
    /// od nejlepší. Kdo vyhrál, má v něm i částku.
    fn log_result(&mut self, wins: &[Win]) {
        if self.game.live_count() < 2 {
            for w in wins {
                self.say(Some(w.player), Event::Wins(w.amount, None));
            }
            return;
        }
        let mut hands: Vec<_> = (0..SEATS)
            .filter(|&i| self.game.players[i].in_hand())
            .filter_map(|i| self.game.score(i).map(|s| (i, s)))
            .collect();
        hands.sort_by_key(|&(_, score)| std::cmp::Reverse(score));
        let scores: Vec<_> = hands.iter().map(|&(_, score)| score).collect();
        for (i, score) in hands {
            let hand = score.among(&scores);
            let event = match wins.iter().find(|w| w.player == i) {
                Some(w) => Event::Wins(w.amount, Some(hand)),
                None => Event::Has(hand),
            };
            self.say(Some(i), event);
        }
    }

    fn award(&mut self) {
        let losers: Vec<(usize, u32)> = (0..SEATS)
            .map(|i| (i, self.game.players[i].committed))
            .collect();
        self.game.settle();
        let wins = self.game.wins.clone();
        self.log_result(&wins);
        if wins.iter().any(|w| w.player == HUMAN) {
            self.play(Sound::Win);
        } else if self.game.players[HUMAN].in_hand() {
            self.play(Sound::Lose);
        }
        for w in &wins {
            self.fly(Spot::Pot, Spot::Seat(w.player), Cargo::Chips(w.amount), 0.0, 0.6);
            self.banter(w.player, Mood::Win, 0.6);
            if w.player == HUMAN {
                self.biggest_win = self.biggest_win.max(w.amount);
            }
        }
        if let Some(best) = wins.iter().filter(|w| w.score.is_some()).max_by_key(|w| w.score) {
            let mut cards = self.game.board.clone();
            cards.extend(self.game.players[best.player].hole.into_iter().flatten());
            self.winning_cards = best_five(&cards);
        }
        for (i, lost) in losers {
            if wins.iter().any(|w| w.player == i) {
                continue;
            }
            if lost > self.game.big_blind * 10 {
                self.tilt[i] = (self.tilt[i] + 0.5).min(1.0);
                self.banter(i, Mood::Lose, 0.8);
            }
            if lost > 0 && self.game.players[i].stack == 0 {
                self.say(Some(i), Event::Out);
            }
        }
        self.wait(Stage::HandOver, 0.0);
    }

    fn act(&mut self, action: Action) {
        let i = self.game.to_act.expect("někdo je na tahu");
        let before = self.game.players[i].bet;
        let label = self.game.apply(action);
        let paid = self.game.players[i].bet - before;
        if paid > 0 {
            self.fly(Spot::Seat(i), Spot::Bet(i), Cargo::Chips(paid), 0.0, 0.35);
        }
        self.say(Some(i), Event::Did(label));
        self.play(match label {
            Label::Fold => Sound::Fold,
            Label::Check => Sound::Check,
            Label::Call(_) => Sound::Call,
            Label::Bet(_) | Label::Raise(_) => Sound::Raise,
            Label::AllIn(_) => Sound::AllIn,
        });
        match label {
            Label::Fold => self.banter(i, Mood::Fold, 0.15),
            Label::Bet(_) | Label::Raise(_) => self.banter(i, Mood::Raise, 0.3),
            Label::AllIn(_) => self.banter(i, Mood::Raise, 0.8),
            _ => {}
        }
        self.raise = None;
        self.equity = None;
        self.wait(Stage::Turn, 0.5);
    }

    fn next_hand(&mut self) {
        let place = self.game.alive() + 1;
        if self.game.players[HUMAN].stack == 0 {
            self.screen = Screen::Over { place };
        } else if self.game.alive() == 1 {
            self.screen = Screen::Over { place: 1 };
        } else {
            self.start_hand();
        }
    }

    pub fn legal(&self) -> Legal {
        self.game.legal(HUMAN)
    }

    /// Navýšení o daný násobek potu (po dorovnání).
    pub fn pot_raise(&self, fraction: f32) -> u32 {
        let l = self.legal();
        let pot = (self.game.total_pot() + l.to_call) as f32;
        (self.game.current_bet + (pot * fraction) as u32).clamp(l.min_to, l.max_to)
    }

    fn name_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter => self.restart(),
            KeyCode::Esc => self.screen = Screen::Title,
            KeyCode::Backspace => {
                self.name.pop();
            }
            KeyCode::Char(c) => {
                // Jen znaky široké přesně jedno políčko: emoji nebo čínština
                // by posunuly zbytek řádku.
                let one_cell = Span::raw(c.to_string()).width() == 1;
                let allowed = c.is_alphanumeric() || "-_.'".contains(c);
                let space = c == ' ' && !self.name.is_empty() && !self.name.ends_with(' ');
                let fits = self.name.chars().count() < NAME_MAX;
                if fits && one_cell && (allowed || space) {
                    self.name.push(c);
                }
            }
            _ => {}
        }
    }

    pub fn handle_key(&mut self, code: KeyCode) {
        // Při psaní jména jsou i Q a H obyčejná písmena.
        if self.screen == Screen::Name {
            return self.name_key(code);
        }
        let code = match code {
            // Odchod od stolu se nesmí potvrdit omylem, tam platí jen Enter.
            KeyCode::Char(' ') if !self.quitting => KeyCode::Enter,
            KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
            c => c,
        };
        if code == KeyCode::Char('l') {
            return self.switch_language();
        }
        if self.quitting {
            match code {
                KeyCode::Char('q') | KeyCode::Enter => self.should_quit = true,
                _ => self.quitting = false,
            }
            return;
        }
        if self.help {
            self.help = false;
            return;
        }
        match code {
            KeyCode::Char('q') if self.screen == Screen::Table => self.quitting = true,
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('h') | KeyCode::Char('?') => self.help = true,
            _ => match self.screen {
                Screen::Table => self.table_key(code),
                Screen::Title if code == KeyCode::Enter => self.screen = Screen::Name,
                Screen::Over { .. } if code == KeyCode::Enter => self.restart(),
                _ => {}
            },
        }
    }

    /// `zones` jsou místa z naposledy nakreslené obrazovky, tedy z té, kterou hráč vidí.
    pub fn handle_mouse(&mut self, mouse: MouseEvent, zones: &[Zone]) {
        let at = Position::new(mouse.column, mouse.row);
        let Some(zone) = zones.iter().find(|z| z.area.contains(at)) else { return };
        match (mouse.kind, zone.click) {
            (MouseEventKind::Down(MouseButton::Left), Click::Key(code)) => self.handle_key(code),
            // Posuvník jde i táhnout.
            (
                MouseEventKind::Down(MouseButton::Left) | MouseEventKind::Drag(MouseButton::Left),
                Click::Raise(to),
            ) if self.raise.is_some() && self.human_turn() => {
                let l = self.legal();
                self.raise = Some(to.clamp(l.min_to, l.max_to));
            }
            _ => {}
        }
    }

    fn table_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('p') => {
                self.speed = match self.speed {
                    1 => 2,
                    2 => 4,
                    _ => 1,
                }
            }
            KeyCode::Char('t') => self.hints = !self.hints,
            KeyCode::Char('m') => self.sound = !self.sound,
            KeyCode::Enter if self.stage == Stage::HandOver => self.next_hand(),
            _ if !self.human_turn() => {}
            _ if self.raise.is_some() => self.raise_key(code),
            KeyCode::Char('f') if self.legal().to_call > 0 => self.act(Action::Fold),
            KeyCode::Char('c') => self.act(Action::CheckCall),
            KeyCode::Char('r') if self.legal().can_raise => {
                self.raise = Some(self.legal().min_to);
            }
            // All-in jen předvyplní částku, potvrzuje se Enterem.
            KeyCode::Char('i') if self.legal().can_raise => {
                self.raise = Some(self.legal().max_to);
            }
            _ => {}
        }
    }

    fn raise_key(&mut self, code: KeyCode) {
        let l = self.legal();
        let now = self.raise.unwrap_or(l.min_to);
        let bb = self.game.big_blind;
        // Dvacetina hráčových žetonů, zaokrouhlená na celé velké blindy.
        let leap = ((self.game.players[HUMAN].stack / 20 + bb / 2) / bb).max(1) * bb;
        let to = match number_row(code) {
            KeyCode::Enter => return self.act(Action::RaiseTo(now)),
            KeyCode::Esc | KeyCode::Char('r') => {
                self.raise = None;
                return;
            }
            KeyCode::Right | KeyCode::Char('d') => now + bb,
            KeyCode::Left | KeyCode::Char('a') => now.saturating_sub(bb),
            KeyCode::Up | KeyCode::Char('w') => now + leap,
            KeyCode::Down | KeyCode::Char('s') => now.saturating_sub(leap),
            KeyCode::Char('1') => self.pot_raise(0.5),
            KeyCode::Char('2') => self.pot_raise(0.75),
            KeyCode::Char('3') => self.pot_raise(1.0),
            KeyCode::Char('4') | KeyCode::Char('i') => l.max_to,
            _ => now,
        };
        self.raise = Some(to.clamp(l.min_to, l.max_to));
    }
}

/// Klávesy 1 až 4 v horní řadě píšou na některých klávesnicích bez Shiftu jiné znaky.
/// Terminál posílá jen znak, ne polohu klávesy, takže se rozložení pozná podle něj.
fn number_row(code: KeyCode) -> KeyCode {
    // Česká, slovenská a francouzská klávesnice, velká písmena kvůli Caps Locku.
    match code {
        KeyCode::Char('+' | '&') => KeyCode::Char('1'),
        KeyCode::Char('ě' | 'Ě' | 'ľ' | 'Ľ' | 'é' | 'É') => KeyCode::Char('2'),
        KeyCode::Char('š' | 'Š' | '"') => KeyCode::Char('3'),
        KeyCode::Char('č' | 'Č' | '\'') => KeyCode::Char('4'),
        c => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui;
    use ratatui::{Terminal, backend::TestBackend};

    /// Projde hrou od úvodu do konce přes skutečné klávesy a vykresluje ji
    /// v různých velikostech okna, včetně nesmyslně malých.
    #[test]
    fn full_playthrough_renders_everywhere() {
        let sizes = [(80, 24), (100, 30), (140, 45), (240, 70), (20, 5), (1, 1), (116, 24)];
        for seed in 0..12u64 {
            let (w, h) = sizes[seed as usize % sizes.len()];
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            let setup = Setup {
                chips: [1_000, 10_000, 100_000][seed as usize % 3],
                opponents: 1 + seed as u32 % 5,
            };
            let lang = if seed % 2 == 0 { Lang::Cs } else { Lang::En };
            let mut app = App::new(seed, lang, setup);
            let mut rng = StdRng::seed_from_u64(seed);
            app.handle_key(KeyCode::Enter);
            type_name(&mut app, "WWWWWWWWWWWWWWWWWWWW");
            term.draw(|f| ui::draw(f, &app, &mut Vec::new())).unwrap();
            app.handle_key(KeyCode::Enter);
            let keys = [
                KeyCode::Char('c'),
                KeyCode::Char('c'),
                KeyCode::Char('c'),
                KeyCode::Char('f'),
                KeyCode::Char('r'),
                KeyCode::Up,
                KeyCode::Char('3'),
                KeyCode::Char('i'),
                KeyCode::Esc,
                KeyCode::Char('t'),
                KeyCode::Char('h'),
                KeyCode::Char('l'),
                KeyCode::Enter,
            ];
            let mut frames = 0;
            while !matches!(app.screen, Screen::Over { .. }) {
                frames += 1;
                assert!(frames < 400_000, "hra {seed} nekončí");
                app.update(0.1);
                if app.human_turn() || app.stage == Stage::HandOver || app.help {
                    app.handle_key(keys[rng.random_range(0..keys.len())]);
                }
                if frames % 7 == 0 {
                    term.draw(|f| ui::draw(f, &app, &mut Vec::new())).unwrap();
                    if app.lang == Lang::En {
                        // Jediné české slovo v angličtině je nabídka češtiny.
                        let cells = term.backend().buffer().content();
                        let text: String = cells.iter().map(|c| c.symbol()).collect();
                        let text = text.replace("čeština", "");
                        assert!(!text.contains(|c| "áčďéěíňóřšťúůýž".contains(c)), "{text}");
                    }
                }
                let chips: u32 = app.game.players.iter().map(|p| p.stack + p.bet).sum();
                assert_eq!(chips + app.game.pot, (setup.opponents + 1) * setup.chips);
            }
            term.draw(|f| ui::draw(f, &app, &mut Vec::new())).unwrap();
        }
    }

    #[test]
    fn showdown_logs_every_remaining_hand() {
        use crate::eval::tests::cards;
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.restart();
        app.game.board = cards("Qs 9h 7c 3d 2h");
        for (i, p) in app.game.players.iter_mut().enumerate() {
            p.folded = i > 2;
        }
        for (i, hole) in ["Qd Jc", "Qh Kc", "9c 9d"].into_iter().enumerate() {
            let hole = cards(hole);
            app.game.players[i].hole = Some([hole[0], hole[1]]);
        }
        // Hráč vsadil všechno, takže prohrou končí.
        for (i, p) in app.game.players.iter_mut().enumerate() {
            p.bet = 0;
            p.committed = if i > 2 { 0 } else { 500 };
        }
        app.game.players[HUMAN].stack = 0;
        app.log.clear();
        app.award();
        let log = |app: &App| -> Vec<(Option<usize>, String)> {
            app.log.iter().map(|l| (l.who, l.event.text(app.lang))).collect()
        };
        assert_eq!(
            log(&app),
            [
                (Some(2), "bere $1 500: Trojice devítek".into()),
                (Some(1), "má: Pár dam, vysoká karta král".into()),
                (Some(0), "má: Pár dam, vysoká karta kluk".into()),
                (Some(0), "končí ve hře".into()),
            ]
        );
        // Přepnutí jazyka přeloží i to, co už je zapsané.
        app.handle_key(KeyCode::Char('L'));
        assert_eq!(log(&app)[0].1, "wins $1,500: Three nines");
        assert_eq!(log(&app)[3].1, "is out of the game");

        // Když ostatní složí, karty se neprozrazují.
        app.restart();
        for p in &mut app.game.players[1..] {
            p.folded = true;
        }
        app.log.clear();
        app.award();
        assert_eq!(app.log.len(), 1);
        assert!(matches!(app.log[0].event, Event::Wins(_, None)));
    }

    #[test]
    fn opponents_are_drawn_at_random() {
        for opponents in 1..=5 {
            let mut seen = [false; SEATS];
            let mut app = App::new(1, Lang::Cs, Setup { chips: 5_000, opponents });
            for _ in 0..60 {
                app.restart(); // každá nová hra losuje znovu
                let players = &app.game.players;
                assert!(players[HUMAN].in_hand());
                assert_eq!(players.iter().filter(|p| p.in_hand()).count(), opponents as usize + 1);
                assert!(players.iter().all(|p| p.in_hand() || p.is_out()));
                assert!(players.iter().all(|p| p.is_out() || p.stack + p.bet == 5_000));
                for (s, p) in seen.iter_mut().zip(players) {
                    *s |= p.in_hand();
                }
            }
            assert_eq!(seen, [true; SEATS]);
        }
    }

    #[test]
    fn header_fits_high_blinds() {
        let levels = [(144, "5000/10K"), (160, "8000/16K"), (168, "10K/20K"), (998, "15K/30K")];
        for (lang, (hand_no, blinds)) in
            [Lang::Cs, Lang::En].into_iter().flat_map(|l| levels.map(|x| (l, x)))
        {
            let mut app = App::new(1, lang, Setup { chips: 100_000, opponents: 5 });
            app.restart();
            app.game.hand_no = hand_no - 1;
            app.start_hand();
            let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
            term.draw(|f| ui::draw(f, &app, &mut Vec::new())).unwrap();
            let cells = &term.backend().buffer().content()[..80];
            let header: String = cells.iter().map(|c| c.symbol()).collect();
            assert!(header.contains("TERM HOLD'EM  "), "{header}");
            assert!(header.contains(&format!(" {hand_no} ")), "{header}");
            assert!(header.contains(&format!(" {blinds} ")), "{header}");
        }
    }

    #[test]
    fn vertical_arrows_move_by_a_twentieth_of_the_stack() {
        for (chips, leap) in [(100_000, 5_000), (5_000, 260), (1_000, 60), (200, 20)] {
            let mut app = App::new(1, Lang::Cs, Setup::default());
            app.restart();
            app.game.to_act = Some(HUMAN);
            app.game.players[HUMAN].stack = chips;
            app.raise = Some(app.legal().min_to);
            let before = app.legal().min_to;
            app.raise_key(KeyCode::Up);
            assert_eq!(app.raise, Some(before + leap), "{chips}");
            app.raise_key(KeyCode::Down);
            assert_eq!(app.raise, Some(before), "{chips}");
        }
    }

    #[test]
    fn wasd_works_like_arrows() {
        let mut app = App::new(1, Lang::Cs, Setup { chips: 100_000, opponents: 5 });
        app.restart();
        wait_for_turn(&mut app);
        // Mimo výběr částky WASD nic nedělá, hlavně nemění rychlost ani nesází.
        for c in ['w', 'a', 's', 'd'] {
            app.handle_key(KeyCode::Char(c));
            assert!(app.human_turn() && app.raise.is_none() && app.speed == 1, "{c}");
        }
        app.handle_key(KeyCode::Char('r'));
        let start = app.legal().min_to + 20_000;
        for (c, arrow) in [
            ('w', KeyCode::Up),
            ('a', KeyCode::Left),
            ('s', KeyCode::Down),
            ('D', KeyCode::Right),
        ] {
            app.raise = Some(start);
            app.handle_key(arrow);
            let expected = app.raise;
            assert_ne!(expected, Some(start), "{c}");
            app.raise = Some(start);
            app.handle_key(KeyCode::Char(c));
            assert_eq!(app.raise, expected, "{c}");
        }

        // All-in a rychlost se přestěhovaly na I a P.
        app.handle_key(KeyCode::Char('i'));
        assert_eq!(app.raise, Some(app.legal().max_to));
        app.handle_key(KeyCode::Esc);
        app.handle_key(KeyCode::Char('i'));
        assert_eq!(app.raise, Some(app.legal().max_to));
        app.handle_key(KeyCode::Char('p'));
        assert_eq!(app.speed, 2);
    }

    #[test]
    fn number_row_works_on_other_layouts() {
        let mut app = App::new(1, Lang::Cs, Setup { chips: 100_000, opponents: 5 });
        app.restart();
        wait_for_turn(&mut app);
        app.handle_key(KeyCode::Char('r'));
        let min = app.legal().min_to;
        let mut press = |c| {
            app.raise = Some(min);
            app.handle_key(KeyCode::Char(c));
            app.raise
        };
        let expected: Vec<_> = "1234".chars().map(&mut press).collect();
        for row in ["+ěšč", "+ĚŠČ", "+ľšč", "&é\"'"] {
            assert_eq!(row.chars().map(&mut press).collect::<Vec<_>>(), expected, "{row}");
        }
    }

    #[test]
    fn intro_cards_sound_once() {
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.update(0.3);
        assert!(app.sounds.is_empty());
        for _ in 0..50 {
            app.update(0.1);
        }
        assert_eq!(app.sounds, [Sound::Cards { count: 5, gap_ms: 150 }]);
    }

    #[test]
    fn sounds_follow_the_game() {
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.restart();
        assert_eq!(app.sounds, [Sound::Cards { count: 12, gap_ms: 80 }]);
        app.sounds.clear();
        app.act(Action::Fold);
        app.act(Action::CheckCall);
        app.act(Action::RaiseTo(200));
        app.act(Action::RaiseTo(u32::MAX));
        assert_eq!(app.sounds, [Sound::Fold, Sound::Call, Sound::Raise, Sound::AllIn]);

        // Vypnutý zvuk vydrží i do další hry.
        app.sounds.clear();
        app.handle_key(KeyCode::Char('m'));
        app.restart();
        assert!(!app.sound && app.sounds.is_empty());
    }

    #[test]
    fn eliminated_player_disappears_next_hand() {
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.restart();
        let name = app.game.players[3].name.clone();
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let mut visible = |app: &App| {
            term.draw(|f| ui::draw(f, app, &mut Vec::new())).unwrap();
            let cells = term.backend().buffer().content();
            cells.iter().map(|c| c.symbol()).collect::<String>().contains(&name)
        };
        // V rozehrané hře je hráč bez žetonů pořád vidět, v další už ne.
        app.game.players[3].stack = 0;
        assert!(visible(&app));
        app.start_hand();
        assert!(!visible(&app));
    }

    fn type_name(app: &mut App, name: &str) {
        for c in name.chars() {
            app.handle_key(KeyCode::Char(c));
        }
    }

    /// Zadá jméno a vrátí, jak se hráč u stolu opravdu jmenuje.
    fn seated_as(typed: &str) -> String {
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.handle_key(KeyCode::Enter);
        type_name(&mut app, typed);
        app.handle_key(KeyCode::Enter);
        assert_eq!(app.screen, Screen::Table);
        app.game.players[HUMAN].name.clone()
    }

    #[test]
    fn name_is_limited_and_sanitized() {
        assert_eq!(seated_as("Quido Hřib"), "Quido Hřib"); // Q ani H nic nespustí
        assert_eq!(seated_as("Maxmilián Dlouhý"), "Maxmilián Dl");
        assert_eq!(seated_as("A🂡好\u{301}\tb"), "Ab");
        assert_eq!(seated_as("  Jan  "), "Jan");
        assert_eq!(seated_as("   "), "Hráč");
        assert_eq!(seated_as("Lola"), "Lola"); // L při psaní nepřepíná jazyk
    }

    #[test]
    fn language_switch_renames_only_defaults() {
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.restart();
        app.handle_key(KeyCode::Char('l'));
        assert_eq!(app.lang, Lang::En);
        assert_eq!(app.game.players[HUMAN].name, "Player");
        assert_eq!(app.game.players[3].name, "Prof");
        app.name = "Jana".into();
        app.restart();
        assert_eq!(app.lang, Lang::En); // nová hra jazyk zachová
        app.handle_key(KeyCode::Char('l'));
        assert_eq!(app.game.players[HUMAN].name, "Jana");
        assert_eq!(app.game.players[3].name, "Docent");
        // V nápovědě se jen přeloží, nezavře se.
        app.help = true;
        app.handle_key(KeyCode::Char('l'));
        assert!(app.help && app.lang == Lang::En);
    }

    #[test]
    fn space_works_like_enter_except_in_dialogs() {
        let space = KeyCode::Char(' ');
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.handle_key(space);
        assert_eq!(app.screen, Screen::Name);
        type_name(&mut app, "Jan N");
        assert_eq!((app.screen, app.name.as_str()), (Screen::Name, "Jan N"));
        app.handle_key(KeyCode::Enter);

        // Potvrzení sázky.
        while !app.human_turn() {
            app.update(0.1);
        }
        app.handle_key(KeyCode::Char('r'));
        assert!(app.raise.is_some());
        app.handle_key(space);
        assert!(app.raise.is_none() && app.game.players[HUMAN].bet > 0);

        // Další hra a nová hra.
        app.stage = Stage::HandOver;
        app.handle_key(space);
        assert_eq!(app.game.hand_no, 2);
        app.screen = Screen::Over { place: 3 };
        app.handle_key(space);
        assert_eq!((app.screen, app.game.hand_no), (Screen::Table, 1));

        // Odchod od stolu mezerník nepotvrdí, jen dialog zavře jako jiné klávesy.
        app.handle_key(KeyCode::Char('q'));
        app.handle_key(space);
        assert!(!app.should_quit && !app.quitting);
        app.handle_key(KeyCode::Char('q'));
        app.handle_key(KeyCode::Enter);
        assert!(app.should_quit);
    }

    #[test]
    fn name_survives_a_new_game() {
        let mut app = App::new(1, Lang::Cs, Setup::default());
        app.handle_key(KeyCode::Enter);
        type_name(&mut app, "Janaa");
        app.handle_key(KeyCode::Backspace);
        app.handle_key(KeyCode::Enter);
        app.screen = Screen::Over { place: 3 };
        app.handle_key(KeyCode::Enter);
        assert_eq!(app.game.players[HUMAN].name, "Jana");
    }

    /// Obrazovka, na kterou jde klikat podle toho, co je na ní napsané.
    struct Clicker {
        term: Terminal<TestBackend>,
        zones: Vec<Zone>,
    }

    impl Clicker {
        fn new(w: u16, h: u16) -> Self {
            Clicker { term: Terminal::new(TestBackend::new(w, h)).unwrap(), zones: Vec::new() }
        }

        fn draw(&mut self, app: &App) {
            self.term.draw(|f| ui::draw(f, app, &mut self.zones)).unwrap();
        }

        /// Kde na obrazovce začíná daný text.
        fn find(&self, text: &str) -> (u16, u16) {
            let buf = self.term.backend().buffer();
            let width = buf.area.width as usize;
            for (y, row) in buf.content().chunks(width).enumerate() {
                let line: String = row.iter().map(|c| c.symbol()).collect();
                if let Some(at) = line.find(text) {
                    return (line[..at].chars().count() as u16, y as u16);
                }
            }
            panic!("na obrazovce chybí {text:?}");
        }

        fn send(&self, app: &mut App, kind: MouseEventKind, (column, row): (u16, u16)) {
            let modifiers = ratatui::crossterm::event::KeyModifiers::NONE;
            app.handle_mouse(MouseEvent { kind, column, row, modifiers }, &self.zones);
        }

        fn click(&mut self, app: &mut App, text: &str) {
            self.draw(app);
            let at = self.find(text);
            self.send(app, MouseEventKind::Down(MouseButton::Left), at);
        }
    }

    fn wait_for_turn(app: &mut App) {
        while !app.human_turn() {
            assert_ne!(app.stage, Stage::HandOver);
            app.update(0.1);
        }
    }

    #[test]
    fn whole_game_can_be_clicked() {
        let mut app = App::new(1, Lang::Cs, Setup::default());
        let mut m = Clicker::new(80, 24);
        m.click(&mut app, "English");
        assert_eq!(app.lang, Lang::En);
        m.click(&mut app, "čeština");
        m.click(&mut app, "usednout ke stolu");
        assert_eq!(app.screen, Screen::Name);
        m.click(&mut app, "zpět");
        assert_eq!(app.screen, Screen::Title);
        m.click(&mut app, "Enter");
        m.click(&mut app, "hrát");
        assert_eq!(app.screen, Screen::Table);
        assert_eq!(app.game.players[HUMAN].name, "Hráč");

        // Nápovědu zavře kliknutí kamkoliv, i na tlačítko pod ní.
        m.click(&mut app, "nápověda");
        assert!(app.help);
        m.click(&mut app, "rychlost");
        assert!(!app.help && app.speed == 1);
        m.click(&mut app, "rychlost");
        assert_eq!(app.speed, 2);

        wait_for_turn(&mut app);
        m.click(&mut app, "navýšit");
        let l = app.legal();
        let bb = app.game.big_blind;
        assert_eq!(app.raise, Some(l.min_to));
        m.click(&mut app, " + ");
        m.click(&mut app, "→");
        assert_eq!(app.raise, Some(l.min_to + 2 * bb));
        m.click(&mut app, " − ");
        assert_eq!(app.raise, Some(l.min_to + bb));
        m.click(&mut app, "zpět");
        assert_eq!(app.raise, None);

        // All-in chce i myší potvrzení.
        m.click(&mut app, "all-in");
        assert_eq!(app.raise, Some(l.max_to));
        assert!(app.human_turn());
        m.click(&mut app, "½");
        assert_eq!(app.raise, Some(app.pot_raise(0.5)));
        m.click(&mut app, "vsadit");
        assert!(app.raise.is_none() && app.game.players[HUMAN].bet > 0);

        app.stage = Stage::HandOver;
        m.click(&mut app, "další hra");
        assert_eq!(app.game.hand_no, 2);

        m.click(&mut app, "konec");
        assert!(app.quitting);
        // Pod dialogem nic nereaguje.
        m.click(&mut app, "rychlost");
        assert!(app.quitting && app.speed == 2);
        m.click(&mut app, "zůstat");
        assert!(!app.quitting);
        m.click(&mut app, "konec");
        m.click(&mut app, "odejít  ");
        assert!(app.should_quit);

        app.screen = Screen::Over { place: 3 };
        app.quitting = false;
        m.click(&mut app, "nová hra");
        assert_eq!((app.screen, app.game.hand_no), (Screen::Table, 1));
    }

    #[test]
    fn slider_follows_the_mouse() {
        let mut app = App::new(1, Lang::Cs, Setup { chips: 100_000, opponents: 5 });
        app.restart();
        wait_for_turn(&mut app);
        app.handle_key(KeyCode::Char('r'));
        let l = app.legal();
        let mut m = Clicker::new(80, 24);
        m.draw(&app);
        let slider: Vec<Zone> =
            m.zones.iter().filter(|z| matches!(z.click, Click::Raise(_))).copied().collect();
        let mut last = 0;
        for zone in &slider {
            // Puntík skočí přesně pod kurzor a částka přitom roste.
            let at = (zone.area.x, zone.area.y);
            m.send(&mut app, MouseEventKind::Drag(MouseButton::Left), at);
            m.draw(&app);
            assert_eq!(m.term.backend().buffer()[at].symbol(), "●");
            let to = app.raise.unwrap();
            let edge = to == l.min_to || to == l.max_to;
            assert!(to > last && (edge || to.is_multiple_of(app.game.big_blind)), "{to}");
            last = to;
        }
        assert_eq!(last, l.max_to);

        // Pohyb bez tlačítka ani pravé tlačítko nic nedělají.
        let start = (slider[0].area.x, slider[0].area.y);
        m.send(&mut app, MouseEventKind::Moved, start);
        m.send(&mut app, MouseEventKind::Down(MouseButton::Right), start);
        assert_eq!(app.raise, Some(l.max_to));
        // Po zrušení navýšení už zastaralý posuvník sázku neotevře.
        app.handle_key(KeyCode::Esc);
        m.send(&mut app, MouseEventKind::Down(MouseButton::Left), start);
        assert_eq!(app.raise, None);
    }

    #[test]
    fn click_zones_fit_and_do_not_overlap() {
        for lang in [Lang::Cs, Lang::En] {
            let mut app = App::new(1, lang, Setup { chips: 100_000, opponents: 5 });
            app.restart();
            wait_for_turn(&mut app);
            app.game.players[HUMAN].stack = 600_000;
            for raise in [None, Some(app.legal().max_to - 1), Some(app.legal().max_to)] {
                app.raise = raise;
                let mut m = Clicker::new(80, 24);
                m.draw(&app);
                for (i, a) in m.zones.iter().enumerate() {
                    assert!(a.area.right() <= 80 && a.area.bottom() <= 24, "{a:?}");
                    for b in &m.zones[i + 1..] {
                        assert!(!a.area.intersects(b.area), "{a:?} {b:?}");
                    }
                }
                if raise.is_some() {
                    // Částka vlevo ani maximum vpravo nesmí zmizet pod tlačítky.
                    m.find(&app.lang.money(app.raise.unwrap()));
                    m.find(&format!("max {}", app.lang.money(app.legal().max_to)));
                }
            }
        }
    }
}
