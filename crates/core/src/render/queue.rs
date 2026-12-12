use std::collections::HashMap;

use crate::{Drawable, VideoOutput};

use web_time::{Duration, Instant};

pub type QueueId = u32;

struct QueueItem {
    drawable: Box<dyn Drawable>,
    valid_until: Instant,
}

impl QueueItem {
    fn is_valid(&self, now: Instant) -> bool {
        now <= self.valid_until
    }
}

pub struct RenderQueue {
    items: HashMap<QueueId, QueueItem>,
    next: QueueId,
}

impl RenderQueue {
    pub fn new() -> Self {
        Self {
            items: HashMap::new(),
            next: 1,
        }
    }

    pub fn enqueue<D: Drawable + 'static>(&mut self, drawable: D, duration: u64) -> QueueId {
        let item = QueueItem {
            drawable: Box::new(drawable),
            valid_until: Instant::now() + Duration::from_secs(duration),
        };
        let id = self.next;
        self.items.insert(id, item);
        self.next += 1;
        id
    }

    pub fn remove(&mut self, id: QueueId) -> bool {
        if self.items.contains_key(&id) {
            self.items.remove(&id);
            true
        } else {
            false
        }
    }

    pub fn draw(&mut self, video: &mut dyn VideoOutput) {
        let mut to_remove = Vec::new();
        let now = Instant::now();

        for (id, item) in self.items.iter() {
            if item.is_valid(now) {
                item.drawable.render(video);
            } else {
                to_remove.push(*id);
            }
        }

        video.draw();

        if !to_remove.is_empty() {
            for id in to_remove {
                self.items.remove(&id);
            }
        }
    }
}
