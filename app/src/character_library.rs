#![allow(dead_code)]
use super::*;

pub(crate) struct CharacterLibrary {
    storage: Rc<dyn CharacterStorage>,
    cache: Vec<Character>,
}

impl CharacterLibrary {
    pub(crate) fn new(storage: Rc<dyn CharacterStorage>, characters: Vec<Character>) -> Self {
        Self {
            storage,
            cache: characters,
        }
    }

    pub(crate) fn all(&self) -> &[Character] {
        &self.cache
    }

    pub(crate) fn get(&self, id: CharacterId) -> Option<Character> {
        self.cache
            .iter()
            .find(|character| character.id == id)
            .cloned()
    }

    pub(crate) fn save(&mut self, character: Character) -> Result<Character, StoreError> {
        self.storage.save(&character)?;
        if let Some(existing) = self.cache.iter_mut().find(|item| item.id == character.id) {
            *existing = character.clone();
        } else {
            self.cache.push(character.clone());
        }
        self.cache.sort_by_key(|item| item.name.to_lowercase());
        Ok(character)
    }

    pub(crate) fn delete(&mut self, id: CharacterId) -> Result<(), StoreError> {
        self.storage.delete(id)?;
        self.cache.retain(|character| character.id != id);
        Ok(())
    }

    pub(crate) fn duplicate(&mut self, id: CharacterId) -> Result<Character, StoreError> {
        let character = self.get(id).ok_or(StoreError::NotFound { id })?.duplicate();
        self.save(character)
    }

    pub(crate) fn import(&mut self, contents: &[u8]) -> Result<Character, StoreError> {
        let character = self.storage.import_json(contents)?;
        self.cache.push(character.clone());
        self.cache.sort_by_key(|item| item.name.to_lowercase());
        Ok(character)
    }

    pub(crate) fn search(&self, query: &str) -> Vec<Character> {
        let query = query.trim().to_lowercase();
        self.cache
            .iter()
            .filter(|character| {
                query.is_empty()
                    || character.name.to_lowercase().contains(&query)
                    || character
                        .cliches
                        .iter()
                        .any(|cliche| cliche.name.to_lowercase().contains(&query))
            })
            .cloned()
            .collect()
    }
}
