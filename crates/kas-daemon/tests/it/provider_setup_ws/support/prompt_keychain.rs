//! Fake OS keychain: the first read of each existing item is a password prompt, and reads wait
//! until the test answers (the user is back at the machine). Never touches the real keychain.

use kas_app::{AppResult, SecretStore};
use kas_domain::{SecretKey, SecretValue};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};

#[derive(Default)]
pub(crate) struct PromptKeychain {
    items: Mutex<HashMap<String, String>>,
    answered: Mutex<bool>,
    wake: Condvar,
    reads: Mutex<Vec<String>>,
    prompts: Mutex<Vec<String>>,
    allowed: Mutex<HashSet<String>>,
}

impl PromptKeychain {
    /// An item an older version stored on its own.
    pub(crate) fn seed(&self, key: &str, value: &str) {
        self.items
            .lock()
            .unwrap()
            .insert(key.to_owned(), value.to_owned());
    }

    /// The user answers the prompt.
    pub(crate) fn answer(&self) {
        *self.answered.lock().unwrap() = true;
        self.wake.notify_all();
    }

    /// Every item read, in order.
    pub(crate) fn reads(&self) -> Vec<String> {
        self.reads.lock().unwrap().clone()
    }

    /// Items that asked for the password, in order.
    pub(crate) fn prompts(&self) -> Vec<String> {
        self.prompts.lock().unwrap().clone()
    }
}

/// Cloneable handle that implements [`SecretStore`] for the bundle.
#[derive(Clone, Default)]
pub(crate) struct PromptHandle(pub(crate) Arc<PromptKeychain>);

impl SecretStore for PromptHandle {
    fn get(&self, key: &SecretKey) -> AppResult<Option<SecretValue>> {
        let keychain = &self.0;
        keychain.reads.lock().unwrap().push(key.as_str().to_owned());
        let Some(raw) = keychain.items.lock().unwrap().get(key.as_str()).cloned() else {
            return Ok(None);
        };
        if keychain
            .allowed
            .lock()
            .unwrap()
            .insert(key.as_str().to_owned())
        {
            keychain
                .prompts
                .lock()
                .unwrap()
                .push(key.as_str().to_owned());
        }
        let mut answered = keychain.answered.lock().unwrap();
        while !*answered {
            answered = keychain.wake.wait(answered).unwrap();
        }
        Ok(Some(SecretValue::new(raw).unwrap()))
    }

    fn set(&self, key: &SecretKey, value: SecretValue) -> AppResult<()> {
        self.0
            .items
            .lock()
            .unwrap()
            .insert(key.as_str().to_owned(), value.expose().to_owned());
        Ok(())
    }

    fn delete(&self, key: &SecretKey) -> AppResult<()> {
        self.0.items.lock().unwrap().remove(key.as_str());
        Ok(())
    }
}
