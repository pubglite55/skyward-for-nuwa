//! The module page: the Magisk modules under the data partition, each with
//! its switch, and what one of them says of itself.

use super::*;

/// A Magisk module under `/data/adb/modules`, as the module page reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleRow {
    /// The directory it keeps its files in, which is the name it is known by
    /// on the phone.
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// What the module says of itself in its `module.prop`.
    pub description: String,
    /// Whether the module stands as on: its `disable` file is what says
    /// otherwise.
    pub enabled: bool,
    /// Whether an update for it waits in `modules_update`, which goes in
    /// with the next start.
    pub staged: bool,
}

impl App {
    /// The modules the runtime read, or why it could not read them: keep
    /// them, and show them if they changed.
    pub fn set_modules(&mut self, modules: Result<Vec<ModuleRow>, String>) {
        if self.state.modules != modules {
            self.state.modules = modules;
            self.refresh();
        }
    }

    /// A module's switch was changed, or could not be: the page says so
    /// either way, and the runtime reads the modules again after it.
    pub fn module_toggled(&mut self, outcome: Result<(), String>, now: u64) {
        match outcome {
            Ok(()) => {
                self.state.module_failure = None;
                self.say(self.state.lang.pick(texts::modules::TOGGLED), now);
            }
            Err(why) => self.state.module_failure = Some(why),
        }
        self.refresh();
    }

    /// The module the detail page showed was taken away, or could not be.
    /// Done, the page it was on is about a module that is gone: the list
    /// takes its place, which the runtime has already read again.
    pub fn module_removed(&mut self, outcome: Result<(), String>, now: u64) {
        match outcome {
            Ok(()) => {
                self.state.module_failure = None;
                self.leave(true);
                while matches!(self.screen(), Screen::ModuleDetail) {
                    self.stack.pop();
                }
                self.settle_page();
                self.say(self.state.lang.pick(texts::modules::DELETED), now);
            }
            Err(why) => self.state.module_failure = Some(why),
        }
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    fn row(id: &str, name: &str, enabled: bool, staged: bool) -> ModuleRow {
        ModuleRow {
            id: id.into(),
            name: name.into(),
            version: "1.0".into(),
            author: "someone".into(),
            description: String::new(),
            enabled,
            staged,
        }
    }

    /// The modules page, opened from the advanced page that lists it.
    fn page(f: &Fonts, i: &DeviceInfo) -> App {
        let mut app = App::new(Screen::Advanced, W, H, PPD);
        tap(&mut app, f, i, Action::Open(Screen::Modules));
        app
    }

    /// The page of the one module `m`.
    fn detail(f: &Fonts, i: &DeviceInfo, m: ModuleRow) -> App {
        let mut app = page(f, i);
        app.set_modules(Ok(vec![m]));
        tap(&mut app, f, i, Action::ModuleDetail(0));
        app
    }

    #[test]
    fn the_advanced_page_opens_the_modules_and_reads_them_afresh() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Advanced, W, H, PPD);
        assert_eq!(
            tap(&mut app, &f, &i, Action::Open(Screen::Modules)),
            vec![Effect::ListModules],
            "the page shows the modules as they are now"
        );
        assert_eq!(app.screen(), Screen::Modules);
    }

    #[test]
    fn each_module_has_a_switch_and_a_page_of_its_own() {
        let (f, i) = (fonts(), info());
        let mut app = page(&f, &i);
        app.set_modules(Ok(vec![row("busybox", "Busybox", true, false), row("lsposed", "LSPosed", false, true)]));
        let frame = app.frame(&f, &i);
        assert_eq!(
            frame.hits.iter().map(|h| h.action).collect::<Vec<_>>(),
            [
                Action::ModuleToggle(0),
                Action::ModuleDetail(0),
                Action::ModuleToggle(1),
                Action::ModuleDetail(1)
            ],
            "the switch sits at the right end of each row, the rest of it opens the module"
        );
        assert_eq!(app.act(Action::ModuleToggle(0), 0), vec![Effect::ToggleModule { id: "busybox".into(), enable: false }]);
        assert_eq!(app.act(Action::ModuleDetail(1), 0), vec![]);
        assert_eq!(app.screen(), Screen::ModuleDetail);
        assert_eq!(app.state.selected_module, 1);
    }

    #[test]
    fn a_staged_module_has_no_switch_to_throw() {
        let (f, i) = (fonts(), info());
        let mut app = detail(&f, &i, row("lsposed", "LSPosed", false, true));
        let frame = app.frame(&f, &i);
        assert!(
            !frame.hits.iter().any(|h| matches!(h.action, Action::ModuleToggle(_))),
            "an update waiting for the next start is not turned on or off here"
        );
        assert!(frame.hits.iter().any(|h| h.action == Action::AskDeleteModule));
    }

    #[test]
    fn deleting_a_module_is_asked_for_and_then_the_list_takes_its_place() {
        let (f, i) = (fonts(), info());
        let mut app = detail(&f, &i, row("busybox", "Busybox", true, false));
        assert!(tap(&mut app, &f, &i, Action::AskDeleteModule).is_empty());
        assert!(app.state.asking_delete_module, "the slide that does it shows");
        assert_eq!(
            swipe(&mut app, &f, &i, Confirm::DeleteModule),
            vec![Effect::DeleteModule { id: "busybox".into() }]
        );
        assert!(!app.state.asking_delete_module);
        assert_eq!(app.screen(), Screen::ModuleDetail, "the page stays until the runtime says the module is gone");
        app.set_modules(Ok(Vec::new()));
        app.module_removed(Ok(()), 0);
        assert_eq!(app.screen(), Screen::Modules, "the list comes back once the module is gone");
    }

    #[test]
    fn a_switch_that_will_not_change_says_why_and_stays() {
        let (f, i) = (fonts(), info());
        let mut app = page(&f, &i);
        app.set_modules(Ok(vec![row("busybox", "Busybox", true, false)]));
        app.module_toggled(Err("turn busybox off: Read-only file system (os error 30)".into()), 0);
        assert!(app.state.module_failure.is_some());
        assert_eq!(app.screen(), Screen::Modules);
    }

    #[test]
    fn modules_that_cannot_be_read_leave_nothing_to_touch() {
        let (f, i) = (fonts(), info());
        let mut app = page(&f, &i);
        app.set_modules(Err("read /data/adb/modules: No such file or directory (os error 2)".into()));
        assert!(app.frame(&f, &i).hits.is_empty());
    }
}
