//! The tray, hotkeys and cards all share one pending connection. The
//! Bluetooth worker only opens a link, routing stays on the main thread.
use super::*;

impl App {
    pub(super) fn attach_mini(&mut self, login: bool) {
        if !self.normal() || self.mini.is_some() {
            return;
        }
        #[cfg(test)]
        if self.ui.offscreen {
            return;
        }
        self.mini = Mini::open();
        if let Some(m) = self.mini.as_mut() {
            let now = os::clock();
            m.start(now, login, &self.settings);
            self.poll_mini(now);
        }
    }

    pub(super) fn maintain_mini(&mut self, now: u64) {
        if !self.normal() {
            return;
        }
        if let Some(m) = self.mini.as_mut() {
            if mini::legacy_open() {
                self.cancel_mini();
                self.mini.take();
                return;
            }
            m.tick_player();
            if self.sink.is_none() {
                m.changed();
            }
            // Fallback if a short timer could not be allocated.
            if m.control.watching() && m.control.waiting_ms(now).is_none() {
                self.poll_mini(now);
            }
        }
    }

    pub(super) fn cancel_mini(&mut self) {
        let Some(m) = self.mini.as_mut() else { return };
        let pending = m.connecting();
        m.control.cancel();
        self.ui.timer(MINI_TIMER, 0);
        if pending {
            let now = os::clock();
            self.policy.remember(audio::mini_id(), now);
            self.policy.manual(now);
            if self.card_id.eq_ignore_ascii_case(audio::mini_id()) && self.same_card(&self.card_id)
            {
                self.ui.hide();
            }
        }
    }

    pub(super) fn request_mini(&mut self, now: u64, id: &str) {
        if self.mini.is_none() {
            self.attach_mini(false);
        }
        let Some(m) = self.mini.as_mut() else {
            self.status(tr!(StationMini), tr!(CloseLegacy));
            return;
        };
        m.control.speaker(now);
        if m.connecting() {
            self.device_card(id, Some(tr!(Connecting)));
        }
        self.poll_mini(now);
    }

    pub(super) fn resume_mini(&mut self, now: u64) {
        if !self.normal() {
            return;
        }
        if self.mini.is_none() {
            self.attach_mini(false);
        }
        let Some(m) = self.mini.as_mut() else { return };
        if m.resume(now, &self.settings) {
            if self.settings.mini_start {
                self.cancel_generic();
            }
            self.poll_mini(now);
        }
    }

    pub(super) fn poll_mini(&mut self, now: u64) {
        if !self.normal() {
            return;
        }
        let Some(m) = self.mini.as_mut() else { return };
        m.control.tick(now);
        let delay = m
            .control
            .waiting_ms(os::clock())
            .unwrap_or_else(|| m.interval());
        self.ui.timer(MINI_TIMER, delay);
        if let Some(problem) = m.control.notification.take() {
            if self.card_id.eq_ignore_ascii_case(audio::mini_id()) && self.same_card(&self.card_id)
            {
                self.ui.hide();
            }
            use crate::blue::Problem;
            let message = if crate::i18n::active() != 0 {
                match problem {
                    Problem::Pair => tr!(MiniPair),
                    Problem::Identity => tr!(MiniIdentity),
                    Problem::Busy => tr!(MiniBusy),
                    Problem::Blocked => tr!(MiniBlocked),
                    Problem::Power => tr!(MiniPower),
                    Problem::Network => {
                        tr!(MiniNetwork)
                    }
                    Problem::Timeout => tr!(MiniTimeout),
                    Problem::Failed => tr!(MiniFailed),
                    Problem::Phones => tr!(PhonesReceiver),
                }
            } else {
                problem.message()
            };
            self.ui.mini_warning(message);
            return;
        }
        if !core::mem::take(&mut m.control.routed) {
            return;
        }
        m.changed();
        self.policy.remember(audio::mini_id(), now);
        self.policy.manual(now);
        self.refresh(now, false);
        if self.current.eq_ignore_ascii_case(audio::mini_id())
            && self.edit.is_none()
            && !self.ui.popup.dragging
        {
            self.device_card(&self.current.clone(), None);
        }
    }

    pub(super) fn station_setting(&mut self, cmd: u32, mut next: Settings) {
        if !self.list.iter().any(mini::paired_device) {
            return;
        }
        if cmd == ui::MINI_START {
            next.mini_start = !next.mini_start;
        } else {
            next.mini_buffer = !next.mini_buffer;
        }
        // The previous behaviour must survive a read-only settings file.
        if !crate::profile::save(&self.settings, &next) {
            self.status(tr!(SettingsNotSaved), tr!(CheckMiniSettings));
            return;
        }
        self.settings = next;
        if cmd == ui::MINI_START {
            if !self.settings.mini_start {
                self.cancel_mini();
            }
        } else if let Some(m) = self.mini.as_mut() {
            m.buffer(self.settings.mini_buffer);
        }
    }
}
