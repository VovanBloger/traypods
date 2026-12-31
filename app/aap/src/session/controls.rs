//! Local UI clients are scoped to this attachment. The host pins one MenuId
//! per authenticated pipe, never accepts IDs from the wire and drops them on
//! client disconnect. A broken UI peer cannot close unrelated USB traffic.
use super::*;
use crate::{
    ipc::IpcError,
    order::{Menu, Pair},
};
use core::sync::atomic::{AtomicU64, Ordering};

const MAX_CLIENTS: usize = 8;
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MenuId(u64);
pub(super) struct Slot {
    pub menu: Menu,
    id: MenuId,
}
type Reply<T> = core::result::Result<T, IpcError>;

impl<T: UsbHciTransport> Session<T> {
    pub(super) fn expire_menus(&mut self, now: u64) {
        self.menus
            .retain(|m| m.menu.deadline() > now && m.menu.connected(&self.core));
    }
    fn clock_for_ui(&mut self, now: u64) -> Reply<()> {
        if self.state != State::Attached || now < self.now {
            return Err(IpcError::NotConnected);
        }
        if self.partial.is_some_and(|t| t <= now) {
            let _ = self.close();
            return Err(IpcError::Timeout);
        }
        self.now = now;
        self.expire_menus(now);
        Ok(())
    }

    /// The approved list is derived independently of the first frame.
    pub fn open_menu(
        &mut self,
        approved: &[Pair],
        now: u64,
        first: &[u8],
    ) -> Reply<(MenuId, Vec<u8>)> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.clock_for_ui(now)?;
        if self.menus.len() >= MAX_CLIENTS {
            return Err(IpcError::Busy);
        }
        let mut menu = Menu::admit(first, approved, now)?;
        let result = menu.call(&mut self.core, now, first);
        if !self.core.healthy() {
            let _ = self.close();
            return Err(IpcError::NotReady);
        }
        let reply = result?;
        let id = MenuId(NEXT.fetch_add(1, Ordering::Relaxed));
        self.menus.push(Slot { menu, id });
        Ok((id, reply))
    }
    pub fn menu_message(&mut self, id: MenuId, now: u64, frame: &[u8]) -> Reply<Vec<u8>> {
        self.clock_for_ui(now)?;
        let i = self
            .menus
            .iter()
            .position(|p| p.id == id)
            .ok_or(IpcError::NotConnected)?;
        let reply = self.menus[i].menu.call(&mut self.core, now, frame);
        if !self.core.healthy() {
            let _ = self.close();
            return Err(IpcError::NotReady);
        }
        if reply.is_err() {
            self.menus.swap_remove(i);
        }
        reply
    }
    pub fn close_menu(&mut self, id: MenuId) {
        self.menus.retain(|p| p.id != id);
    }
    pub fn menu_count(&self) -> usize {
        self.menus.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        lab::{
            call::{pair, prepared},
            ADDR,
        },
        order::Client,
        protocol::Mode,
    };
    #[test]
    fn no_implicit_access_and_an_idle_menu_expires() {
        let mut s = prepared().unwrap();
        pair(&mut s).unwrap();
        let pair = Pair::new(ADDR, 0x200a).unwrap();
        let subscribe = Client::new(pair).request(None).unwrap();
        assert_eq!(s.open_menu(&[], 30, &subscribe), Err(IpcError::Rejected));
        let mut ids = Vec::new();
        for _ in 0..MAX_CLIENTS {
            ids.push(s.open_menu(&[pair], 30, &subscribe).unwrap().0);
        }
        assert_eq!(s.open_menu(&[pair], 30, &subscribe), Err(IpcError::Busy));
        assert_eq!(s.deadline(), Some(60030));
        assert!(s.menu_message(ids[0], 42, &subscribe).is_err());
        assert_eq!(s.menu_count(), MAX_CLIENTS - 1);
        s.close_menu(ids[1]);
        assert_eq!(s.menu_count(), MAX_CLIENTS - 2);
        s.step(&[], 60030).unwrap();
        assert_eq!(s.menu_count(), 0);
        assert_eq!(s.deadline(), None);
        assert_eq!(s.state(), State::Attached);
    }
    #[test]
    fn dropping_a_pipe_revokes_an_unissued_command_and_reset_revokes_all_ids() {
        let mut s = prepared().unwrap();
        pair(&mut s).unwrap();
        let p = Pair::new(ADDR, 0x200a).unwrap();
        let mut client = Client::new(p);
        let hello = client.request(None).unwrap();
        let (id, reply) = s.open_menu(&[p], 26, &hello).unwrap();
        client.reply(&reply).unwrap();
        s.attached().unwrap().mux.require_capacity();
        let set = client.request(Some(Mode::Off)).unwrap();
        s.menu_message(id, 27, &set).unwrap();
        s.close_menu(id);
        s.attached()
            .unwrap()
            .transport
            .events
            .push_back(vec![14, 11, 1, 5, 16, 0, 0xfd, 3, 0, 8, 0, 0, 0]);
        s.step(&[], 28).unwrap();
        assert_eq!(s.attached().unwrap().transport.peers[0].commands, 0);
        let (new, _) = s.open_menu(&[p], 29, &hello).unwrap();
        assert_ne!(new, id);
        s.attached()
            .unwrap()
            .transport
            .events
            .push_back(vec![14, 4, 1, 3, 12, 0]);
        s.step(&[], 30).unwrap();
        assert_eq!(s.menu_count(), 0);
        assert_eq!(s.menu_message(new, 31, &set), Err(IpcError::NotConnected));
    }
}
