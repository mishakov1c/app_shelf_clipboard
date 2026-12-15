//! Manual, full-history review. Neither settings startup nor changing a
//! threshold opens SQLite. A review has no write handle or automatic action.
use super::*;
use iced::widget::column;
use storage::storage::CleanupPlan;

pub(super) struct Review {
    pub(super) plan: CleanupPlan,
    pub(super) changed: bool,
}

impl Preferences {
    fn cleanup_days(&self) -> u8 {
        self.manual_cleanup_days
            .filter(|d| matches!(*d, 7 | 14 | 30))
            .unwrap_or(14)
    }
}

impl App {
    fn cleanup_enabled(&self) -> bool {
        !self.quick
            && !self.viewer
            && self.confirm.is_none()
            && (!self.settings
                || (self.hotkey.is_some()
                    && !self.hotkey_pending
                    && !self.privacy_pending
                    && !self.record_pending))
    }

    pub(super) fn set_cleanup_days(&mut self, days: u8) {
        if !self.settings
            || !self.cleanup_enabled()
            || self.cleanup.is_some()
            || !matches!(days, 7 | 14 | 30)
            || days == self.prefs.cleanup_days()
        {
            return;
        }
        self.notice.clear();
        self.error.clear();
        let mut next = self.prefs.clone();
        next.manual_cleanup_days = Some(days);
        if storage::preferences::save(&self.path, prefs_name(true, false), &next).is_ok() {
            self.prefs = next;
            // The selected button reflects the saved value without making
            // an otherwise compact settings window scroll after every click.
        } else {
            self.error = self
                .t(
                    "Не удалось сохранить срок очистки.",
                    "Could not save cleanup age.",
                )
                .into();
        }
    }

    fn current_cleanup_days(&self) -> u8 {
        // The separate Settings process may have changed the threshold while
        // History was open. Never take the setting from manager.json.
        if self.settings {
            self.prefs.cleanup_days()
        } else {
            preferences(&self.path, true, false).cleanup_days()
        }
    }

    fn cleanup_error(&mut self) {
        self.cleanup = None;
        self.error = self
            .t(
                "Не удалось выполнить очистку. Проверьте историю и повторите просмотр.",
                "Could not complete cleanup. Check history and preview again.",
            )
            .into();
    }

    pub(super) fn preview_cleanup(&mut self) {
        if !self.cleanup_enabled() {
            return;
        }
        self.menu = None;
        self.context = None;
        self.notice.clear();
        self.error.clear();
        let days = self.current_cleanup_days();
        match Store::preview_cleanup(&self.path, days) {
            Ok(plan) => {
                self.cleanup = Some(Review {
                    plan,
                    changed: false,
                })
            }
            Err(_) => self.cleanup_error(),
        }
    }

    pub(super) fn apply_cleanup(&mut self) {
        if !self.cleanup_enabled() {
            return;
        }
        let Some(review) = self.cleanup.as_ref() else {
            return;
        };
        // A stale confirmation, including a queued double click, must not
        // approve the replacement plan. Require an explicit new review.
        if review.changed || review.plan.remove() == 0 {
            return;
        }
        let days = self.current_cleanup_days();
        let result = if review.plan.days() != days {
            Store::preview_cleanup(&self.path, days).map(Some)
        } else {
            Store::confirm_cleanup(&self.path, &review.plan)
        };
        match result {
            Ok(Some(plan)) => {
                self.cleanup = Some(Review {
                    plan,
                    changed: true,
                })
            }
            Ok(None) => {
                let (removed, kept) = (review.plan.remove(), review.plan.keep());
                self.cleanup = None;
                if !self.settings {
                    self.refresh_preserving();
                }
                self.notice = format!(
                    "{}: {removed} · {}: {kept}",
                    self.t("Удалено", "Deleted"),
                    self.t("Осталось во всей истории", "Left in all history")
                );
            }
            Err(_) => self.cleanup_error(),
        }
    }

    pub(super) fn cleanup_settings(&self) -> Element<'_, Message> {
        let age = self.prefs.cleanup_days();
        let enabled = self.cleanup_enabled();
        let choice = |d: u8| {
            button(text(d.to_string()).size(14))
                .padding([5, 9])
                .style(if d == age {
                    selected_button
                } else {
                    normal_button
                })
                .on_press_maybe(enabled.then_some(Message::CleanupDays(d)))
        };
        let show = button(text(self.t("Просмотр…", "Preview…")).size(14))
            .padding([5, 9])
            .on_press_maybe(enabled.then_some(Message::PreviewCleanup));
        let controls = row![
            choice(7),
            choice(14),
            choice(30),
            text(self.t("дней", "days")).size(14),
            show
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        let label = text(self.t("Ручная очистка: старше", "Manual cleanup: older than")).size(14);
        if self.prefs.width < 470.0 {
            column![label, controls].spacing(4).into()
        } else {
            row![label.width(Length::Fill), controls]
                .spacing(6)
                .align_y(iced::Alignment::Center)
                .into()
        }
    }

    pub(super) fn cleanup_view(&self, review: &Review) -> Element<'_, Message> {
        let p = &review.plan;
        let mut body = column![
            text(self.t("Очистка истории", "Clean up history")).size(21),
            text(format!(
                "{} {} {}",
                self.t("Старше", "Older than"),
                p.days(),
                self.t("дней", "days")
            ))
            .size(17),
            text(format!(
                "{}: {}. {}",
                self.t("Всего в истории", "All history"),
                p.remove() + p.keep(),
                self.t(
                    "Поиск и фильтры не учитываются.",
                    "Search and filters do not apply."
                )
            ))
            .size(14),
            text(format!(
                "{}: {} · {}: {}",
                self.t("К удалению", "To delete"),
                p.remove(),
                self.t("Останется", "To keep"),
                p.keep()
            ))
            .size(17),
            text(self.t(
                "Эта очистка не затронет избранное и закреплённые записи.",
                "This cleanup keeps favorites and pinned entries."
            ))
            .size(14)
        ]
        .spacing(9)
        .width(Length::Fill);
        if review.changed {
            body = body.push(
                text(self.t(
                    "История или срок изменились. Ничего не удалено. Проверьте новый расчёт.",
                    "History or age changed. Nothing deleted. Review the new counts.",
                ))
                .size(15)
                .color(color(250, 209, 148)),
            );
        } else if p.remove() == 0 {
            body = body
                .push(text(self.t("Нет записей для удаления.", "No entries to delete.")).size(14));
        } else {
            body = body.push(
                text(self.t("Удаление нельзя отменить.", "Deletion cannot be undone.")).size(14),
            );
        }
        let mut actions =
            row![button(self.t("Отмена", "Cancel")).on_press(Message::Cancel)].spacing(8);
        if review.changed {
            actions = actions.push(
                button(self.t("Пересчитать", "Preview again")).on_press(Message::PreviewCleanup),
            );
        } else if p.remove() > 0 {
            actions = actions.push(
                button(text(format!(
                    "{}: {}",
                    self.t("Удалить", "Delete"),
                    p.remove()
                )))
                .on_press(Message::ApplyCleanup),
            );
        }
        let content = body.push(actions.wrap()).padding(12);
        container(scrollable(content).height(Length::Fill))
            .style(panel_style)
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
