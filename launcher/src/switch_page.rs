//! Who plays: the top bar's quick switch (a menu under the account chip) between the signed-in
//! Microsoft accounts and the offline names, and Settings' offline names and offline mode.
use super::*;
use crate::glass_ui as ui;
use horizon_theme::glass::radius;

/// One row in the top-bar account chip menu: a Microsoft account, an offline name, or the name
/// the game made up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct AccountMenuRow {
    /// The Microsoft account's UUID; empty for an offline name.
    pub(super) uuid: String,
    pub(super) name: String,
    pub(super) subtitle: &'static str,
    pub(super) needs_sign_in: bool,
    pub(super) player: account::Player,
}

/// Builds the Microsoft account rows, flagging cached accounts whose session requires sign-in.
pub(super) fn account_menu_rows(
    accounts: &[account::Account],
    auth_status: &HashMap<String, account::session::Status>,
) -> Vec<AccountMenuRow> {
    accounts
        .iter()
        .map(|a| {
            let needs_sign_in = auth_status
                .get(&a.uuid)
                .is_some_and(|s| s.state == account::session::State::SignInRequired);
            AccountMenuRow {
                uuid: a.uuid.clone(),
                name: a.name.clone(),
                subtitle: if needs_sign_in {
                    tr("Sign in again")
                } else {
                    tr("Microsoft")
                },
                needs_sign_in,
                player: account::Player::Microsoft(a.uuid.clone()),
            }
        })
        .collect()
}

fn account_menu_subtitle_color(needs_sign_in: bool, t: &Theme) -> Hsla {
    if needs_sign_in {
        t.warn
    } else {
        t.muted
    }
}

impl Launcher {
    /// The chip's two lines: the name that plays, and how.
    pub(super) fn who_plays(&self) -> (String, &'static str) {
        match self.accounts.player() {
            account::Player::Microsoft(uuid) => self.accounts.find(&uuid).map_or_else(
                || (String::new(), tr("Sign in with Microsoft")),
                |a| (a.name.clone(), tr("Microsoft account")),
            ),
            account::Player::Offline(name) => (name, tr("Offline")),
            account::Player::GameName => (
                self.offline_name.clone().unwrap_or_else(|| "Player".into()),
                tr("Offline"),
            ),
        }
    }

    pub(super) fn play_as(&mut self, who: account::Player) {
        let mut accounts = Accounts::load();
        let done = accounts
            .play_as_with(account::store(), who.clone(), self.settings.offline_mode())
            .and_then(|()| accounts.save());
        match done {
            Ok(()) => {
                self.accounts = accounts;
                self.offline_name_error = None;
            }
            Err(e) => match who {
                account::Player::Offline(_) => self.offline_name_error = Some(e),
                _ => self.sign_in_state = Some(SignInState::Done(Err(e))),
            },
        }
        self.account_menu = false;
    }

    /// Everyone the player can play as: each Microsoft account, each offline name, and the name
    /// the game made up.
    pub(super) fn players(&self) -> Vec<AccountMenuRow> {
        let mut rows = account_menu_rows(&self.accounts.accounts, &self.auth_status);
        rows.extend(self.accounts.offline.iter().map(|name| AccountMenuRow {
            uuid: String::new(),
            name: name.clone(),
            subtitle: tr("Offline"),
            needs_sign_in: false,
            player: account::Player::Offline(name.clone()),
        }));
        rows.push(AccountMenuRow {
            uuid: String::new(),
            name: self.offline_name.clone().unwrap_or_else(|| "Player".into()),
            subtitle: tr("Offline, the game's name"),
            needs_sign_in: false,
            player: account::Player::GameName,
        });
        rows
    }

    /// The menu under the account chip, while open.
    pub(super) fn account_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if !self.account_menu {
            return None;
        }
        let t = self.theme;
        let now = self.accounts.player();
        let mut menu = div()
            .id("account-menu")
            .absolute()
            .top(px(46.))
            .right_0()
            .w(px(280.))
            .p(px(6.))
            .bg(t.surface)
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.account_menu = false;
                this.menu_closed_at = Some(event.position);
                cx.notify();
            }));
        for (i, row) in self.players().into_iter().enumerate() {
            let chosen = row.player == now;
            let head = (!row.uuid.is_empty()).then_some(row.uuid.as_str());
            let subtitle_color = account_menu_subtitle_color(row.needs_sign_in, &t);
            let who = row.player;
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("account-pick-{i}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .h(px(46.))
                    .px(px(10.))
                    .rounded(px(theme::RADIUS))
                    .cursor_pointer()
                    .hover(move |s| s.bg(t.plate_soft))
                    .child(self.profile_heads.draw(head, 24., self.scale, &t))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                text(theme::LABEL)
                                    .truncate()
                                    .text_color(t.ink)
                                    .child(row.name),
                            )
                            .child(
                                text(theme::CAPTION)
                                    .truncate()
                                    .text_color(subtitle_color)
                                    .child(row.subtitle),
                            ),
                    )
                    .when(chosen, |d| d.child(div().size(px(6.)).bg(t.accent)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.play_as(who.clone());
                        cx.notify();
                    })),
            );
        }
        menu = menu.child(div().my(px(6.)).h(px(1.)).bg(t.rule)).child(
            div()
                .id("account-manage")
                .flex()
                .items_center()
                .h(px(32.))
                .px(px(10.))
                .rounded(px(theme::RADIUS))
                .text_size(px(theme::LABEL.px))
                .text_color(t.muted)
                .cursor_pointer()
                .hover(move |s| s.bg(t.plate_soft).text_color(t.ink))
                .child(tr("Manage accounts"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.account_menu = false;
                    this.go(Page::Settings);
                    cx.notify();
                })),
        );
        Some(gpui::deferred(menu).with_priority(1))
    }

    /// Adds the name in the offline name field as an offline account and makes it play. Invalid
    /// names keep the field and say why under it.
    pub(super) fn add_offline_name(&mut self) {
        let name = self.offline_name_input.text().trim().to_string();
        if name.is_empty() {
            self.offline_name_error = None;
            return;
        }
        self.play_as(account::Player::Offline(name));
        if self.offline_name_error.is_none() {
            self.offline_name_input.set(String::new());
        }
    }

    /// Forgets an offline name and its skin.
    pub(super) fn forget_offline(&mut self, name: &str) {
        let mut accounts = Accounts::load();
        if accounts
            .remove_offline(name, &horizon_launcher::skins::dir())
            .and_then(|()| accounts.save())
            .is_ok()
        {
            self.accounts = accounts;
            self.offline_name_error = None;
        } else {
            self.offline_name_error = Some(format!("Couldn't forget {name}."));
        }
    }

    /// Enter in the offline name field.
    pub(super) fn offline_name_enter(&mut self) {
        self.add_offline_name();
    }

    /// The field where a new offline name is typed, in the look being drawn.
    pub(super) fn offline_name_field(
        &mut self,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let t = self.theme;
        let focused = self.offline_name_focused;
        let invalid = self.offline_name_error.is_some();
        let base = if t.glass {
            ui::field(focused, invalid)
                .h(px(40.))
                .px(px(12.))
                .rounded(px(radius::ROW))
        } else {
            div()
                .flex()
                .items_center()
                .h(px(theme::FIELD))
                .px(px(12.))
                .overflow_hidden()
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(if invalid {
                    t.danger
                } else if focused {
                    t.accent
                } else {
                    t.rule
                })
                .bg(t.surface)
                .text_size(px(theme::UI.px))
        };
        let field = base
            .id("offline-name-field")
            .track_focus(&self.offline_name_focus)
            .child(crate::pad_nav::field(&self.offline_name_focus))
            .w(px(width))
            .cursor_text()
            .child(line_edit::content(
                &self.offline_name_input,
                &t,
                focused,
                false,
                false,
                "Add a name",
            ))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                window.focus(&this.offline_name_focus, cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                match line_edit::handle(&mut this.offline_name_input, ev, cx) {
                    line_edit::Key::Pass => return,
                    line_edit::Key::Enter => this.offline_name_enter(),
                    line_edit::Key::Escape => window.blur(cx),
                    line_edit::Key::Edited => this.offline_name_error = None,
                    _ => {}
                }
                cx.stop_propagation();
                cx.notify();
            }));
        line_edit::mouse(field, cx, |this| &mut this.offline_name_input)
    }

    /// Settings' Offline mode row: on by default; turns the owner gate back on when off.
    pub(super) fn offline_mode_row(&self, n: usize, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        let toggle = switch("offline-mode", self.settings.offline_mode(), &t).on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.settings.offline_mode = Some(!this.settings.offline_mode());
                this.owner_screen_open = false;
                this.save_settings();
                cx.notify();
            }),
        );
        index_row(
            n,
            tr("Offline mode"),
            Some(
                div()
                    .child(tr(
                        "Play singleplayer, LAN and offline-mode servers without a Microsoft \
                         account that owns the game. On by default; offline names play under the \
                         name you pick. Downloading Minecraft from Mojang still needs an \
                         account that owns it.",
                    ))
                    .into_any_element(),
            ),
            Some(toggle.into_any_element()),
            &t,
        )
    }

    /// Settings' rows for the offline names in the blocky look, after the Microsoft accounts:
    /// each with Play as and Forget, the game's own name, a field to add one, and offline mode.
    pub(super) fn offline_rows(&mut self, mut n: usize, cx: &mut Context<Self>) -> (Div, usize) {
        let t = self.theme;
        let mut rows = div().flex().flex_col();
        let now = self.accounts.player();
        for (i, name) in self.accounts.offline.clone().into_iter().enumerate() {
            let plays = now == account::Player::Offline(name.clone());
            let mut actions = div().flex().gap(px(4.));
            if !plays {
                let who = account::Player::Offline(name.clone());
                actions = actions.child(
                    button(format!("offline-play-{i}"), "Play as", Kind::Secondary, &t).on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.play_as(who.clone());
                            cx.notify();
                        }),
                    ),
                );
            }
            let forget = name.clone();
            actions = actions.child(
                button(format!("offline-forget-{i}"), "Forget", Kind::Ghost, &t).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.forget_offline(&forget);
                        cx.notify();
                    }),
                ),
            );
            n += 1;
            rows = rows.child(index_row(
                n,
                name,
                Some(
                    div()
                        .child(tr(if plays {
                            "Offline name · plays"
                        } else {
                            "Offline name"
                        }))
                        .into_any_element(),
                ),
                Some(actions.into_any_element()),
                &t,
            ));
        }
        // The name the game made up: can't be forgotten, it's what an offline player is.
        if let Some(made_up) = self.offline_name.clone() {
            let plays = now == account::Player::GameName;
            let mut actions = div().flex().gap(px(4.));
            if !plays {
                actions = actions.child(
                    button("game-name-play", "Play as", Kind::Secondary, &t).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            this.play_as(account::Player::GameName);
                            cx.notify();
                        },
                    )),
                );
            }
            n += 1;
            rows = rows.child(index_row(
                n,
                made_up,
                Some(
                    div()
                        .child(tr(if plays {
                            "Offline name · the game's own · plays"
                        } else {
                            "Offline name · the game's own"
                        }))
                        .into_any_element(),
                ),
                Some(actions.into_any_element()),
                &t,
            ));
        }
        n += 1;
        let add = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(self.offline_name_field(200., cx))
            .child(
                button("offline-add", "Add", Kind::Secondary, &t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.add_offline_name();
                        cx.notify();
                    },
                )),
            );
        let detail = match &self.offline_name_error {
            Some(error) => div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(tr(
                    "Play offline under another name, and switch from the top bar. Online \
                     servers don't take offline names.",
                ))
                .child(div().text_color(t.danger).child(error.clone()))
                .into_any_element(),
            None => div()
                .child(tr(
                    "Play offline under another name, and switch from the top bar. Online \
                     servers don't take offline names.",
                ))
                .into_any_element(),
        };
        rows = rows.child(index_row(
            n,
            tr("Offline name"),
            Some(detail),
            Some(add.into_any_element()),
            &t,
        ));
        n += 1;
        rows = rows.child(self.offline_mode_row(n, cx));
        (rows, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_account(uuid: &str, name: &str) -> account::Account {
        account::Account {
            uuid: uuid.into(),
            name: name.into(),
            skin: None,
            cape: None,
        }
    }

    fn test_status(state: account::session::State) -> account::session::Status {
        account::session::Status {
            state,
            expires_at: None,
            message: String::new(),
        }
    }

    #[test]
    fn signed_out_accounts_carry_warning_subtitle_in_chip_menu() {
        let accounts = vec![
            test_account("11111111111111111111111111111111", "Alex"),
            test_account("22222222222222222222222222222222", "Steve"),
            test_account("33333333333333333333333333333333", "Kai"),
        ];
        let auth_status = HashMap::from([
            (
                "11111111111111111111111111111111".into(),
                test_status(account::session::State::Ready),
            ),
            (
                "22222222222222222222222222222222".into(),
                test_status(account::session::State::SignInRequired),
            ),
        ]);

        let rows = account_menu_rows(&accounts, &auth_status);
        let t = theme::from_settings(&Settings::default(), gpui::WindowAppearance::Dark);

        assert_eq!(rows.len(), 3);

        assert!(!rows[0].needs_sign_in);
        assert_eq!(rows[0].subtitle, tr("Microsoft"));
        assert_eq!(
            account_menu_subtitle_color(rows[0].needs_sign_in, &t),
            t.muted
        );

        assert!(rows[1].needs_sign_in);
        assert_eq!(rows[1].subtitle, tr("Sign in again"));
        assert_eq!(
            account_menu_subtitle_color(rows[1].needs_sign_in, &t),
            t.warn
        );

        assert!(!rows[2].needs_sign_in);
        assert_eq!(rows[2].subtitle, tr("Microsoft"));
        assert_eq!(
            account_menu_subtitle_color(rows[2].needs_sign_in, &t),
            t.muted
        );
    }
}
