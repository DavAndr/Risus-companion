use super::*;
pub(crate) struct DraftSaver {
    pub(crate) repository: Rc<dyn CharacterStorage>,
    pub(crate) pending: Option<Character>,
    pub(crate) timer: slint::Timer,
}

impl DraftSaver {
    pub(crate) fn new(repository: Rc<dyn CharacterStorage>) -> Self {
        Self {
            repository,
            pending: None,
            timer: slint::Timer::default(),
        }
    }

    #[cfg(test)]
    pub(crate) fn mark_changed(&mut self, character: Character) {
        self.mark_changed_with_result(character, |_| {});
    }

    pub(crate) fn mark_changed_with_result(
        &mut self,
        character: Character,
        on_result: impl Fn(Result<(), String>) + 'static,
    ) {
        self.pending = Some(character.clone());
        self.timer.stop();
        let repository = Rc::clone(&self.repository);
        self.timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(750),
            move || {
                DraftSaver::save_and_report(&repository, &character, &on_result);
            },
        );
    }

    pub(crate) fn save_and_report(
        repository: &Rc<dyn CharacterStorage>,
        character: &Character,
        on_result: &impl Fn(Result<(), String>),
    ) {
        on_result(
            repository
                .save_draft(character)
                .map_err(|error| error.to_string()),
        );
    }

    pub(crate) fn flush(&mut self) -> Result<(), StoreError> {
        let Some(character) = self.pending.clone() else {
            return Ok(());
        };
        self.timer.stop();
        self.repository.save_draft(&character)?;
        self.pending = None;
        Ok(())
    }

    pub(crate) fn cancel(&mut self) {
        self.pending = None;
        self.timer.stop();
    }
}
