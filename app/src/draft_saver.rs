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

    pub(crate) fn mark_changed(&mut self, character: Character) {
        self.pending = Some(character.clone());
        self.timer.stop();
        let repository = Rc::clone(&self.repository);
        self.timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(750),
            move || {
                let _ = repository.save_draft(&character);
            },
        );
    }

    pub(crate) fn flush(&mut self) -> Result<(), StoreError> {
        let Some(character) = self.pending.take() else {
            return Ok(());
        };
        self.timer.stop();
        self.repository.save_draft(&character)
    }

    pub(crate) fn cancel(&mut self) {
        self.pending = None;
        self.timer.stop();
    }
}
