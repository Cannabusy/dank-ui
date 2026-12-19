use crate::widgets::NoticeKind;
use std::collections::{HashMap, VecDeque};

/// Single entry inside [`LogBuffer`].
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub source: String,
    pub kind: NoticeKind,
    pub message: String,
}

/// Bounded ring-buffer log monitor (zero unbounded heap growth for long-running hooks/bots).
#[derive(Debug)]
pub struct LogBuffer {
    entries: VecDeque<LogEntry>,
    capacity: usize,
    seq: u64,
}

impl Default for LogBuffer {
    fn default() -> Self {
        Self::with_capacity(256)
    }
}

impl LogBuffer {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity.min(512)),
            capacity: capacity.max(16),
            seq: 0,
        }
    }

    pub fn push(
        &mut self,
        source: impl Into<String>,
        kind: NoticeKind,
        message: impl Into<String>,
    ) {
        self.seq += 1;
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(LogEntry {
            timestamp: format!("#{:04}", self.seq),
            source: source.into(),
            kind,
            message: message.into(),
        });
    }

    pub fn ok(&mut self, source: impl Into<String>, msg: impl Into<String>) {
        self.push(source, NoticeKind::Ok, msg);
    }

    pub fn warn(&mut self, source: impl Into<String>, msg: impl Into<String>) {
        self.push(source, NoticeKind::Warn, msg);
    }

    pub fn err(&mut self, source: impl Into<String>, msg: impl Into<String>) {
        self.push(source, NoticeKind::Err, msg);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = &LogEntry> {
        self.entries.iter()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Footer notification toast (renders cleanly inside the bottom footer with zero top layout shift).
#[derive(Debug, Clone)]
pub struct FooterNotification {
    pub kind: NoticeKind,
    pub message: String,
    pub elapsed: f32,
    pub duration: f32,
}

impl FooterNotification {
    pub fn remaining_fraction(&self) -> f32 {
        (1.0 - (self.elapsed / self.duration.max(0.1))).clamp(0.0, 1.0)
    }
}

/// Manages bottom-footer notifications without shifting any UI layout.
#[derive(Debug, Default)]
pub struct NotificationManager {
    active: Option<FooterNotification>,
}

impl NotificationManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn notify(&mut self, kind: NoticeKind, message: impl Into<String>) {
        self.active = Some(FooterNotification {
            kind,
            message: message.into(),
            elapsed: 0.0,
            duration: 4.0,
        });
    }

    pub fn dismiss(&mut self) {
        self.active = None;
    }

    pub fn tick(&mut self, dt: f32) -> bool {
        if let Some(n) = &mut self.active {
            n.elapsed += dt;
            if n.elapsed >= n.duration {
                self.active = None;
                return false;
            }
            return true;
        }
        false
    }

    pub fn current(&self) -> Option<&FooterNotification> {
        self.active.as_ref()
    }
}

/// Decoupled topic-based event bus so hooks, IPC bridges, bots, and UI plugins communicate cleanly.
#[derive(Debug, Default)]
pub struct EventBus {
    queues: HashMap<String, VecDeque<String>>,
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn emit(&mut self, topic: impl Into<String>, payload: impl Into<String>) {
        let q = self.queues.entry(topic.into()).or_default();
        if q.len() >= 128 {
            q.pop_front();
        }
        q.push_back(payload.into());
    }

    pub fn drain(&mut self, topic: &str) -> Vec<String> {
        self.queues
            .get_mut(topic)
            .map(|q| q.drain(..).collect())
            .unwrap_or_default()
    }

    pub fn pending_count(&self, topic: &str) -> usize {
        self.queues.get(topic).map_or(0, |q| q.len())
    }
}
