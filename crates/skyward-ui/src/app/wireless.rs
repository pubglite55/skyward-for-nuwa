//! Internal storage handed to the network joined: the switch that serves it,
//! the address it is reached by, and what it has answered.

use super::*;

impl App {
    /// The wireless transfer has started, at the address the phone has where
    /// the network gave it one.
    pub fn wireless_started(&mut self, url: Option<String>) {
        self.state.wireless = true;
        self.state.wireless_url = url;
        self.state.wireless_served = 0;
        self.refresh();
    }

    /// It has stopped: the switch is off, and the address with it.
    pub fn wireless_stopped(&mut self) {
        self.state.wireless = false;
        self.state.wireless_url = None;
        self.state.wireless_served = 0;
        self.refresh();
    }

    /// It did not start, and why: the switch springs back, since nothing is
    /// being served, and the page says why in a toast.
    pub fn wireless_failed(&mut self, why: &str, now: u64) {
        self.state.wireless = false;
        self.state.wireless_url = None;
        self.state.wireless_served = 0;
        self.refresh();
        self.say(why, now);
    }

    /// The address the phone is reached by, which moves as a network is
    /// joined, changes or leaves.
    pub fn wireless_at(&mut self, url: Option<String>) {
        if self.state.wireless_url == url {
            return;
        }
        self.state.wireless_url = url;
        if self.screen() == Screen::Wireless {
            self.refresh();
        }
    }

    /// How many requests the page has answered.
    pub fn wireless_served(&mut self, served: u64) {
        if self.state.wireless_served == served {
            return;
        }
        self.state.wireless_served = served;
        if self.screen() == Screen::Wireless {
            self.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn the_wireless_switch_has_the_runtime_serve_the_files() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Wireless, W, H, PPD);
        assert!(!app.state.wireless, "internal storage is the phone's own, and not served until asked");
        assert_eq!(tap(&mut app, &f, &i, Action::Toggle(Switch::Wireless)), [Effect::Wireless(true)]);
        assert!(app.state.wireless);
        app.wireless_started(Some("http://192.168.1.5:8080/".into()));
        assert_eq!(app.state.wireless_url.as_deref(), Some("http://192.168.1.5:8080/"));
        app.wireless_served(3);
        assert_eq!(app.state.wireless_served, 3, "the page says how many requests it answered");
        assert_eq!(tap(&mut app, &f, &i, Action::Toggle(Switch::Wireless)), [Effect::Wireless(false)]);
        app.wireless_stopped();
        assert_eq!((app.state.wireless, app.state.wireless_url.as_deref()), (false, None), "what is off has no address");
    }
}
