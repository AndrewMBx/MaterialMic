//! Remembers this PC's id and the phones that were paired with it.

use crate::util::{hex, unhex};
use anyhow::Result;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone)]
pub struct Phone {
    pub id: String,
    pub name: String,
    /// Pairing key, hex.
    pub key: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Data {
    pc_id: String,
    phones: Vec<Phone>,
}

pub struct Store {
    path: Option<PathBuf>,
    data: Mutex<Data>,
}

impl Store {
    /// Loads (or creates) the store at `path`. `None` keeps everything in memory (tests).
    pub fn open(path: Option<PathBuf>) -> Result<Self> {
        let mut data: Data = match &path {
            Some(p) if p.exists() => serde_json::from_slice(&std::fs::read(p)?)?,
            _ => Data::default(),
        };
        if data.pc_id.is_empty() {
            let mut id = [0u8; 16];
            rand::rngs::OsRng.fill_bytes(&mut id);
            data.pc_id = hex(&id);
        }
        let store = Self { path, data: Mutex::new(data) };
        store.save()?;
        Ok(store)
    }

    pub fn pc_id(&self) -> String {
        self.data.lock().unwrap().pc_id.clone()
    }

    pub fn key_for(&self, phone_id: &str) -> Option<[u8; 32]> {
        let data = self.data.lock().unwrap();
        let phone = data.phones.iter().find(|p| p.id == phone_id)?;
        unhex(&phone.key).ok()?.try_into().ok()
    }

    pub fn add_phone(&self, id: &str, name: &str, key: &[u8; 32]) -> Result<()> {
        {
            let mut data = self.data.lock().unwrap();
            data.phones.retain(|p| p.id != id);
            data.phones.push(Phone { id: id.into(), name: name.into(), key: hex(key) });
        }
        self.save()
    }

    fn save(&self) -> Result<()> {
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(path, serde_json::to_vec_pretty(&*self.data.lock().unwrap())?)?;
        }
        Ok(())
    }
}

/// `%APPDATA%\MaterialMic\receiver.json` on Windows, `~/.config/materialmic/receiver.json` elsewhere.
pub fn default_path() -> Option<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata).join("MaterialMic").join("receiver.json"));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config").join("materialmic").join("receiver.json"))
}
