//! Game files to import that arrive from outside the UI: double-clicked in
//! Finder (tao's `Event::Opened`) or named on the command line (spec
//! 2026-12-05 §5.5). They can arrive before the UI is up, so they wait here
//! until the UI connects a sink, which then gets them in order.

use std::path::PathBuf;
use std::sync::Mutex;

type Sink = Box<dyn FnMut(PathBuf) + Send>;

#[derive(Default)]
pub struct Opener {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    queue: Vec<PathBuf>,
    sink: Option<Sink>,
}

impl Opener {
    pub fn open(&self, path: PathBuf) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match inner.sink.as_mut() {
            Some(sink) => sink(path),
            None => inner.queue.push(path),
        }
    }

    /// Hand everything queued to `sink`, then send new paths straight to it.
    pub fn connect(&self, mut sink: Sink) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for path in inner.queue.drain(..) {
            sink(path);
        }
        inner.sink = Some(sink);
    }
}

impl PartialEq for Opener {
    /// One opener per app: compare by address.
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn paths_wait_until_connected_then_flow_in_order() {
        let opener = Opener::default();
        opener.open("a.meldfelt".into());
        opener.open("b.meldfelt".into());
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = got.clone();
        opener.connect(Box::new(move |p| sink.lock().unwrap().push(p)));
        opener.open("c.meldfelt".into());
        let got: Vec<PathBuf> = got.lock().unwrap().clone();
        assert_eq!(
            got,
            ["a.meldfelt", "b.meldfelt", "c.meldfelt"].map(PathBuf::from)
        );
    }
}
