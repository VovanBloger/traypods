//! One STA event loop for audio events, cards and the paired Mini 2.
//! Manual launches keep the output. Only the login shortcut requests --tray.
#[cfg(feature = "mini2")]
use crate::mini::{self, Mini};
use crate::{
    audio,
    battery::{self, Charge, Presence, Sample},
    card::{Card, Panel},
    devices::{self, Device, Kind, Volume},
    events::{self, AudioEvents, Bluetooth},
    location::{self, Restart},
    models::{Appearance, FifineColor, StationColor},
    os::{self, Handle, Task},
    placement::{CardSize, CardStyle, Position},
    policy::{self, Decision, Policy, Progress, Request},
    prefs::{Chord, Settings, OSD, SWITCH},
    theme::{self, Theme},
    ui::{self, Ui},
    update::{self, Action, Failure, Updater},
};
use alloc::{string::String, vec::Vec};
use core::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::Threading::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
#[cfg(not(feature = "models-local"))]
const STOP_NAME: *const u16 = w!("Local\\TrayPods.Audio.Stop.1");
#[cfg(feature = "models-local")]
const STOP_NAME: *const u16 = w!("Local\\TrayPods.PackLab.Stop.1");
#[cfg(feature = "models-local")]
const APP_LOCK: *const u16 = w!("Local\\TrayPods.PackLab.1");
#[cfg(not(feature = "models-local"))]
const APP_LOCK: *const u16 = w!("Local\\TrayPods.Audio.1");
const MENU_NAME: *const u16 = w!("Local\\TrayPods.Audio.Menu.1");
const RECHECK: usize = 4;
const UPDATE_TIMER: usize = 7;
#[cfg(feature = "airpods-controls")]
const LISTENING_TIMER: usize = 9;
#[cfg(feature = "airpods-controls")]
use crate::noise::control as modes;
// Keep the first deadline in a burst. Changing ids makes a queued WM_TIMER
// harmless after KillTimer, even if another endpoint is already bound.
const FIRST_VOLUME_TIMER: usize = 0x1000;
#[derive(Default)]
struct VolumeUpdates {
    id: usize,
    armed: bool,
    subscribed: bool,
}
impl VolumeUpdates {
    fn queue(&mut self, set: impl FnOnce(usize) -> bool) -> bool {
        if !self.armed {
            self.id = self.id.wrapping_add(1).max(FIRST_VOLUME_TIMER);
            self.armed = set(self.id);
        }
        self.armed
    }
    fn take(&mut self, id: usize) -> bool {
        id == self.id && core::mem::take(&mut self.armed)
    }
}
#[cfg(feature = "mini2")]
const MINI_TIMER: usize = 6;
#[cfg(feature = "mini2")]
#[path = "mini_ui.rs"]
mod mini_ui;
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Mode {
    Normal,
    Observe,
    Demo(Kind, Appearance),
}
struct App {
    mode: Mode,
    paused: bool,
    settings: Settings,
    list: Vec<Device>,
    current: String,
    volume: Option<Volume>,
    #[cfg(test)]
    fake_level: Option<(u8, bool)>,
    last_level: Option<(u8, bool)>,
    updates: VolumeUpdates,
    updater: Updater,
    picker: Option<location::Picker>,
    #[cfg(feature = "airpods-controls")]
    mode_change: Option<modes::Job>,
    models: crate::library::Queue,
    sink: Option<AudioEvents>,
    ble: Option<Bluetooth>,
    next_scan: u64,
    refresh_at: u64,
    presence: Presence,
    pending: Option<Request>,
    #[cfg(feature = "mini2")]
    mini: Option<Mini>,
    job: Option<Task<bool>>,
    policy: Policy,
    edit: Option<String>,
    card_id: String,
    ui: Ui,
}
impl App {
    fn start(mode: Mode) -> Option<Self> {
        Self::start_on(Ui::new()?, mode, None)
    }
    fn start_on(mut ui: Ui, mode: Mode, sample_theme: Option<Theme>) -> Option<Self> {
        let demo = matches!(mode, Mode::Demo(..));
        let mut settings = if demo {
            Settings::default()
        } else {
            Settings::load()
        };
        settings.language.apply();
        if !demo {
            settings.catalog = crate::catalog::startup()
        } else if let Some(theme) = sample_theme {
            settings.style.theme = theme;
        }
        ui.primary = settings.primary;
        ui.style = settings.style;
        // At sign-in the audio service can still be starting. Keep the tray
        // alive and allow the station's bounded retry policy to run.
        let list = if demo {
            Vec::new()
        } else {
            devices::list().unwrap_or_default()
        };
        settings.discover(&list);
        let sink = if demo {
            None
        } else {
            events::bind(ui.host);
            AudioEvents::start()
        };
        let mut failed = 0;
        let mut updater = Updater::new(os::clock());
        if mode == Mode::Normal {
            updater.restore_cache();
            if matches!(updater.view(), update::View::Available(_)) {
                ui.mark_update();
            }
            ui.tray();
            failed = ui.register(&settings, &list);
        }
        let mut app = Self {
            mode,
            paused: false,
            settings,
            list,
            current: String::new(),
            volume: None,
            #[cfg(test)]
            fake_level: None,
            last_level: None,
            updates: VolumeUpdates::default(),
            updater,
            picker: None,
            #[cfg(feature = "airpods-controls")]
            mode_change: None,
            models: Default::default(),
            sink,
            ble: None,
            next_scan: 0,
            refresh_at: 0,
            presence: Presence::default(),
            pending: None,
            #[cfg(feature = "mini2")]
            mini: None,
            job: None,
            policy: Policy::default(),
            edit: None,
            card_id: String::new(),
            ui,
        };
        let now = os::clock();
        if !demo {
            app.bind_volume(audio::current().unwrap_or_default())
        }
        // Existing nearby devices can be announced on launch but must not
        // silently take over an already chosen output.
        app.policy.manual(now);
        app.refresh_at = now + 45_000;
        app.ui.timer(ui::WAKE_TIMER, 1200);
        app.sync_models(now);
        if let Mode::Demo(kind, appearance) = mode {
            app.ui.show(Card {
                panel: Panel::Device(kind),
                appearance,
                title: match kind {
                    Kind::Max => "AirPods Max",
                    Kind::Buds => "AirPods Pro",
                    Kind::Phones => "Vault White",
                    Kind::Mini => tr!(StationMini),
                    Kind::Tower => tr!(StationMax),
                    Kind::Speaker if matches!(appearance, Appearance::Fifine(_)) => {
                        "FIFINE Microphone"
                    }
                    Kind::Speaker => tr!(Speakers),
                }
                .into(),
                line: tr!(Demo).into(),
                power: match kind {
                    Kind::Buds => Some(Charge::Estimate(70, Some(80))),
                    Kind::Max => Some(Charge::Estimate(90, None)),
                    _ => None,
                },
                level: None,
                ok: true,
                connect: false,
            });
        } else {
            app.ensure_watcher(now);
            if failed > 0 {
                app.status(tr!(KeysBusy), tr!(ChooseOtherKeys))
            }
        }
        Some(app)
    }
    fn normal(&self) -> bool {
        self.mode == Mode::Normal && !self.paused
    }
    fn ensure_watcher(&mut self, now: u64) {
        if self.paused || matches!(self.mode, Mode::Demo(..)) {
            return;
        }
        if !self.list.iter().any(|d| d.apple.is_some()) {
            self.ble = None;
            self.presence.forget();
            return;
        }
        if self.ble.as_ref().is_some_and(Bluetooth::running) || now < self.next_scan {
            return;
        }
        self.ble = None;
        self.presence.forget();
        self.ble = Bluetooth::start();
        self.next_scan = now + 25_000;
    }
    fn bind_volume(&mut self, id: String) {
        if self.current == id && self.volume.is_some() && self.updates.subscribed {
            return;
        }
        self.unbind_volume();
        if self
            .ui
            .popup
            .content
            .as_ref()
            .is_some_and(|c| c.level.is_some())
            && self.card_id != id
        {
            self.ui.hide()
        }
        self.current = id;
        self.volume = if self.current.is_empty() {
            None
        } else {
            Volume::open(&self.current)
        };
        self.updates.subscribed = self.volume.as_ref().is_some_and(Volume::subscribe);
        self.last_level = self.read_level();
        if self.last_level.is_none() {
            self.unbind_volume();
        }
    }
    fn unbind_volume(&mut self) {
        if self.updates.take(self.updates.id) {
            self.ui.timer(self.updates.id, 0);
        }
        if let Some(v) = self.volume.take() {
            if self.updates.subscribed {
                v.unsubscribe()
            }
        }
        self.updates.subscribed = false;
    }
    fn read_level(&self) -> Option<(u8, bool)> {
        #[cfg(test)]
        if self.ui.offscreen && self.volume.is_none() {
            return self.fake_level;
        }
        self.volume.as_ref().and_then(Volume::read)
    }
    fn volume_change(&mut self) {
        if !self.normal() || self.edit.is_some() || self.current.is_empty() {
            return;
        }
        // Match the animation timer without requesting a new OS timer resolution.
        if !self.updates.queue(|id| self.ui.arm(id, 15)) {
            self.show_volume(false);
        }
    }
    fn device(&self, id: &str) -> Option<&Device> {
        self.list.iter().find(|d| d.id == id)
    }
    fn appearance(&self, d: &Device) -> crate::models::Appearance {
        let product = self.settings.product_appearance(d);
        if product != Appearance::Neutral {
            return product;
        }
        if let Some((_, style)) = d.apple.and_then(crate::models::beats) {
            return Appearance::Beats(style);
        }
        let Some(pid) = d.apple else {
            if d.kind == Kind::Buds && !d.name.to_ascii_lowercase().contains("pro") {
                return crate::models::Appearance::OpenFit;
            }
            return Default::default();
        };
        if battery::match_device(&self.list, pid).is_some() {
            self.presence.appearance(pid, os::clock())
        } else {
            crate::models::AirPods::from_pid(pid)
                .map(|m| m.appearance(None))
                .unwrap_or_default()
        }
    }
    fn charge(&self, d: &Device) -> Option<Charge> {
        self.charge_at(d, os::clock())
    }
    fn charge_at(&self, d: &Device, now: u64) -> Option<Charge> {
        let level = self.presence.charge(d, now);
        if matches!(level, Some(Charge::Estimate(..)))
            && d.apple
                .and_then(|pid| battery::match_device(&self.list, pid))
                .is_none()
        {
            None
        } else {
            level
        }
    }
    fn status(&mut self, title: &str, text: &str) {
        if self.normal() && self.edit.is_none() {
            self.ui.show(Card::status(title, text))
        }
    }
    fn device_card(&mut self, id: &str, hint: Option<&str>) {
        if !self.normal() || self.edit.is_some() {
            return;
        }
        let Some(d) = self.device(id) else { return };
        let selected = self.current == id && d.active;
        let reuse_watch = hint.is_none()
            && self.card_id == id
            && crate::noise::supports(d)
            && !self.ui.popup.closing
            && !self.ui.popup.preview
            && self.ui.popup.watch.is_some();
        let watch = if hint.is_none() && !reuse_watch {
            crate::noise::Watch::open(d)
        } else {
            None
        };
        let line = hint.unwrap_or(if selected {
            match d.kind {
                Kind::Mini | Kind::Tower => tr!(SpeakerConnected),
                Kind::Speaker => tr!(OutputSelected),
                _ => tr!(HeadphonesConnected),
            }
        } else if d.active {
            tr!(Available)
        } else {
            tr!(Nearby)
        });
        let c = Card {
            panel: Panel::Device(d.kind),
            appearance: self.appearance(d),
            title: d.card_name().into(),
            line: line.into(),
            power: self.charge(d),
            level: if selected { self.read_level() } else { None },
            ok: selected && hint.is_none(),
            connect: !d.active && d.bluetooth && hint.is_none(),
        };
        self.card_id = id.into();
        if selected {
            self.last_level = c.level;
            if c.level.is_none() {
                self.unbind_volume();
            }
        }
        let watch = if reuse_watch {
            self.ui.popup.watch.take()
        } else {
            watch
        };
        self.ui.show_device(c, watch);
    }
    fn show_volume(&mut self, explicit: bool) {
        if !self.normal() || self.edit.is_some() {
            return;
        }
        self.apply_level(self.read_level(), explicit)
    }
    fn apply_level(&mut self, level: Option<(u8, bool)>, explicit: bool) {
        let Some(v) = level else {
            self.last_level = None;
            self.unbind_volume();
            if self
                .ui
                .popup
                .content
                .as_ref()
                .is_some_and(|c| c.level.is_some())
            {
                self.ui.hide();
            }
            if explicit {
                self.status(tr!(NoVolume), tr!(CheckOutput))
            }
            return;
        };
        if !explicit && self.last_level == Some(v) {
            return;
        }
        self.last_level = Some(v);
        if self.card_id == self.current && !self.ui.popup.closing && !self.ui.popup.preview {
            let inline = self.ui.popup.inline_controls();
            if let Some(c) = self.ui.popup.content.as_mut().filter(|c| {
                // Keep input on an active inline slider. A volume key otherwise
                // replaces the device face in the same HWND, never overlaps it.
                (matches!(c.panel, Panel::Device(_))
                    && c.ok
                    && !c.connect
                    && (inline || (!explicit && (!self.settings.hud || c.level.is_none()))))
                    || (!self.settings.hud && !explicit && c.panel.volume())
            }) {
                c.level = Some(v);
                self.ui.repaint();
                return;
            }
        }
        if !explicit && !self.settings.hud {
            return;
        }
        let output = self.device(&self.current);
        let name = output.map_or(tr!(Volume), Device::short_name).into();
        let kind = output.map_or(Kind::Speaker, |d| d.kind);
        let appearance = output.map(|d| self.appearance(d)).unwrap_or_default();
        self.card_id = self.current.clone();
        self.ui.show(Card {
            panel: if self.settings.island {
                Panel::Island(kind)
            } else {
                Panel::Volume(kind)
            },
            appearance,
            title: name,
            line: String::new(),
            power: None,
            level: Some(v),
            ok: true,
            connect: false,
        });
    }
    fn slider(&mut self, lp: LPARAM, begin: bool) {
        if self.edit.is_some() || self.ui.popup.closing {
            return;
        }
        let (x, y) = self.ui.pos(lp);
        let Some(c) = &self.ui.popup.content else {
            return;
        };
        if begin && c.close_hit(x, y) {
            if !self.ui.popup.preview && self.pending_target().is_some_and(|id| id == self.card_id)
            {
                self.cancel()
            }
            self.ui.close_card();
            return;
        }
        if !self.normal() || self.ui.popup.preview {
            return;
        }
        if begin && c.connect_hit(x, y) {
            let id = self.card_id.clone();
            self.command(&id);
            return;
        }
        if self.card_id != self.current {
            return;
        }
        let Some(value) = self.ui.popup.hit_slider(x, y, !begin) else {
            return;
        };
        #[cfg(test)]
        if self.ui.offscreen && self.volume.is_none() {
            self.ui.popup.dragging |= begin;
            self.fake_level = Some((value, false));
            self.show_volume(true);
            return;
        }
        if begin {
            self.ui.popup.dragging = true;
            unsafe {
                SetCapture(self.ui.screen);
            }
        }
        if self.volume.as_ref().is_some_and(|v| v.set(value)) {
            self.show_volume(true)
        }
    }
    fn same_card(&self, id: &str) -> bool {
        !self.ui.popup.preview
            && !self.ui.popup.closing
            && self.card_id == id
            && self
                .ui
                .popup
                .content
                .as_ref()
                .is_some_and(|c| matches!(c.panel, Panel::Device(_)))
    }
    // A visible card can outlive its last advertisement or the endpoint itself.
    // Refresh in memory without restarting the animation or its close timer.
    fn sync_card_power(&mut self, now: u64) {
        if !self.same_card(&self.card_id) {
            return;
        }
        let power = self
            .device(&self.card_id)
            .and_then(|d| self.charge_at(d, now));
        if let Some(card) = self.ui.popup.content.as_mut() {
            if card.power != power {
                card.power = power;
                self.ui.paint(now, true);
            }
        }
    }
    fn beacon(&mut self, s: Sample, now: u64) {
        if self.paused || self.ble.is_none() {
            return;
        }
        let Some(index) = battery::match_device(&self.list, s.pid) else {
            return;
        };
        let announce = self.presence.update(s, now, self.settings.threshold);
        let d = &self.list[index];
        if self.same_card(&d.id) {
            let power = self.charge(d);
            let appearance = self.appearance(d);
            if let Some(c) = self.ui.popup.content.as_mut() {
                if c.power != power || c.appearance != appearance {
                    c.appearance = appearance;
                    c.power = power;
                    self.ui.paint(now, true)
                }
            }
        }
        if announce {
            self.arrived(index, now, true)
        }
    }
    fn arrived(&mut self, index: usize, now: u64, ble: bool) {
        if !self.normal() || self.ui.popup.preview {
            return;
        }
        let d = &self.list[index];
        let decision = self.policy.decide(
            d,
            &self.settings,
            &self.current,
            now,
            ble,
            self.edit.is_some() || self.pending_target().is_some() || self.ui.popup.dragging,
        );
        let id = d.id.clone();
        match decision {
            Decision::Display => self.device_card(&id, None),
            Decision::Choose | Decision::Connect => self.route(&id, false),
            Decision::Ignore => {}
        }
    }
    fn pending_target(&self) -> Option<&str> {
        #[cfg(feature = "mini2")]
        if self.mini.as_ref().is_some_and(Mini::connecting) {
            return Some(audio::mini_id());
        }
        self.pending.as_ref().map(|p| p.target.as_str())
    }
    fn cancel(&mut self) {
        #[cfg(feature = "mini2")]
        self.cancel_mini();
        self.cancel_generic()
    }
    fn cancel_generic(&mut self) {
        if let Some(q) = self.pending.take() {
            self.policy.remember(&q.target, os::clock());
            self.policy.manual(os::clock());
            if self.same_card(&q.target) {
                self.ui.hide()
            }
        }
        self.ui.timer(RECHECK, 0);
    }
    fn route(&mut self, id: &str, manual: bool) {
        if !self.normal() {
            return;
        }
        if self
            .pending_target()
            .is_some_and(|t| t.eq_ignore_ascii_case(id))
        {
            return;
        }
        self.cancel();
        let now = os::clock();
        if manual {
            self.policy.manual(now)
        }
        self.policy.remember(id, now);
        let Some(d) = self.device(id) else {
            self.status(tr!(Unavailable), tr!(ReconnectDevice));
            return;
        };
        #[cfg(feature = "mini2")]
        if mini::paired_device(d) && manual {
            self.request_mini(now, id);
            return;
        }
        if d.active {
            self.choose(id);
            return;
        }
        if !d.bluetooth {
            self.status(tr!(Unavailable), tr!(CheckDevice));
            return;
        }
        if self.job.as_ref().is_some_and(|job| !job.done()) {
            self.status(tr!(BluetoothBusy), tr!(TryInSeconds));
            return;
        }
        let target = d.id.clone();
        self.job = Task::spawn(move || {
            let Some(_apt) = audio::Apartment::enter() else {
                return false;
            };
            audio::reconnect_output(&target, false)
        });
        if self.job.is_none() {
            self.status(tr!(CannotConnect), tr!(RequestFailed));
            return;
        }
        self.pending = Some(Request {
            target: id.into(),
            previous: self.current.clone(),
            until: now + 9200,
        });
        self.ui.timer(RECHECK, 450);
        self.device_card(id, Some(tr!(Connecting)));
    }
    fn choose(&mut self, id: &str) {
        if !self.normal() {
            return;
        }
        if audio::current().as_deref() != Some(id) && !devices::select(id) {
            self.status(tr!(SwitchFailed), tr!(CheckConnection));
            return;
        }
        self.bind_volume(audio::current().unwrap_or_default());
        if self.current == id {
            self.policy.remember(id, os::clock());
            self.device_card(id, None);
        }
    }
    fn check_request(&mut self, now: u64) {
        let Some(req) = self.pending.take() else {
            return;
        };
        let active = self.device(&req.target).is_some_and(|d| d.active);
        let result = req.poll(&self.current, active, now);
        if result == Progress::Wait {
            self.pending = Some(req);
            return;
        }
        let id = req.target;
        self.ui.timer(RECHECK, 0);
        self.policy.remember(&id, now);
        match result {
            Progress::Ready => self.choose(&id),
            Progress::Cancel => {
                self.policy.manual(now);
                if self.same_card(&id) {
                    self.ui.hide()
                }
            }
            Progress::Timeout => self.status(tr!(Disconnected), tr!(CheckPairing)),
            Progress::Wait => {}
        }
    }
    fn refresh(&mut self, now: u64, announce: bool) {
        #[cfg(test)]
        if self.ui.offscreen {
            // An isolated tray fixture must never discover real endpoints.
            return;
        }
        if self.paused || matches!(self.mode, Mode::Demo(..)) {
            return;
        }
        let Some(ds) = devices::list() else {
            self.check_request(now);
            return;
        };
        let id = audio::current().unwrap_or_default();
        let changed = !self.current.is_empty() && !id.is_empty() && self.current != id;
        // A deliberate switch in the Windows flyout wins too. An automatic
        // fallback when a device disappears during wake is not a user choice.
        #[cfg(feature = "mini2")]
        if changed
            && !id.eq_ignore_ascii_case(audio::mini_id())
            && self.mini.as_ref().is_some_and(|m| m.control.watching())
            && ds.iter().any(|d| d.active && d.id == self.current)
        {
            self.cancel_mini();
        }
        let layout =
            self.list.len() != ds.len() || self.list.iter().zip(&ds).any(|(a, b)| a.id != b.id);
        self.settings.discover(&ds);
        let candidate = policy::arrival(&self.list, &ds, &id, &self.settings).map(|d| d.id.clone());
        let was_pending = self.pending_target().is_some();
        if changed && candidate.as_deref() != Some(id.as_str()) && !was_pending {
            self.policy.manual(now)
        }
        let was_waiting = self.list.iter().any(|d| {
            !d.active && self.same_card(&d.id) && ds.iter().any(|v| v.id == d.id && v.active)
        });
        let switched = announce
            && !was_pending
            && !was_waiting
            && candidate.is_none()
            && self.normal()
            && self.edit.is_none()
            && !self.ui.popup.dragging
            && self.policy.show_switch(&ds, &self.current, &id, now);
        if layout {
            self.presence.forget();
            if self.normal() {
                self.ui.register(&self.settings, &ds);
            }
        }
        self.list = ds;
        #[cfg(feature = "airpods-controls")]
        if self
            .mode_change
            .as_ref()
            .is_some_and(|job| !self.list.iter().any(|d| job.target.matches(d)))
        {
            self.cancel_mode();
        }
        if self.ui.popup.watch.is_some()
            && !self
                .list
                .iter()
                .any(|d| d.id == self.card_id && crate::noise::supports(d))
        {
            self.ui.popup.watch = None;
            self.ui.paint(now, true);
        }
        self.bind_volume(id);
        self.sync_models(now);
        self.ensure_watcher(now);
        self.sync_card_power(now);
        self.refresh_at = now + 45_000;
        self.check_request(now);
        if was_pending || !announce || self.ui.popup.preview {
            return;
        }
        if was_waiting {
            self.device_card(&self.card_id.clone(), None)
        } else if switched {
            self.device_card(&self.current.clone(), None)
        }
        if let Some(id) = candidate {
            if let Some(i) = self.list.iter().position(|d| d.id == id) {
                self.arrived(i, now, false)
            }
        }
    }
    fn restore_audio_events(&mut self) {
        #[cfg(test)]
        if self.ui.offscreen {
            return;
        }
        if self.sink.is_none() {
            self.sink = AudioEvents::start()
        }
    }
    // Only currently connected outputs (or an explicit demo) request data.
    // A nearby beacon or a disconnected, remembered endpoint cannot trigger a download.
    fn sync_models(&mut self, now: u64) {
        use crate::mesh::Family;
        let mut active = 0;
        let mut focus = 0;
        match self.mode {
            Mode::Normal if !self.paused => {
                #[cfg(feature = "device-catalog")]
                self.models.products.begin();
                for d in self.list.iter().filter(|d| d.active) {
                    #[cfg(feature = "device-catalog")]
                    if self
                        .models
                        .products
                        .request(&self.settings, d, d.id == self.current)
                    {
                        continue;
                    }
                    if let Some(f) = Family::find(d.kind, self.appearance(d)) {
                        active |= f.bit();
                        if d.id == self.current {
                            focus = f.bit()
                        }
                    }
                }
            }
            Mode::Demo(kind, a) => {
                active = Family::find(kind, a).map_or(0, Family::bit);
            }
            _ => return,
        }
        #[cfg(feature = "device-catalog")]
        if self.normal() {
            self.models.products.launch(now)
        }
        self.models.sync(active, focus, now)
    }
    #[cfg(feature = "device-catalog")]
    fn poll_products(&mut self, now: u64) {
        if !self.models.products.poll(&mut self.settings, now) {
            return;
        }
        if let Some(device) = self.device(&self.card_id) {
            let appearance = self.appearance(device);
            self.ui.product_ready(appearance, now)
        }
    }
    fn tick(&mut self, now: u64) {
        if !self.paused {
            #[cfg(feature = "device-catalog")]
            self.poll_products(now);
            let changed = self.models.poll(now);
            if changed != 0 {
                self.ui.models_ready(changed, now)
            }
        }
        if matches!(self.mode, Mode::Demo(..)) || self.paused {
            return;
        }
        if self.normal() && !self.ui.shell_ok {
            self.ui.tray()
        }
        #[cfg(feature = "mini2")]
        self.maintain_mini(now);
        self.sync_card_power(now);
        if !self.updates.subscribed && !self.current.is_empty() {
            let before = self.last_level;
            let id = audio::current().unwrap_or_else(|| self.current.clone());
            let same = id == self.current;
            self.bind_volume(id);
            // A failed subscription should not leave a visible slider stale.
            if same && self.last_level != before && self.ui.popup.content.is_some() {
                let fresh = self.last_level;
                self.last_level = before;
                self.apply_level(fresh, false);
            }
        }
        if self.sink.is_none() {
            self.restore_audio_events();
            self.refresh(now, false)
        } else if now >= self.refresh_at || self.list.is_empty() {
            self.refresh(now, true)
        }
        if self.job.as_ref().is_some_and(Task::done) {
            if let Some(job) = self.job.take() {
                let _ = job.join(0);
            }
        }
        if now >= self.next_scan {
            self.ensure_watcher(now)
        }
        self.check_request(now);
    }
    fn command(&mut self, id: &str) {
        if !self.normal() || self.edit.is_some() {
            return;
        }
        self.refresh(os::clock(), false);
        match id {
            SWITCH => {
                if let Some(d) = self.settings.next(&self.list, &self.current) {
                    self.route(&d.id.clone(), true);
                } else {
                    self.status(tr!(OnlyOutput), tr!(CyclePath))
                }
            }
            OSD => self.show_volume(true),
            _ => self.route(id, true),
        }
    }
    fn hotkey(&mut self, key: i32, lp: LPARAM) {
        if !self.normal() || !self.ui.reserved(key) || self.edit.is_some() {
            return;
        }
        let Some(r) = self.settings.rules.get((key - ui::BIND) as usize) else {
            return;
        };
        if r.hot
            .is_some_and(|k| k.vk == ((lp >> 16) & 0xffff) as u32 && k.mods == (lp & 0xffff) as u32)
        {
            self.command(&r.id.clone())
        }
    }
    fn commit_settings(&mut self, next: Settings, failure: &str) -> bool {
        if !next.save() {
            self.status(failure, tr!(NoFolderAccess));
            return false;
        }
        self.ui.primary = next.primary;
        self.ui.style = next.style;
        self.settings = next;
        true
    }
    fn save_hotkey(&mut self, index: usize, hot: Option<Chord>) {
        if !self.normal() {
            return;
        }
        let mut next = self.settings.clone();
        next.rules[index].hot = hot;
        self.ui.register(&next, &self.list);
        if hot.is_some() && !self.ui.reserved(ui::BIND + index as i32) {
            self.status(tr!(ShortcutBusy), tr!(ShortcutKept))
        } else if self.commit_settings(next, tr!(SettingsNotSaved)) {
            let text = hot.map_or_else(|| tr!(ShortcutCleared).into(), Chord::label);
            self.status(tr!(ShortcutSaved), &text);
            return;
        }
        self.ui.register(&self.settings, &self.list);
    }
    fn editor(&mut self, id: &str) {
        self.edit = Some(id.into());
        let title = match id {
            SWITCH => tr!(NextOutput),
            OSD => tr!(Volume),
            _ => self.device(id).map_or(tr!(Output), Device::short_name),
        };
        let mut c = Card::status(title, tr!(PressShortcut));
        c.panel = Panel::Key;
        self.ui.show(c);
        if self.ui.popup.content.is_none() {
            self.edit = None
        }
    }
    fn keydown(&mut self, vk: u32) {
        let Some(id) = self.edit.as_deref() else {
            return;
        };
        if matches!(vk,16..=18|91|92|160..=165) {
            return;
        }
        if vk == VK_ESCAPE as u32 {
            self.dismiss();
            return;
        }
        let hot = if vk == VK_DELETE as u32 {
            None
        } else {
            let Some(c) = Chord::from_keydown(vk) else {
                if let Some(v) = self.ui.popup.content.as_mut() {
                    v.line = tr!(ShortcutHint).into();
                    self.ui.paint(os::clock(), true)
                }
                return;
            };
            if self.settings.conflict(id, c) {
                if let Some(v) = self.ui.popup.content.as_mut() {
                    v.line = tr!(ShortcutTaken).into();
                    self.ui.paint(os::clock(), true)
                }
                return;
            }
            Some(c)
        };
        let index = self.settings.rules.iter().position(|r| r.id == id);
        self.dismiss();
        if let Some(i) = index {
            self.save_hotkey(i, hot)
        }
    }
    fn dismiss(&mut self) {
        self.edit = None;
        self.ui.hide()
    }
    fn set_color(&mut self, mut next: Settings, id: &str, index: usize) {
        let Some(d) = self.device(id) else { return };
        let label = if let Some(look) = next.look(d) {
            let Some(palette) = look.model.finishes.get(index) else {
                return;
            };
            let Some(rule) = next.edit(id) else { return };
            rule.finish = index as u8;
            rule.color = None;
            palette.label.as_str()
        } else if d.fifine() {
            let Some(&color) = FifineColor::ALL.get(index) else {
                return;
            };
            let Some(rule) = next.edit(id) else {
                return;
            };
            rule.finish = index as u8;
            rule.color = None;
            color.label()
        } else {
            if next.station_color(d).is_none() {
                return;
            }
            let Some(&color) = StationColor::ALL.get(index) else {
                return;
            };
            let Some(rule) = next.edit(id) else { return };
            rule.color = Some(color);
            rule.finish = 0;
            color.label()
        };
        if self.commit_settings(next, tr!(ColorNotSaved)) {
            self.device_card(id, Some(&tr!(ColorPicked, label)));
        }
    }
    fn card_example(&mut self, primary: bool, style: CardStyle) {
        // Preview alone must not write preferences or affect routing.
        if primary != self.settings.primary || style != self.settings.style {
            let mut next = self.settings.clone();
            next.primary = primary;
            next.style = style;
            if !self.commit_settings(next, tr!(CardNotSaved)) {
                return;
            }
        }
        let mut c = Card::status(tr!(Output), tr!(Preview));
        c.panel = Panel::Device(Kind::Speaker);
        c.ok = true;
        if let Some(d) = self.device(&self.current) {
            c.title = d.card_name().into();
            c.panel = Panel::Device(d.kind);
            c.appearance = self.appearance(d);
            c.power = self.charge(d);
        }
        self.ui.hide();
        self.ui.show(c);
        self.ui.popup.preview = true;
    }
    fn poll_updates(&mut self) -> Option<Restart> {
        if !self.normal() || self.edit.is_some() || self.pending_target().is_some() {
            return None;
        }
        // A file dialog can stay open while the user continues listening.
        // Never install an update or switch folders while another handoff is pending.
        if let Some(picker) = self.picker.as_ref() {
            if self.paused || !picker.done() {
                return None;
            }
            self.ui.timer(UPDATE_TIMER, 0);
            let choice = location::selection(self.picker.take()?.response());
            match choice.and_then(|dir| dir.map(location::Move::prepare).transpose()) {
                Ok(Some(next)) => return Some(Restart::Move(next)),
                Ok(None) => {}
                Err(e) => self.status(tr!(FolderUnchanged), e.message()),
            }
            return None;
        }
        let was_busy = self.updater.busy();
        let action = self.updater.poll(os::clock(), self.settings.auto_updates);
        if was_busy && !self.updater.busy() {
            self.ui.timer(UPDATE_TIMER, 0);
        }
        match action {
            Action::Quiet => {}
            #[cfg(feature = "airpods-bridge")]
            Action::Wizard(result) => {
                if let Err(err) = result {
                    self.status(
                        tr!(AirPodsSetup),
                        match err {
                            Failure::Network => tr!(GithubDownload),
                            Failure::Authenticity => tr!(VerificationFailed),
                            Failure::Folder => tr!(CheckFolder),
                        },
                    );
                }
            }
            Action::Switch(handoff) => return Some(Restart::Update(handoff)),
            Action::UpToDate => {
                self.status(&format!("TrayPods {}", update::CURRENT), tr!(UpToDate))
            }
            Action::Offer(version) => {
                self.ui.mark_update();
                self.ui.release_notice(&version.label());
            }
            Action::Error(failure) => self.status(
                tr!(UpdateFailed),
                match failure {
                    Failure::Network => tr!(GithubUnavailable),
                    Failure::Authenticity => tr!(VerificationFailed),
                    Failure::Folder => tr!(CheckExeFolder),
                },
            ),
        }
        None
    }
    #[cfg(feature = "airpods-controls")]
    fn cancel_mode(&mut self) {
        self.ui.timer(LISTENING_TIMER, 0);
        self.ui.selected_mode.take();
        self.mode_change.take();
    }
    #[cfg(feature = "airpods-controls")]
    fn choose_mode(&mut self, index: usize, offset: u32) {
        let Some(job) = self.ui.selected_mode.take() else {
            return;
        };
        let Some((mode, _)) = modes::CHOICES.get((offset - ui::NOISE) as usize) else {
            return;
        };
        if !self.normal() || self.mode_change.is_some() {
            return;
        }
        let Some(d) = self.list.get(index).filter(|d| job.target.matches(d)) else {
            return;
        };
        if self.ui.arm(LISTENING_TIMER, 45) && job.start(d, *mode) {
            self.mode_change = Some(job);
        } else {
            self.cancel_mode();
            self.status("AirPods", tr!(ModeUnknown));
        }
    }
    #[cfg(feature = "airpods-controls")]
    fn poll_mode(&mut self) {
        if self.mode_change.as_ref().is_some_and(|j| !j.done()) {
            return;
        }
        self.ui.timer(LISTENING_TIMER, 0);
        let Some(job) = self.mode_change.take() else {
            return;
        };
        if !self.normal() {
            return;
        }
        let Some(d) = self.list.iter().find(|d| job.target.matches(d)) else {
            return;
        };
        let title: String = d.short_name().into();
        let result = job.finish();
        let status = modes::CHOICES
            .iter()
            .find(|(m, _)| Some(*m) == result)
            .map_or(tr!(ModeUnknown), |(_, label)| crate::i18n::text(*label));
        self.status(&title, status);
    }
    fn menu(&mut self) -> bool {
        if !self.normal() {
            return true;
        }
        self.dismiss();
        let now = os::clock();
        self.updater
            .refresh_if_stale(now, self.settings.auto_updates);
        self.refresh(now, false);
        self.ui.release = self.updater.view();
        self.ui.startup = crate::startup::current();
        let (cmd, cycle) = self.ui.menu(
            &self.list,
            &self.settings,
            &self.current,
            |d| (self.charge(d), self.appearance(d)),
            self.ble.as_ref().is_some_and(Bluetooth::running),
            self.pending_target(),
        );
        let keep = self.finish_menu(cmd, cycle);
        // A failed preferences write or a stale selection can skip dispatch.
        #[cfg(feature = "airpods-controls")]
        self.ui.selected_mode.take();
        keep
    }
    fn finish_menu(&mut self, cmd: u32, cycle: Option<Settings>) -> bool {
        if !self.normal() {
            return true;
        }
        // Apply the whole selection before dispatching e.g. "Next output".
        // Changing membership alone never rebinds keys or routes audio.
        if let Some(next) = cycle {
            if !self.commit_settings(next, tr!(OutputsNotSaved)) {
                return cmd != ui::EXIT;
            }
        }
        self.menu_action(cmd)
    }
    fn show_from_menu(&mut self, id: &str) {
        let pending = self
            .pending_target()
            .is_some_and(|t| t.eq_ignore_ascii_case(id));
        self.device_card(id, pending.then_some(tr!(Connecting)));
    }
    fn menu_action(&mut self, cmd: u32) -> bool {
        if !self.normal() {
            return true;
        }
        match cmd {
            ui::EXIT => return false,
            ui::LANGUAGE..=ui::LANGUAGE_LAST => {
                let selected = crate::i18n::Language::ALL[(cmd - ui::LANGUAGE) as usize];
                if self.settings.language != selected {
                    let mut next = self.settings.clone();
                    next.language = selected;
                    if self.commit_settings(next, tr!(SettingsNotSaved)) && selected.apply() {
                        self.ui.refresh_tip();
                    }
                }
                // No endpoint refresh, synthetic arrival or shortcut registration.
                return true;
            }
            ui::OPEN_FOLDER | ui::MOVE_FOLDER | ui::UPDATE_INSTALL | ui::UPDATE_CHECK
                if self.picker.is_some() =>
            {
                self.status(tr!(WindowOpen), tr!(FinishFolder))
            }
            ui::OPEN_FOLDER | ui::MOVE_FOLDER => {
                if self.updater.busy() || self.pending_target().is_some() {
                    self.status(tr!(AppBusy), tr!(TrySoon))
                } else {
                    self.picker = location::select(cmd == ui::MOVE_FOLDER);
                    if self.picker.is_some() {
                        self.ui.timer(UPDATE_TIMER, 140);
                    } else {
                        self.status(tr!(AppFolder), location::Error::Picker.message());
                    }
                }
            }
            ui::STARTUP => {
                use crate::startup::State;
                self.ui.startup = crate::startup::change(self.ui.startup);
                match self.ui.startup {
                    State::On => self.status(tr!(StartupOn), tr!(AtSignIn)),
                    State::Off => self.status(tr!(StartupOff), tr!(StaysInTray)),
                    State::Conflict => self.status(tr!(LinkConflict), tr!(CheckStartupLink)),
                    State::Unavailable => {
                        self.status(tr!(StartupUnavailable), tr!(CheckStartupFolder))
                    }
                }
            }
            #[cfg(feature = "airpods-bridge")]
            ui::AIRPODS_SETUP => {
                if self.picker.is_none() && self.pending_target().is_none() && self.updater.wizard()
                {
                    self.ui.timer(UPDATE_TIMER, 140);
                    self.status("AirPods", tr!(CheckingWizard));
                } else {
                    self.status(tr!(AirPodsSetup), tr!(WaitForOperation));
                }
            }
            ui::UPDATE_AUTO => {
                let mut prefs = self.settings.clone();
                prefs.auto_updates = !prefs.auto_updates;
                self.commit_settings(prefs, tr!(SettingsNotSaved));
            }
            ui::UPDATE_CHECK => {
                if self.updater.check(true) {
                    self.ui.timer(UPDATE_TIMER, 140);
                    self.status(tr!(CheckingUpdates), "GitHub · TrayPods")
                } else {
                    self.status(tr!(CheckFailed), tr!(TryLater))
                }
            }
            ui::UPDATE_INSTALL => {
                if self.updater.download() {
                    self.ui.timer(UPDATE_TIMER, 140);
                    self.status(tr!(Downloading), tr!(SettingsKept))
                } else {
                    self.status(tr!(UpdateStartFailed), tr!(RetryUpdate))
                }
            }
            ui::CANCEL => self.cancel(),
            ui::CYCLE => self.command(SWITCH),
            ui::SHOW => self.command(OSD),
            ui::REPLAY => {
                let target = self
                    .device(&self.card_id)
                    .or_else(|| {
                        self.list
                            .iter()
                            .find(|d| d.apple.is_some() && self.charge(d).is_some())
                    })
                    .or_else(|| self.device(&self.current))
                    .or_else(|| self.list.first())
                    .map(|d| d.id.clone());
                if let Some(id) = target {
                    self.show_from_menu(&id);
                }
            }
            ui::PRIMARY | ui::CURSOR | ui::CARD_PREVIEW => {
                let primary = if cmd == ui::CARD_PREVIEW {
                    self.settings.primary
                } else {
                    cmd == ui::PRIMARY
                };
                self.card_example(primary, self.settings.style)
            }
            n if (ui::CARD_THEME..ui::CARD_THEME + Theme::ALL.len() as u32).contains(&n) => {
                let mut style = self.settings.style;
                style.theme = Theme::ALL[(n - ui::CARD_THEME) as usize];
                self.card_example(self.settings.primary, style)
            }
            n if (ui::CARD_SIZE..ui::CARD_SIZE + CardSize::ALL.len() as u32).contains(&n) => {
                let mut style = self.settings.style;
                style.size = CardSize::ALL[(n - ui::CARD_SIZE) as usize];
                self.card_example(self.settings.primary, style)
            }
            n if (ui::CARD_POSITION..ui::CARD_POSITION + Position::ALL.len() as u32)
                .contains(&n) =>
            {
                let mut style = self.settings.style;
                style.position = Position::ALL[(n - ui::CARD_POSITION) as usize];
                self.card_example(self.settings.primary, style)
            }
            ui::EDIT_CYCLE => self.editor(SWITCH),
            ui::EDIT_VOLUME => self.editor(OSD),
            #[cfg(feature = "mini2")]
            ui::MINI_START | ui::MINI_BUFFER => {
                self.station_setting(cmd, self.settings.clone());
            }
            ui::AUTO => {
                let mut prefs = self.settings.clone();
                prefs.automatic = !prefs.automatic;
                if self.commit_settings(prefs, tr!(SettingsNotSaved)) && !self.settings.automatic {
                    self.cancel_generic()
                }
            }
            ui::HUD_BOTTOM | ui::HUD_ISLAND => {
                let island = cmd == ui::HUD_ISLAND;
                if island != self.settings.island {
                    let mut prefs = self.settings.clone();
                    prefs.island = island;
                    if !self.commit_settings(prefs, tr!(SettingsNotSaved)) {
                        return true;
                    }
                }
                self.show_volume(true)
            }
            ui::HUD => {
                let mut prefs = self.settings.clone();
                prefs.hud = !prefs.hud;
                self.commit_settings(prefs, tr!(SettingsNotSaved));
            }
            ui::RADIUS => {
                let mut prefs = self.settings.clone();
                prefs.threshold = match prefs.threshold {
                    -55 => -48,
                    -48 => -65,
                    _ => -55,
                };
                if self.commit_settings(prefs, tr!(SettingsNotSaved)) {
                    self.presence.forget();
                    self.status(
                        tr!(AirPodsSearch),
                        match self.settings.threshold {
                            -48 => tr!(CloseOnly),
                            -65 => tr!(ExtendedRange),
                            _ => tr!(NormalRange),
                        },
                    )
                }
            }
            ui::RESTART => {
                self.ble = None;
                self.next_scan = 0;
                self.ensure_watcher(os::clock());
                if self.ble.is_some() {
                    self.status(tr!(SearchTitle), tr!(RequestSent))
                } else if !self.list.iter().any(|d| d.apple.is_some()) {
                    self.status(tr!(AddHeadphones), tr!(PairFirst))
                } else {
                    self.status(tr!(SearchUnavailable), tr!(CheckBluetooth))
                }
            }
            n if n >= ui::FIRST => {
                let index = (n - ui::FIRST) / ui::ACTIONS;
                if let Some(d) = self.list.get(index as usize) {
                    let id = d.id.clone();
                    match (n - ui::FIRST) % ui::ACTIONS {
                        0 => self.command(&id),
                        1 => self.editor(&id),
                        4 => self.show_from_menu(&id),
                        opt @ (2 | 3) => {
                            let mut prefs = self.settings.clone();
                            if let Some(r) = prefs.edit(&id) {
                                if opt == 2 {
                                    r.in_cycle = !r.in_cycle
                                } else {
                                    r.auto = !r.auto
                                }
                                self.commit_settings(prefs, tr!(SettingsNotSaved));
                            }
                        }
                        #[cfg(feature = "airpods-controls")]
                        opt if opt >= ui::NOISE => self.choose_mode(index as usize, opt),
                        opt => {
                            self.set_color(self.settings.clone(), &id, (opt - ui::COLOR) as usize)
                        }
                    }
                }
            }
            _ => {}
        }
        // TrackPopupMenu can pump device events while this frame is blocked.
        self.ui.timer(ui::DEBOUNCE, 95);
        true
    }
    fn receive(&mut self, msg: &MSG) -> bool {
        let (wp, lp, code) = (msg.wParam, msg.lParam, msg.message);
        if code == ui::REFRESH_THEME && (msg.hwnd == self.ui.host || msg.hwnd == self.ui.screen) {
            if self.settings.language == crate::i18n::Language::WINDOWS
                && self.settings.language.apply()
            {
                self.ui.refresh_tip();
            }
            self.ui.refresh_theme(theme::windows_light);
            return true;
        }
        let now = os::clock();
        if msg.hwnd == self.ui.host {
            match code {
                ui::STOP => return false,
                ui::TRAY_OPEN if self.ui.gesture((lp as u32) & 0xffff) => return self.menu(),
                ui::PAUSE if matches!(self.mode, Mode::Demo(..)) => return false,
                ui::PAUSE => {
                    self.paused = true;
                    #[cfg(feature = "airpods-controls")]
                    self.cancel_mode();
                    self.cancel();
                    #[cfg(feature = "mini2")]
                    if let Some(mini) = self.mini.as_mut() {
                        mini.pause();
                    }
                    self.dismiss();
                    self.ble = None;
                    self.sink = None;
                    self.presence.forget();
                    self.bind_volume(String::new())
                }
                ui::RESUME if matches!(self.mode, Mode::Demo(..)) => return false,
                ui::RESUME => {
                    self.paused = false;
                    self.updater
                        .refresh_if_stale(now, self.settings.auto_updates);
                    #[cfg(feature = "airpods-controls")]
                    self.cancel_mode();
                    self.next_scan = 0;
                    self.restore_audio_events();
                    self.policy.settle(now, 8000);
                    self.refresh(now, false);
                    #[cfg(feature = "mini2")]
                    self.resume_mini(now);
                }
                events::DEVICES => {
                    #[cfg(feature = "mini2")]
                    if let Some(m) = &self.mini {
                        m.changed();
                    }
                    self.ui.timer(ui::DEBOUNCE, 95)
                }
                events::VOLUME => self.volume_change(),
                events::BEACON => {
                    if let Some(s) = events::unpack(wp, lp) {
                        self.beacon(s, now)
                    }
                }
                WM_HOTKEY => self.hotkey(wp as i32, lp),
                WM_TIMER if lp == 0 => match wp {
                    ui::WAKE_TIMER => self.tick(now),
                    #[cfg(feature = "airpods-controls")]
                    LISTENING_TIMER => self.poll_mode(),
                    UPDATE_TIMER => {} // polled by execute after the message loop unwinds
                    #[cfg(feature = "mini2")]
                    MINI_TIMER => self.poll_mini(now),
                    ui::FRAME_TIMER => {
                        self.ui.paint(now, false);
                        if self.ui.popup.content.is_none() {
                            self.edit = None
                        }
                    }
                    ui::DEBOUNCE => {
                        self.ui.timer(wp, 0);
                        self.refresh(now, true)
                    }
                    id if self.updates.take(id) => {
                        self.ui.timer(wp, 0);
                        self.show_volume(false)
                    }
                    RECHECK => {
                        if self.pending.is_some() {
                            self.refresh(now, false)
                        } else {
                            self.ui.timer(wp, 0)
                        }
                    }
                    _ => {}
                },
                n if n != 0 && n == self.ui.taskbar && self.normal() => self.ui.tray(),
                _ => return dispatch(msg),
            }
        } else if msg.hwnd == self.ui.screen {
            match code {
                WM_LBUTTONDOWN => self.slider(lp, true),
                WM_MOUSEMOVE if self.ui.popup.dragging => self.slider(lp, false),
                WM_MOUSEMOVE if self.card_id == self.current => self.ui.hover_controls(lp),
                windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => self.ui.leave_controls(),
                WM_LBUTTONUP if self.ui.popup.dragging => {
                    self.ui.popup.dragging = false;
                    unsafe {
                        ReleaseCapture();
                    }
                }
                ui::HIDE if wp == 2 => self.ui.popup.dragging = false,
                ui::HIDE if wp == 0 || self.edit.is_some() => self.dismiss(),
                WM_KEYDOWN | WM_SYSKEYDOWN if self.edit.is_some() => self.keydown(wp as u32),
                WM_RBUTTONUP if self.edit.is_none() => self.ui.close_card(),
                WM_RBUTTONUP => self.dismiss(),
                _ => return dispatch(msg),
            }
        } else {
            return dispatch(msg);
        }
        true
    }
}
impl Drop for App {
    fn drop(&mut self) {
        #[cfg(feature = "airpods-controls")]
        self.cancel_mode();
        events::bind(null_mut());
        #[cfg(feature = "mini2")]
        self.mini.take();
        self.unbind_volume();
        self.ble = None;
        self.sink = None;
    }
}
fn dispatch(m: &MSG) -> bool {
    unsafe {
        TranslateMessage(m);
        DispatchMessageW(m);
    }
    true
}
#[cfg(feature = "mini2")]
fn login(args: &[String]) -> bool {
    matches!(args, [arg] if arg == "--tray")
}
fn mode(args: &[String]) -> Option<Mode> {
    match args {
        [] => Some(Mode::Normal),
        [s] if s == "--tray" || s == "--live" => Some(Mode::Normal),
        [s, k] if s == "--tray" && k == "--keep-output" => Some(Mode::Normal),
        [s] if s == "--rollback" || s == "--move-failed" => Some(Mode::Normal),
        _ if update_ticket(args).is_some() => Some(Mode::Normal),
        [s] if s == "--observe" => Some(Mode::Observe),
        [s] if s == "--demo" => Some(Mode::Demo(Kind::Max, Appearance::SpaceGray)),
        [s] if s == "--demo-pro" => Some(Mode::Demo(Kind::Buds, Appearance::Neutral)),
        [s] if s == "--demo-mini" => Some(Mode::Demo(Kind::Mini, Appearance::Neutral)),
        [s] if s == "--demo-max" => Some(Mode::Demo(Kind::Tower, Appearance::Neutral)),
        [s] if s == "--demo-max-white" => Some(Mode::Demo(
            Kind::Tower,
            Appearance::Station(StationColor::White),
        )),
        [s] if s == "--demo-vault" => Some(Mode::Demo(Kind::Phones, Appearance::Vault)),
        [s] if s == "--demo-fifine" => Some(Mode::Demo(
            Kind::Speaker,
            Appearance::Fifine(FifineColor::Black),
        )),
        [s] if s == "--demo-fifine-white" => Some(Mode::Demo(
            Kind::Speaker,
            Appearance::Fifine(FifineColor::White),
        )),
        _ => None,
    }
}
fn update_ticket(args: &[String]) -> Option<u64> {
    match args {
        [s, ticket, expected]
            if matches!(s.as_str(), "--updated" | "--relocated" | "--installed")
                && expected == update::CURRENT =>
        {
            ticket.parse().ok().filter(|&n| n != 0)
        }
        _ => None,
    }
}
// The named commands should not wait for the 1200 ms health check. The
// auto-reset menu event is consumed by the wait itself. PeekMessage also
// services synchronous Shell callbacks that may produce no queued message.
fn wait_input(stop: &Handle, menu: Option<&Handle>) -> u32 {
    let handles = [stop.0, menu.map_or(null_mut(), |event| event.0)];
    let count = 1 + u32::from(menu.is_some());
    let result = unsafe {
        MsgWaitForMultipleObjectsEx(
            count,
            handles.as_ptr(),
            INFINITE,
            QS_ALLINPUT,
            MWMO_INPUTAVAILABLE,
        )
    };
    if result == WAIT_OBJECT_0 + count {
        // MWMO_INPUTAVAILABLE can prefer an already queued message, even
        // over a signalled handle. Avoid starving --stop or --live during
        // bursts. A zero timeout here only follows an actual queue wake.
        match unsafe { WaitForMultipleObjects(count, handles.as_ptr(), 0, 0) } {
            WAIT_TIMEOUT => 2,
            other => other,
        }
    } else {
        result
    }
}
pub fn execute(args: &[String]) -> i32 {
    #[cfg(not(test))]
    if let [action, slug] = args {
        if action == "--model-data" {
            return if crate::library::send(slug) { 0 } else { 13 };
        }
    }
    // A local sample must never change devices, send stop to the installed
    // controller, register global hotkeys, trigger updates or read Mini2.ini.
    #[cfg(feature = "models-local")]
    if !args.is_empty() && !matches!(mode(args), Some(Mode::Demo(..))) {
        return 2;
    }
    if let Some(code) = location::helper(args) {
        return code;
    }
    if matches!(args,[s] if s=="--update-feed") {
        return if update::send_feed() { 0 } else { 13 };
    }
    #[cfg(feature = "mini2")]
    match args {
        [s] if s == "--inspect" => return mini::inspect(),
        [s] if s == "--probe" => return mini::probe(),
        [a, b] if a == "--probe" && b == "--inspect" => {
            let status = mini::inspect();
            return if status == 0 { mini::probe() } else { status };
        }
        _ => {}
    }
    if matches!(args,[s] if s=="--stop") {
        let Some(stop) = Handle::from(unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, STOP_NAME) })
        else {
            return 1;
        };
        stop.set();
        return 0;
    }
    let Some(mode) = mode(args) else { return 2 };
    let live = matches!(args, [arg] if arg == "--live");
    let Some(_lock) = Handle::from(unsafe { CreateMutexW(null(), 0, APP_LOCK) }) else {
        return 3;
    };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if live {
            if let Some(show) =
                Handle::from(unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, MENU_NAME) })
            {
                show.set();
                return 0;
            }
        }
        return 4;
    }
    let show = if !cfg!(feature = "models-local") && mode == Mode::Normal {
        Handle::from(unsafe { CreateEventW(null(), 0, 0, MENU_NAME) })
    } else {
        None
    };
    let Some(stop) = Handle::from(unsafe { CreateEventW(null(), 1, 0, STOP_NAME) }) else {
        return 5;
    };
    let Some(_rt) = events::Runtime::start() else {
        return 6;
    };
    #[cfg(not(feature = "models-local"))]
    if let Some(exe) = location::first::needed(args) {
        drop(stop);
        drop(show);
        crate::i18n::Language::WINDOWS.apply();
        return location::first::run(exe, _lock);
    }
    #[cfg(not(feature = "models-local"))]
    let launch = App::start(mode);
    #[cfg(feature = "models-local")]
    let launch = if args.is_empty() {
        let Some(ui) = Ui::new() else { return 7 };
        let Some((kind, look, theme)) = ui.choose_sample() else {
            return 0;
        };
        App::start_on(ui, Mode::Demo(kind, look), Some(theme))
    } else {
        App::start(mode)
    };
    let Some(mut app) = launch else {
        return 7;
    };
    let mode = app.mode;
    if mode == Mode::Normal {
        #[cfg(feature = "mini2")]
        app.attach_mini(login(args));
        if live && !app.menu() {
            return 0;
        }
    }
    let until = os::clock()
        + match mode {
            Mode::Demo(..) => 6500,
            Mode::Observe => 15000,
            _ => 0,
        };
    let mut ticket = update_ticket(args);
    if matches!(args,[s] if s=="--rollback") {
        app.status(tr!(UpdateCancelled), tr!(PreviousVersion));
    } else if matches!(args,[s] if s == "--move-failed") {
        app.status(tr!(MoveCancelled), tr!(PreviousFolder));
    }
    let mut msg = MSG::default();
    loop {
        match wait_input(&stop, show.as_ref()) {
            WAIT_OBJECT_0 => break,
            1 => {
                if !app.menu() {
                    break;
                }
                continue;
            }
            2 => {}
            _ => return 8,
        }
        if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } == 0 {
            continue;
        }
        if msg.message == WM_QUIT || !app.receive(&msg) {
            break;
        }
        if msg.message == WM_TIMER
            && msg.hwnd == app.ui.host
            && matches!(msg.wParam, ui::WAKE_TIMER | UPDATE_TIMER)
            && msg.lParam == 0
            && app.normal()
        {
            if let Some(id) = ticket {
                if app.ui.shell_ok {
                    if !update::acknowledge(id) {
                        return 14;
                    }
                    ticket = None;
                    app.status(
                        &format!("TrayPods {}", update::CURRENT),
                        if matches!(args,[s,..] if s=="--installed") {
                            tr!(TrayHint)
                        } else if matches!(args,[s,..] if s=="--relocated") {
                            tr!(NewFolder)
                        } else {
                            tr!(UpdateInstalled)
                        },
                    );
                }
            } else if let Some(handoff) = app.poll_updates() {
                drop(app);
                // Keep the STA alive until the verified startup link is redirected.
                drop(stop);
                drop(show);
                drop(_lock);
                return handoff.finish();
            }
        }
        if matches!(mode, Mode::Demo(..)) && app.ui.popup.content.is_none() {
            break;
        }
        if msg.message == WM_TIMER
            && msg.wParam == ui::WAKE_TIMER
            && mode != Mode::Normal
            && os::clock() >= until
        {
            break;
        }
    }
    if mode == Mode::Observe && app.sink.is_none() {
        return 9;
    }
    0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handoff_requires_the_expected_version_and_never_routes_on_login() {
        for args in [
            vec!["--updated".into(), "1".into(), update::CURRENT.into()],
            vec!["--relocated".into(), "1".into(), update::CURRENT.into()],
            vec!["--installed".into(), "1".into(), update::CURRENT.into()],
            vec!["--move-failed".into()],
            vec!["--rollback".into()],
        ] {
            assert_eq!(mode(&args), Some(Mode::Normal));
            #[cfg(feature = "mini2")]
            assert!(!login(&args));
        }
        for bad in [
            vec!["--relocated".into(), "0".into(), update::CURRENT.into()],
            vec!["--relocated".into(), "1".into(), "0.0.0".into()],
            vec!["--relocated".into(), "D:\\Apps".into()],
            vec!["--installed".into(), "D:\\Apps".into()],
            vec!["--installed".into(), "1".into(), "0.0.0".into()],
            vec![
                "--installed".into(),
                "1".into(),
                update::CURRENT.into(),
                "--tray".into(),
            ],
            vec!["--move-failed".into(), "D:\\Apps".into()],
        ] {
            assert_eq!(mode(&bad), None);
        }
        for ticket in ["0", "", "abc", "-1"] {
            assert_eq!(
                mode(&["--updated".into(), ticket.into(), update::CURRENT.into()]),
                None
            );
        }
        assert_eq!(
            mode(&["--updated".into(), "1".into(), "0.0.0".into()]),
            None
        );
    }
    #[test]
    #[cfg(feature = "mini2")]
    fn only_login_requests_station_and_probe_never_opens_the_tray() {
        for (args, should_choose) in [
            (vec![], false),
            (vec!["--tray".into()], true),
            (vec!["--live".into()], false),
            (vec!["--tray".into(), "--keep-output".into()], false),
        ] {
            assert_eq!(mode(&args), Some(Mode::Normal));
            assert_eq!(login(&args), should_choose);
        }
        #[cfg(not(feature = "models-local"))]
        assert_eq!(execute(&["--probe".into()]), 0);
        #[cfg(feature = "models-local")]
        assert_eq!(execute(&["--probe".into()]), 2);
        for args in [
            vec!["--keep-output".into()],
            vec!["--observe".into(), "--tray".into()],
            vec!["--probe".into(), "--tray".into()],
            vec!["--inspect".into(), "--live".into()],
        ] {
            assert_eq!(execute(&args), 2);
        }
    }
    #[cfg(feature = "models-local")]
    #[test]
    fn sample_build_never_controls_the_real_tray_or_station() {
        for flag in [
            "--inspect",
            "--probe",
            "--stop",
            "--update-feed",
            "--choose-folder",
            "--reveal-file",
            "--observe",
            "--tray",
            "--live",
            "--rollback",
        ] {
            assert_eq!(execute(&[flag.into()]), 2, "{flag}");
        }
        assert_eq!(execute(&["--tray".into(), "--keep-output".into()]), 2);
    }
    #[cfg(not(feature = "mini2"))]
    #[test]
    fn universal_build_has_no_station_commands() {
        for args in [
            vec!["--probe".into()],
            vec!["--inspect".into()],
            vec!["--probe".into(), "--inspect".into()],
        ] {
            assert_eq!(execute(&args), 2);
        }
        assert_eq!(mode(&["--tray".into()]), Some(Mode::Normal));
    }
    #[test]
    fn no_unknown_start_mode() {
        assert_eq!(execute(&["--unknown".into()]), 2);
        assert_eq!(mode(&[]), Some(Mode::Normal));
        assert_eq!(mode(&["--observe".into()]), Some(Mode::Observe));
        assert_eq!(
            mode(&["--demo".into()]),
            Some(Mode::Demo(Kind::Max, Appearance::SpaceGray))
        );
        for (arg, kind, color) in [
            ("--demo-pro", Kind::Buds, Appearance::Neutral),
            ("--demo-mini", Kind::Mini, Appearance::Neutral),
            ("--demo-max", Kind::Tower, Appearance::Neutral),
            (
                "--demo-max-white",
                Kind::Tower,
                Appearance::Station(StationColor::White),
            ),
            ("--demo-vault", Kind::Phones, Appearance::Vault),
            (
                "--demo-fifine",
                Kind::Speaker,
                Appearance::Fifine(FifineColor::Black),
            ),
            (
                "--demo-fifine-white",
                Kind::Speaker,
                Appearance::Fifine(FifineColor::White),
            ),
        ] {
            assert_eq!(mode(&[arg.into()]), Some(Mode::Demo(kind, color)));
        }
        assert_eq!(mode(&["--observe".into(), "--bad".into()]), None);
        assert_eq!(mode(&["--bad".into()]), None);
    }
}

#[cfg(test)]
#[cfg(feature = "mini2")]
#[path = "live.rs"]
mod live;

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tray_tests;
