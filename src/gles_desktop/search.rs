//! `Alt+Space`: finds windows, workspaces and applications by name, in a panel drawn by the desktop.

use super::applications::{self, Application};
use super::search_panel::{Content, Position, Row};
use super::{lockdown, settings_menu};
use super::{picture, picture_element, taskbar, DesktopElement, GlesDesktop, Picture};
use smithay::input::keyboard::Keysym;
use spheradian_core::desktop::Rect;
use spheradian_core::domain::WindowId;
use spheradian_core::search::{SearchItem, SearchKind, UniversalSearchIndex};
use std::collections::BTreeMap;
use std::error::Error;

const HINT: &str = "Search windows, workspaces and applications";
const SETTINGS_HINT: &str = "Settings: Enter changes one, Escape closes";
const MENU_HINT: &str = "Find an action";

/// Evdev code of the space bar.
const SPACE: u32 = 57;
/// How many results the panel shows.
const RESULTS: usize = 6;
/// Longest text that can be searched for, in characters.
const LONGEST_QUERY: usize = 40;

/// The search, which is open while it has a query.
#[derive(Default)]
pub struct Search {
    open: Option<Query>,
    /// Keys that went down here. Clients do not hear of their release either.
    kept: Vec<u32>,
    painted: Option<(Content, Picture)>,
}

#[derive(Default)]
struct Query {
    /// Stands in place of the text while there is none.
    hint: &'static str,
    position: Position,
    text: String,
    chosen: usize,
    index: UniversalSearchIndex,
    applications: BTreeMap<String, Application>,
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Stay,
    Close,
    Go(SearchKind),
}

impl Query {
    fn results(&self) -> Vec<SearchItem> {
        let matches = self.index.query(&self.text, RESULTS);
        matches.into_iter().map(|found| found.item).collect()
    }

    /// Handles a key. `character` is what it writes, if it writes something.
    fn key(&mut self, key: Keysym, character: Option<char>) -> Action {
        let results = self.results();
        let count = results.len().max(1);
        match key {
            Keysym::Escape => return Action::Close,
            Keysym::Return | Keysym::KP_Enter => {
                let chosen = results.into_iter().nth(self.chosen);
                return chosen.map_or(Action::Stay, |item| Action::Go(item.kind));
            }
            Keysym::Down => self.chosen = (self.chosen + 1) % count,
            Keysym::Up => self.chosen = (self.chosen + count - 1) % count,
            Keysym::BackSpace => {
                self.text.pop();
                self.chosen = 0;
            }
            _ => {
                let written = character.filter(|written| !written.is_control());
                if let Some(written) = written {
                    if self.text.chars().count() < LONGEST_QUERY {
                        self.text.push(written);
                    }
                    self.chosen = 0;
                }
            }
        }
        Action::Stay
    }
}

impl GlesDesktop {
    pub fn is_searching(&self) -> bool {
        self.search.open.is_some()
    }

    /// Whether the panel is the menu of the menu bar.
    pub fn is_in_menu(&self) -> bool {
        let query = self.search.open.as_ref();
        query.is_some_and(|query| query.position == Position::BelowMenu)
    }

    /// Handles the keys of the search. Returns whether the desktop keeps this key.
    pub fn search_by_key(&mut self, key: u32, pressed: bool) -> bool {
        if !pressed {
            let kept = self.search.kept.contains(&key);
            if kept {
                self.search.kept.retain(|known| *known != key);
                self.wayland.keep_key(key, false);
            }
            return kept;
        }
        let opens = key == SPACE && self.switcher.is_alt_held();
        if !opens && !self.is_searching() {
            return false;
        }
        self.search.kept.push(key);
        let written = self.wayland.keep_key(key, true);
        if opens {
            self.toggle_search();
        } else if let (Some(query), Some((key, character))) = (&mut self.search.open, written) {
            let action = query.key(key, character);
            self.act(action);
        }
        true
    }

    pub fn toggle_search(&mut self) {
        if self.is_searching() {
            self.act(Action::Close);
            return;
        }
        let mut index = UniversalSearchIndex::new();
        let applications = applications::installed();
        // While the windows are hidden, showing them again is the first choice.
        let command = lockdown::command_item(self.locked_down);
        let (first, last) = if self.locked_down {
            (Some(command), None)
        } else {
            (None, Some(command))
        };
        let last = last.into_iter().chain([settings_menu::command_item()]);
        let open = first.into_iter().chain(self.window_items());
        let open = open.chain(self.workspace_items()).chain(last);
        for item in open.chain(application_items(&applications)) {
            index.add(item);
        }
        self.open_query(Query {
            hint: HINT,
            index,
            applications,
            ..Query::default()
        });
    }

    /// Opens the menu of the menu bar.
    pub fn open_menu(&mut self) {
        let mut index = UniversalSearchIndex::new();
        for item in self.menu_items() {
            index.add(item);
        }
        self.open_query(Query {
            hint: MENU_HINT,
            position: Position::BelowMenu,
            index,
            ..Query::default()
        });
    }

    /// Opens the settings, or shows them again after a change.
    pub fn open_settings(&mut self) {
        self.show_settings(String::new(), 0);
    }

    fn show_settings(&mut self, text: String, chosen: usize) {
        let mut index = UniversalSearchIndex::new();
        for item in settings_menu::items(self.settings) {
            index.add(item);
        }
        self.open_query(Query {
            hint: SETTINGS_HINT,
            text,
            chosen,
            index,
            ..Query::default()
        });
    }

    fn open_query(&mut self, query: Query) {
        self.search.open = Some(query);
        self.end_drag();
        // Takes the keyboard from the clients as long as the search is open.
        self.focus_front_window();
        self.point_at_client();
        self.changed = true;
    }

    fn act(&mut self, action: Action) {
        self.changed = true;
        if action == Action::Stay {
            return;
        }
        let query = self.search.open.take();
        self.search.painted = None;
        match action {
            Action::Go(SearchKind::Window(id)) => {
                let window = self.windows.iter().find(|window| window.id == id.0);
                if let Some(workspace) = window.map(|window| window.workspace) {
                    self.focus_history.record_focus(id);
                    self.show_workspace(workspace);
                }
            }
            Action::Go(SearchKind::Workspace(id)) => self.show_workspace(id),
            Action::Go(SearchKind::Application(id)) => {
                if let Some(app) = query.and_then(|mut query| query.applications.remove(&id)) {
                    self.wayland.start_application(&app.command);
                }
            }
            Action::Go(SearchKind::Command(lockdown::COMMAND)) => self.toggle_lockdown(),
            Action::Go(SearchKind::Command(settings_menu::COMMAND)) => self.open_settings(),
            Action::Go(SearchKind::Command(command)) if self.change_setting(command) => {
                // The settings stay open, so the change can be seen and taken back.
                let (text, chosen) = query.map_or_else(Default::default, |it| (it.text, it.chosen));
                self.show_settings(text, chosen);
            }
            Action::Go(SearchKind::Command(command)) => {
                self.act_from_menu(command);
            }
            Action::Stay | Action::Close => {}
        }
        self.focus_front_window();
    }

    /// The open windows of all workspaces, the ones of the current workspace first. None while
    /// all are hidden.
    fn window_items(&self) -> Vec<SearchItem> {
        let mut windows: Vec<_> = self.windows.iter().filter(|_| !self.locked_down).collect();
        windows.sort_by_key(|window| window.workspace != self.workspace);
        let items = windows.into_iter().map(|window| {
            let workspace = self.workspaces.get(window.workspace.0);
            SearchItem {
                kind: SearchKind::Window(WindowId(window.id)),
                title: self.wayland.title(window.id).unwrap_or_default(),
                subtitle: workspace.map_or_else(String::new, |known| known.name.clone()),
                keywords: vec!["window".to_string()],
            }
        });
        items.collect()
    }

    fn workspace_items(&self) -> Vec<SearchItem> {
        let items = self.workspaces.iter().map(|workspace| SearchItem {
            kind: SearchKind::Workspace(workspace.id),
            title: workspace.name.clone(),
            subtitle: "Workspace".to_string(),
            keywords: vec![(workspace.id.0 + 1).to_string()],
        });
        items.collect()
    }

    fn search_content(&self) -> Option<Content> {
        let query = self.search.open.as_ref()?;
        let rows = query.results().into_iter().map(|item| Row {
            domain: self.windows.iter().find_map(|window| {
                let is_it = item.kind == SearchKind::Window(WindowId(window.id));
                is_it.then_some(window.domain)
            }),
            label: item.title,
            note: item.subtitle,
        });
        Some(Content {
            hint: query.hint,
            position: query.position,
            query: query.text.clone(),
            rows: rows.collect(),
            chosen: query.chosen,
            scale: self.backend.scale_factor() as f32,
        })
    }

    /// Where the panel is, in logical pixels.
    fn search_place(&self, content: &Content) -> Rect {
        content.place(self.logical_screen())
    }

    /// The panel, painted again if it no longer says the right thing.
    pub fn search_element(&mut self) -> Result<Option<DesktopElement>, Box<dyn Error>> {
        let Some(content) = self.search_content() else {
            return Ok(None);
        };
        let known = self.search.painted.take();
        let painted = match known.filter(|(known, _)| *known == content) {
            Some((_, painted)) => painted,
            None => picture(&content.paint(&self.font), taskbar::mark_colors)?,
        };
        let place = self.search_place(&content);
        let pixel = |at: f32| (at * content.scale).round() as i32;
        let at = (pixel(place.x), pixel(place.y)).into();
        let element = picture_element(self.backend.renderer(), &painted, at)?;
        self.search.painted = Some((content, painted));
        Ok(Some(element))
    }

    /// Goes to the result at this point, or closes the search if there is no panel.
    pub fn press_search(&mut self, point: (f32, f32)) {
        let (Some(content), Some(query)) = (self.search_content(), &self.search.open) else {
            return;
        };
        let place = self.search_place(&content);
        let action = if !super::hit::contains(place, point) {
            Action::Close
        } else {
            let row = content.row_at(point.1 - place.y);
            let item = row.and_then(|row| query.results().into_iter().nth(row));
            item.map_or(Action::Stay, |item| Action::Go(item.kind))
        };
        self.act(action);
    }

    /// Forgets the held keys, because the host does not tell when they are released.
    pub fn forget_kept_keys(&mut self) {
        self.search.kept.clear();
    }
}

fn application_items(applications: &BTreeMap<String, Application>) -> Vec<SearchItem> {
    let items = applications.iter().map(|(id, app)| SearchItem {
        kind: SearchKind::Application(id.clone()),
        title: app.name.clone(),
        subtitle: "Application".to_string(),
        keywords: app.keywords.clone(),
    });
    items.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use spheradian_core::domain::WorkspaceId;

    fn query() -> Query {
        let mut query = Query::default();
        for (id, name) in ["Prime", "Andromeda", "Triangulum"].into_iter().enumerate() {
            query.index.add(SearchItem {
                kind: SearchKind::Workspace(WorkspaceId(id)),
                title: name.to_string(),
                subtitle: String::new(),
                keywords: Vec::new(),
            });
        }
        query
    }

    fn go(id: usize) -> Action {
        Action::Go(SearchKind::Workspace(WorkspaceId(id)))
    }

    #[test]
    fn typing_narrows_the_results_and_enter_goes_to_the_chosen_one() {
        let mut query = query();
        assert_eq!(query.results().len(), 3);
        for character in "tri".chars() {
            assert_eq!(query.key(Keysym::t, Some(character)), Action::Stay);
        }
        assert_eq!(query.key(Keysym::Return, Some('\r')), go(2));
    }

    #[test]
    fn arrows_go_around_and_new_text_chooses_the_first_result() {
        let mut query = query();
        query.key(Keysym::Up, None);
        assert_eq!(query.key(Keysym::Return, None), go(2));
        query.key(Keysym::Down, None);
        query.key(Keysym::Down, None);
        assert_eq!(query.key(Keysym::Return, None), go(1));
        query.key(Keysym::a, Some('a'));
        assert_eq!(query.chosen, 0);
    }

    #[test]
    fn nothing_found_goes_nowhere_and_escape_closes() {
        let mut query = query();
        query.key(Keysym::z, Some('z'));
        assert_eq!(query.key(Keysym::Down, None), Action::Stay);
        assert_eq!(query.key(Keysym::Return, None), Action::Stay);
        assert_eq!(query.key(Keysym::Escape, Some('\u{1b}')), Action::Close);
        query.key(Keysym::BackSpace, Some('\u{8}'));
        assert_eq!(query.results().len(), 3);
    }

    #[test]
    fn text_has_a_longest_length() {
        let mut query = query();
        for _ in 0..100 {
            query.key(Keysym::a, Some('a'));
        }
        assert_eq!(query.text.len(), LONGEST_QUERY);
    }
}
