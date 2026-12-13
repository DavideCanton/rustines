use std::collections::HashMap;

use crate::{Drawable, VideoOutput};

pub type QueueId = u32;

struct QueueItem {
    drawable: Box<dyn Drawable>,
    frame_counter: u64,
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

    pub fn enqueue<D: Drawable + 'static>(&mut self, drawable: D, duration: u64) {
        let item = QueueItem {
            drawable: Box::new(drawable),
            frame_counter: duration,
        };
        let id = self.next;
        self.items.insert(id, item);
        self.next += 1;
    }

    pub fn draw(&mut self, video: &mut dyn VideoOutput) {
        let mut to_remove = Vec::new();

        for (id, item) in self.items.iter_mut() {
            if item.frame_counter > 0 {
                item.drawable.render(video);
                item.frame_counter -= 1;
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
