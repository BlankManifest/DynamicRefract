//! Everything the interface can show, and everything it can ask for.
use crate::ui::Badge;
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::asks::Answer;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::live::{arrange, Live};
use smooth_core::progress::Work;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::turns::Turns;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// The notification in the pill, all of it.
    Note,
    /// The song in the pill, with everything to steer it.
    Player,
    /// The playlists it can be put in.
    Lists,
    /// An agent, step by step.
    Agent(String),
    /// Headphones: how full each part is.
    Buds,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// What one app sends.
    Notes(String),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    /// The Client ID for Spotify.
    Spotify,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What is next in the calendar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Soon<'a> {
    pub start: i64,
    pub title: &'a str,
    /// The address of the video call it is.
    pub link: Option<&'a str>,
}
impl<'a> Soon<'a> {
    /// Where to go, from ten minutes before.
    pub fn door(&self, now: i64) -> Option<&'a str> {
        self.link.filter(|_| self.start - now <= 600)
    }
}

/// A line is there a little before it is sung, so there is time to read it.
pub const SOONER: f64 = 0.25;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// An activity on the bar was clicked.
    Live(LiveId),
    /// Show a thread of T3 Code, or the window Claude works in.
    Agent(String),
    /// Answer what an agent has asked: the agent, the question, the answer.
    Answer(String, String, Answer),
    /// Let Claude Code ask us, or no longer.
    ClaudeAsks(bool),
    /// Put the song in Liked Songs, or take it out.
    Like(bool),
    /// Put it in a playlist.
    AddTo(String),
    /// Sign in to Spotify, or out.
    Spotify(bool),
    NoteDismiss(u32),
    NotesClear,
    /// The list of notifications.
    Notes,
    /// Spread out what one app sent, or put it back on its heap.
    Spread(String),
    /// Put away everything one app sent.
    HeapClear(String),
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    /// Bring headphones here, or let them go.
    Headset(u128, bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    /// Go to the video call that is about to begin.
    Join(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// On whose heap a notification lies.
pub fn heap(n: &os::notify::Note) -> &str {
    if n.aumid.is_empty() {
        &n.app
    } else {
        &n.aumid
    }
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// So long a login code is on offer.
pub const CODE: Duration = Duration::from_secs(45);

/// Something that goes on.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveId {
    Agent(String),
    Media,
    Timer,
    /// A download, a copy or a build.
    Work(String),
    Event,
    /// A login code that has had its time in the pill.
    Code,
    /// Somebody listens to the microphone.
    Mic,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Two activities side by side.
    Pair(LiveId, LiveId),
    /// An agent alone.
    Agent(String),
    /// A download, a copy or a build.
    Work(String),
    Volume,
    /// Headphones have come, or are nearly empty.
    Buds,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    /// What programs put on their taskbar buttons, by window.
    pub badges: HashMap<isize, Badge>,
    /// The numbers of Store apps, by app.
    pub numbers: os::badges::Numbers,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    /// The call somebody has gone to: when it began, and its address.
    pub joined: Option<(i64, String)>,
    /// The words of a song: its title and who sings it, and they themselves.
    pub lyrics: Option<((String, String), smooth_core::lyrics::Lyrics)>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    /// Bluetooth headphones that are connected.
    pub buds: Option<os::buds::Headset>,
    /// Those that could be connected.
    pub headsets: Vec<os::buds::Known>,
    /// So long the pill tells of them, and whether because they are nearly empty.
    pub buds_until: Option<Instant>,
    pub buds_low: bool,
    /// So many seconds they are going to last, if that can be told.
    pub buds_left: Option<i64>,
    /// These are on their way here, or away.
    pub calling: Option<u128>,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// Those that come after it, by who sent them and what they are called.
    pub turns: Turns<(String, String), os::notify::Note>,
    /// Came since the list was last looked at.
    pub fresh: HashSet<u32>,
    /// The apps whose heap of notifications is spread out.
    pub spread: HashSet<String>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    /// When each of their questions was first shown here.
    pub asked: HashMap<String, Instant>,
    /// The one that is just being answered.
    pub answering: Option<(String, Instant)>,
    /// Claude Code asks us too.
    pub claude_asks: bool,
    pub work: Vec<Work>,
    /// The activity the user has brought to the front.
    pub lead: Option<LiveId>,
    pub spotify: os::spotify::Spotify,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            badges: Default::default(),
            numbers: Default::default(),
            agents: None,
            asked: HashMap::new(),
            answering: None,
            claude_asks: false,
            work: vec![],
            lead: None,
            spotify: Default::default(),
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            lyrics: None,
            joined: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            buds: None,
            headsets: vec![],
            buds_until: None,
            buds_low: false,
            buds_left: None,
            calling: None,
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            turns: Default::default(),
            fresh: Default::default(),
            spread: Default::default(),
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if self.buds.is_some() && self.buds_until.is_some_and(|t| t > now) {
            Pill::Buds
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code_fresh() || self.offers_code() && self.lives(false).is_empty() {
            Pill::Code
        } else {
            let mut main = self.arranged().0.into_iter();
            match (main.next(), main.next()) {
                (Some(a), Some(b)) => Pill::Pair(a, b),
                (Some(LiveId::Timer), _) => Pill::Timer,
                (Some(LiveId::Media), _) => Pill::Media,
                (Some(LiveId::Event), _) => self.next_event().map_or(Pill::Idle, |e| Pill::Next(e.start, e.title.into())),
                (Some(LiveId::Agent(id)), _) => Pill::Agent(id),
                (Some(LiveId::Work(id)), _) => Pill::Work(id),
                _ => Pill::Idle,
            }
        }
    }
    fn offers_code(&self) -> bool {
        self.code.as_ref().is_some_and(|c| c.until > Instant::now())
    }
    /// A code is offered for longer than anyone wants the pill in the way.
    pub fn code_fresh(&self) -> bool {
        let (now, secs) = (Instant::now(), Duration::from_secs(self.cfg.alerts.seconds as u64));
        self.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE))
    }
    /// Everything that goes on, with or without a login code nobody has taken yet.
    fn lives(&self, code: bool) -> Vec<Live<LiveId>> {
        let mut v = vec![];
        let live = |id, rank, tells| Live { id, rank, tells, waits: false };
        let shown = |a: &&Agent| match a.maker {
            Maker::T3 => self.cfg.live.agents,
            Maker::Claude(_) => self.cfg.live.claude,
        };
        for a in self.agents.iter().flatten().filter(shown).filter(|a| a.phase == Phase::Working || a.phase.waits()) {
            // One of them is in front, the others after everything else.
            let first = !v.iter().any(|l: &Live<LiveId>| l.rank == 0);
            let rank = if a.tells() && first { 0 } else { 5 };
            v.push(Live { waits: a.phase.waits(), ..live(LiveId::Agent(a.id.clone()), rank, a.tells()) });
        }
        if let Some(t) = &self.track {
            v.push(live(LiveId::Media, 1, t.playing));
        }
        if self.timer.is_some() {
            v.push(live(LiveId::Timer, 2, true));
        }
        v.extend(self.work.iter().map(|w| live(LiveId::Work(w.id.clone()), 3, true)));
        if let Some(e) = self.next_event() {
            // Nobody wants to miss the beginning of a call.
            let waits = e.link.is_some() && (e.start - self.now).abs() <= 300;
            v.push(Live { waits, ..live(LiveId::Event, 4, true) });
        }
        if code && self.offers_code() && !self.code_fresh() {
            v.push(live(LiveId::Code, 0, false));
        }
        v
    }
    /// Who is in the pill, and who beside it.
    pub fn arranged(&self) -> (Vec<LiveId>, Vec<LiveId>) {
        let (main, mut rest) = arrange(self.lives(!self.lives(false).is_empty()), self.lead.as_ref());
        if self.heard() {
            // Whatever else goes on, one has to know this.
            rest.truncate(smooth_core::live::MOST - 1 - main.len());
            rest.insert(0, LiveId::Mic);
        }
        (main, rest)
    }
    pub fn bubbles(&self) -> Vec<LiveId> {
        self.arranged().1
    }
    /// Does somebody listen, and is that shown beside the pill?
    pub fn heard(&self) -> bool {
        self.cfg.live.microphone && !self.in_use.microphone.is_empty()
    }
    /// A call that begins right now, and nobody has gone there yet.
    pub fn calls(&self) -> bool {
        self.next_event().is_some_and(|e| e.link.is_some() && (-60..=120).contains(&(self.now - e.start)))
    }
    /// The island an activity is in.
    pub fn place_of(&self, id: &LiveId) -> Island {
        self.bubbles().iter().position(|b| b == id).map_or(Island::Pill, |k| Island::Bubble(k as u8))
    }
    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().flatten().find(|a| a.id == id)
    }
    /// Is this question just being answered? Not for ever, should the answer get lost.
    pub fn answers(&self, ask: &str) -> bool {
        self.answering.as_ref().is_some_and(|(id, t)| id == ask && t.elapsed() < Duration::from_secs(15))
    }
    pub fn work(&self, id: &str) -> Option<&Work> {
        self.work.iter().find(|w| w.id == id)
    }
    /// The program an agent belongs to, if it is installed.
    pub fn app_of(&self, a: &Agent) -> Option<&os::apps::App> {
        match a.maker {
            Maker::T3 => self.t3(),
            Maker::Claude(_) => self.apps.iter().find(|a| a.name == "Claude"),
        }
    }
    /// What Spotify itself says about the song that is playing.
    pub fn song(&self) -> Option<&os::spotify::Song> {
        self.spotify.song.as_ref().filter(|s| self.in_spotify() && self.track.as_ref().is_some_and(|t| t.title == s.title))
    }
    /// What is being sung and what comes next, if the words of this song are known.
    pub fn sung(&self) -> Option<(Option<&str>, Option<&str>)> {
        let t = self.track.as_ref().filter(|_| self.cfg.home.lyrics)?;
        let (of, words) = self.lyrics.as_ref()?;
        (*of == (t.title.clone(), t.artist.clone())).then(|| words.at(t.now() + SOONER))
    }
    pub fn in_spotify(&self) -> bool {
        self.track.as_ref().is_some_and(|t| t.app.to_lowercase().contains("spotify"))
    }
    /// What an activity grows into when it is pointed at.
    pub fn unfolds(&self, id: &LiveId) -> Option<What> {
        match id {
            LiveId::Media if self.cfg.home.grow => Some(What::Player),
            LiveId::Agent(id) if self.agent(id).is_some() => Some(What::Agent(id.clone())),
            _ => None,
        }
    }
    /// What the pill grows into when it is pointed at.
    pub fn grown(&self) -> Option<What> {
        match self.pill() {
            Pill::Shot => Some(What::Shot),
            Pill::Buds => Some(What::Buds),
            // What it asks can be answered there.
            Pill::Toast if self.cfg.alerts.grow => match self.toast.as_ref().map(|t| &t.to)? {
                To::Thread(id) => (self.place_of(&LiveId::Agent(id.clone())) == Island::Pill && self.agent(id).is_some_and(|a| a.phase.waits())).then(|| What::Agent(id.clone())),
                To::Sender => self.toast.as_ref().filter(|t| !t.note.aumid.is_empty()).map(|_| What::Note),
                To::Update => None,
            },
            _ => None,
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The badge of an app is that of its first window that has one, or else its number.
    pub fn badge(&self, t: &Task) -> Option<Badge> {
        if !self.cfg.bar.badges {
            return None;
        }
        let number = |id: &str| self.numbers.get(&id.to_lowercase());
        let of_window = || self.wins.iter().filter(|w| t.windows.contains(&w.hwnd)).find_map(|w| number(&w.aumid));
        let picture = t.windows.iter().find_map(|w| self.badges.get(w)).cloned();
        picture.or_else(|| number(&t.id).or_else(of_window).cloned().map(Badge::Number))
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w))
            || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.maker == Maker::T3 && a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    pub fn next_event(&self) -> Option<Soon<'_>> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| Soon { start: e.start, title: &e.title, link: e.link.as_deref() });
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| Soon { start: e.start, title: &e.title, link: smooth_core::ics::meeting(&e.title) });
        let joined = |e: &Soon| self.joined.as_ref().is_some_and(|j| (j.0, Some(j.1.as_str())) == (e.start, e.link));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.start) && !joined(e)).min_by_key(|e| e.start)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
    /// The notifications of each app, the app that wrote last first.
    pub fn heaps(&self) -> Vec<Vec<&os::notify::Note>> {
        if !self.cfg.alerts.by_app {
            return self.notes.iter().map(|n| vec![n]).collect();
        }
        smooth_core::turns::heaps(self.notes.iter().map(heap)).into_iter().map(|h| h.into_iter().map(|i| &self.notes[i]).collect()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn an_app_wears_the_badge_of_one_of_its_windows() {
        let look = os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let task = |windows: &[isize]| Task { id: "a".into(), windows: windows.to_vec(), pinned: true };
        let b = Badge::Picture(Bitmap::new(1, 1, vec![255; 4]));
        st.badges.insert(11, b.clone());
        assert!(st.badge(&task(&[10, 11])).is_some_and(|x| x == b));
        assert!(st.badge(&task(&[10])).is_none() && st.badge(&task(&[])).is_none());
        // A Store app has a number instead, with or without a window.
        st.numbers.insert("shop.chat_x!app".into(), "3".into());
        let shop = Task { id: "Shop.Chat_x!App".into(), windows: vec![], pinned: true };
        assert!(st.badge(&shop) == Some(Badge::Number("3".into())));
        assert!(st.badge(&task(&[10])).is_none());
        st.cfg.bar.badges = false;
        assert!(st.badge(&shop).is_none() && st.badge(&task(&[11])).is_none(), "switched off");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true, link: None }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn a_call_waits_at_the_front_until_somebody_joins() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let link = "https://meet.google.com/abc";
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(600), end: d.at(630), all_day: false, link: Some(link.into()) }];
        st.timer = Some(Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: false });
        let at = |st: &mut State, m| {
            st.now = d.at(m);
            (st.pill(), st.next_event().and_then(|e| e.door(st.now)).is_some(), st.calls())
        };
        assert_eq!(at(&mut st, 580), (Pill::Pair(LiveId::Timer, LiveId::Event), false, false));
        assert_eq!(at(&mut st, 592), (Pill::Pair(LiveId::Timer, LiveId::Event), true, false));
        assert_eq!(at(&mut st, 596), (Pill::Pair(LiveId::Event, LiveId::Timer), true, false));
        assert_eq!(at(&mut st, 600), (Pill::Pair(LiveId::Event, LiveId::Timer), true, true));
        st.joined = Some((d.at(600), link.into()));
        assert_eq!(at(&mut st, 600), (Pill::Timer, false, false));
        // The microphone is always to be seen, and never pushes anything out of the pill.
        st.in_use.microphone = vec!["a".into()];
        assert_eq!((st.pill(), st.bubbles()), (Pill::Timer, vec![LiveId::Mic]));
        st.cfg.live.microphone = false;
        assert!(st.bubbles().is_empty());
    }
    #[test]
    fn activities_share_the_middle() {
        use smooth_core::agents::{Doing, Step, Work};
        use smooth_core::progress::{Kind, Work as Job};
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let step = Step { doing: Doing::Search, what: String::new(), from: 1, to: None };
        let agent = |id: &str, steps| Agent { id: id.into(), phase: Phase::Working, work: Work { steps, ..Default::default() }, ..Default::default() };
        let id = |s: &str| LiveId::Agent(s.into());
        assert_eq!((st.pill(), st.bubbles()), (Pill::Idle, vec![]));
        // It has nothing to tell yet, so the pill stays what it was.
        st.agents = Some(vec![agent("a", vec![])]);
        assert_eq!((st.pill(), st.bubbles()), (Pill::Idle, vec![id("a")]));
        st.agents = Some(vec![agent("a", vec![step.clone()])]);
        assert_eq!((st.pill(), st.bubbles()), (Pill::Agent("a".into()), vec![]));
        st.timer = Some(Timer { total: 60, ends: Instant::now() + Duration::from_secs(60), paused: None, focus: false });
        assert_eq!(st.pill(), Pill::Pair(id("a"), LiveId::Timer));
        st.agents = Some(vec![agent("a", vec![step.clone()]), agent("b", vec![step])]);
        assert_eq!((st.pill(), st.bubbles()), (Pill::Pair(id("a"), LiveId::Timer), vec![id("b")]));
        assert_eq!((st.place_of(&id("b")), st.place_of(&id("a"))), (Island::Bubble(0), Island::Pill));
        st.lead = Some(id("b"));
        assert_eq!((st.pill(), st.bubbles()), (Pill::Pair(id("b"), id("a")), vec![LiveId::Timer]));
        // A download comes after all that has more to say.
        st.work = vec![Job { id: "d".into(), kind: Kind::Download, title: "a.zip".into(), done: Some(0.5), size: 1, speed: 1, seconds: 9, over: None, path: String::new(), window: 0, pid: 0 }];
        assert_eq!(st.bubbles(), [LiveId::Timer, LiveId::Work("d".into())]);
        st.work.clear();
        // A code has the pill for a moment, then waits beside it.
        let code = |left| Some(Code { digits: "123456".into(), from: String::new(), copied: false, until: Instant::now() + Duration::from_secs(left) });
        st.code = code(45);
        assert_eq!(st.pill(), Pill::Code);
        st.code = code(20);
        assert_eq!((st.pill(), st.bubbles()), (Pill::Pair(id("b"), id("a")), vec![LiveId::Timer, LiveId::Code]));
        (st.agents, st.timer) = (None, None);
        assert_eq!((st.pill(), st.bubbles()), (Pill::Code, vec![]));
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false, link: None }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
