//! Serializes startup changes and returns a fresh inventory and recovery history.

use crate::{
    engine::Engine,
    model::{Backup, Entry, Inventory, Operation},
    windows_sources,
};
use anyhow::Result;
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
};

pub(crate) enum Command {
    Scan,
    Change(Box<Entry>, Operation),
    Restore(String),
    Add(String, PathBuf),
}

pub(crate) struct Response {
    pub(crate) result: Result<()>,
    pub(crate) inventory: Result<Inventory>,
    pub(crate) backups: Result<Vec<Backup>>,
    pub(crate) mutated: bool,
}

pub(crate) struct Worker {
    commands: Sender<Command>,
    responses: Receiver<Response>,
}

impl Worker {
    #[cfg(test)]
    pub(crate) fn pending_scan_fixture() -> (Self, Receiver<Command>) {
        let (commands, scans) = mpsc::channel();
        let (_, responses) = mpsc::channel();
        (
            Self {
                commands,
                responses,
            },
            scans,
        )
    }

    pub(crate) fn start(notify: impl Fn() + Send + 'static) -> Self {
        let (commands, incoming) = mpsc::channel();
        let (outgoing, responses) = mpsc::channel();
        std::thread::spawn(move || {
            let engine = Engine::new();
            while let Ok(command) = incoming.recv() {
                let mutated = !matches!(command, Command::Scan);
                let result = match command {
                    Command::Scan => Ok(()),
                    Command::Change(entry, operation) => engine.apply(&entry, operation),
                    Command::Restore(id) => engine.restore(&id),
                    Command::Add(name, path) => engine.add(&name, &path),
                };
                let inventory = windows_sources::scan().and_then(|mut report| {
                    engine.merge_disabled(&mut report)?;
                    Ok(report)
                });
                if outgoing
                    .send(Response {
                        result,
                        inventory,
                        backups: engine.backups(),
                        mutated,
                    })
                    .is_err()
                {
                    break;
                }
                notify();
            }
        });
        Self {
            commands,
            responses,
        }
    }

    pub(crate) fn send(&self, command: Command) -> Result<(), mpsc::SendError<Command>> {
        self.commands.send(command)
    }

    pub(crate) fn try_response(&self) -> Result<Response, TryRecvError> {
        self.responses.try_recv()
    }
}
