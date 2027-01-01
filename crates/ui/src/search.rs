//! Search a snapshot off the UI thread. Dropping a query cancels the previous scan.
use crate::state::State;
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Search {
    query: String,
    deadline: Option<Instant>,
    job: Option<(Arc<()>, mpsc::Receiver<HashSet<PathBuf>>)>,
    pub hits: HashSet<PathBuf>,
}

impl Search {
    pub fn busy(&self) -> bool {
        self.deadline.is_some() || self.job.is_some()
    }
}

impl State {
    pub fn poll_search(&mut self, now: Instant, tx: &mut rune::Tx) -> bool {
        let q = if self.searching && self.active.is_none() {
            self.workspace_query.text.trim()
        } else {
            ""
        };
        if self.results.query != q {
            self.results = Search {
                query: q.into(),
                deadline: (!q.is_empty()).then_some(now + Duration::from_millis(140)),
                ..Search::default()
            };
        }
        if let Some(due) = self.results.deadline {
            if now < due {
                tx.wake_after(due - now);
                return false;
            }
            self.results.deadline = None;
            let key = q.to_lowercase();
            let mut entries = vec![];
            for l in &self.libraries {
                l.root.collect(&mut entries);
            }
            let mut reads = vec![];
            for e in entries {
                if e.name().to_lowercase().contains(&key) {
                    self.results.hits.insert(e.path.clone());
                } else if !e.folder && !e.is_pdf() {
                    let editing = self
                        .tabs
                        .iter()
                        .find(|t| t.path == e.path && t.dirty())
                        .map(|t| t.source().to_owned());
                    reads.push((e.path.clone(), editing));
                }
            }
            let (send, recv) = mpsc::channel();
            let token = Arc::new(());
            let cancel = Arc::downgrade(&token);
            self.results.job = Some((token, recv));
            std::thread::spawn(move || {
                let mut hits = HashSet::new();
                for (path, draft) in reads {
                    if cancel.upgrade().is_none() {
                        return;
                    }
                    if draft
                        .or_else(|| fs::read_to_string(&path).ok())
                        .is_some_and(|body| body.to_lowercase().contains(&key))
                    {
                        hits.insert(path);
                    }
                }
                let _ = send.send(hits);
            });
            tx.wake_after(Duration::from_millis(25));
            return true;
        }
        if let Some((_, recv)) = &self.results.job {
            match recv.try_recv() {
                Ok(paths) => self.results.hits.extend(paths),
                Err(mpsc::TryRecvError::Empty) => {
                    tx.wake_after(Duration::from_millis(25));
                    return false;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.message = self
                        .lang()
                        .t(
                            "搜索未完成，请重新搜索",
                            "Search was interrupted, please try again",
                        )
                        .into();
                }
            }
            self.results.job = None;
            return true;
        }
        false
    }
}
