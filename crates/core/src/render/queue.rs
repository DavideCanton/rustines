use std::collections::HashMap;

use crate::render::{Drawable, VideoOutput};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderingLayer {
    StatusText,
    Script,
}

struct QueueItem {
    drawable: Box<dyn Drawable>,
    frame_counter: u64,
}

pub struct RenderQueue {
    layers: HashMap<RenderingLayer, Vec<QueueItem>>,
}

impl RenderQueue {
    pub fn new() -> Self {
        Self {
            layers: HashMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.layers.values().map(|v| v.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn enqueue<D: Drawable + 'static>(
        &mut self,
        layer: RenderingLayer,
        drawable: D,
        duration: u64,
    ) {
        self.layers.entry(layer).or_default().push(QueueItem {
            drawable: Box::new(drawable),
            frame_counter: duration,
        });
    }

    pub fn clear_layer(&mut self, layer: RenderingLayer) {
        if let Some(vec) = self.layers.get_mut(&layer) {
            vec.clear();
        }
    }

    pub fn draw(&mut self, video: &mut dyn VideoOutput) {
        for layer in self.layers.values_mut() {
            layer.retain_mut(|item| {
                if item.frame_counter > 0 {
                    item.drawable.render(video);
                    item.frame_counter -= 1;
                }
                item.frame_counter > 0
            });
        }

        video.draw();

        self.layers.retain(|_, v| !v.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::{cell::RefCell, fs::File, io, rc::Rc};

    type Log = Rc<RefCell<Vec<usize>>>;

    struct CountingVideo {
        draw_count: u64,
    }

    impl CountingVideo {
        fn new() -> Self {
            Self { draw_count: 0 }
        }

        fn draw_count(&self) -> u64 {
            self.draw_count
        }
    }

    impl VideoOutput for CountingVideo {
        fn render_pixel(&mut self, _x: usize, _y: usize, _rgba: u32) {}
        fn draw(&mut self) {
            self.draw_count += 1;
        }
        fn dump_frame(&self, _file: &mut File) -> io::Result<()> {
            Ok(())
        }
    }

    struct RenderTracker {
        id: usize,
        render_count: RefCell<u64>,
        log: Option<Log>,
    }

    impl RenderTracker {
        fn without_log(id: usize) -> Self {
            Self {
                id,
                render_count: RefCell::new(0),
                log: None,
            }
        }

        fn new(id: usize, log: Log) -> Self {
            Self {
                id,
                render_count: RefCell::new(0),
                log: Some(log),
            }
        }

        fn render_count(&self) -> u64 {
            *self.render_count.borrow()
        }
    }

    fn make_tracker_no_log(id: usize) -> Rc<RenderTracker> {
        Rc::new(RenderTracker::without_log(id))
    }

    impl Drawable for RenderTracker {
        fn render(&self, _video: &mut dyn VideoOutput) {
            *self.render_count.borrow_mut() += 1;
            if let Some(log) = &self.log {
                log.borrow_mut().push(self.id);
            }
        }
    }

    impl Drawable for Rc<RenderTracker> {
        fn render(&self, video: &mut dyn VideoOutput) {
            (**self).render(video);
        }
    }

    #[test]
    fn test_new_queue_is_empty() {
        let queue = RenderQueue::new();
        assert!(queue.is_empty());
        assert_eq!(queue.len(), 0);
        assert!(queue.layers.is_empty());
    }

    #[test]
    fn test_enqueue_adds_item() {
        let mut queue = RenderQueue::new();
        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(1), 3);

        let layer = queue.layers.get(&RenderingLayer::StatusText).unwrap();
        assert_eq!(layer.len(), 1);
        assert_eq!(layer[0].frame_counter, 3);
        assert!(!queue.is_empty());
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn test_enqueue_multiple_items() {
        let mut queue = RenderQueue::new();

        queue.enqueue(RenderingLayer::Script, make_tracker_no_log(1), 2);
        queue.enqueue(RenderingLayer::Script, make_tracker_no_log(2), 4);

        let layer = queue.layers.get(&RenderingLayer::Script).unwrap();
        assert_eq!(layer.len(), 2);
        assert!(!queue.is_empty());
        assert_eq!(queue.len(), 2);

        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(3), 2);
        assert!(!queue.is_empty());
        assert_eq!(queue.len(), 3);
    }

    #[test]
    fn test_enqueue_different_layers() {
        let mut queue = RenderQueue::new();
        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(1), 1);

        assert!(queue.layers.contains_key(&RenderingLayer::StatusText));
        assert!(!queue.layers.contains_key(&RenderingLayer::Script));
    }

    #[test]
    fn test_draw_decrements_frame_counter() {
        let mut queue = RenderQueue::new();
        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(1), 2);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        let layer = queue.layers.get(&RenderingLayer::StatusText).unwrap();
        assert_eq!(layer[0].frame_counter, 1);
    }

    #[test]
    fn test_draw_removes_expired_items() {
        let mut queue = RenderQueue::new();

        let tracker = make_tracker_no_log(1);
        queue.enqueue(RenderingLayer::StatusText, tracker, 1);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        assert!(!queue.layers.contains_key(&RenderingLayer::StatusText));
    }

    #[test]
    fn test_draw_keeps_active_items() {
        let mut queue = RenderQueue::new();

        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(1), 2);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        assert!(queue.layers.contains_key(&RenderingLayer::StatusText));
        let layer = queue.layers.get(&RenderingLayer::StatusText).unwrap();
        assert_eq!(layer.len(), 1);
    }

    #[test]
    fn test_draw_calls_render_on_active_items() {
        let mut queue = RenderQueue::new();

        let tracker = make_tracker_no_log(1);
        queue.enqueue(RenderingLayer::StatusText, tracker.clone(), 1);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        assert_eq!(tracker.render_count(), 1);
        assert_eq!(video.draw_count(), 1);
    }

    #[test]
    fn test_draw_multiple_frames() {
        let mut queue = RenderQueue::new();
        let tracker = make_tracker_no_log(1);
        queue.enqueue(RenderingLayer::StatusText, tracker.clone(), 3);

        let mut video = CountingVideo::new();
        for _ in 0..3 {
            queue.draw(&mut video);
        }

        assert_eq!(tracker.render_count(), 3);
        assert_eq!(video.draw_count(), 3);
        assert!(!queue.layers.contains_key(&RenderingLayer::StatusText));
    }

    #[test]
    fn test_clear_layer_clears_items() {
        let mut queue = RenderQueue::new();

        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(1), 5);

        queue.clear_layer(RenderingLayer::StatusText);

        let layer = queue.layers.get(&RenderingLayer::StatusText).unwrap();
        assert!(layer.is_empty());
    }

    #[test]
    fn test_clear_layer_does_not_affect_other_layers() {
        let mut queue = RenderQueue::new();

        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(1), 5);
        queue.enqueue(RenderingLayer::Script, make_tracker_no_log(2), 5);

        queue.clear_layer(RenderingLayer::StatusText);

        assert!(queue.layers.contains_key(&RenderingLayer::StatusText));
        assert!(
            queue
                .layers
                .get(&RenderingLayer::StatusText)
                .unwrap()
                .is_empty()
        );
        assert!(queue.layers.contains_key(&RenderingLayer::Script));
        assert_eq!(queue.layers.get(&RenderingLayer::Script).unwrap().len(), 1);
    }

    #[test]
    fn test_clear_layer_on_missing_layer() {
        let mut queue = RenderQueue::new();
        queue.clear_layer(RenderingLayer::StatusText);
        // should not panic
    }

    #[test]
    fn test_draw_with_mixed_layers() {
        let mut queue = RenderQueue::new();

        queue.enqueue(RenderingLayer::StatusText, make_tracker_no_log(1), 1);
        queue.enqueue(RenderingLayer::Script, make_tracker_no_log(2), 2);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        // StatusText layer should be removed (frame_counter went from 1 to 0)
        assert!(!queue.layers.contains_key(&RenderingLayer::StatusText));
        // Script layer should still exist (frame_counter went from 2 to 1)
        assert!(queue.layers.contains_key(&RenderingLayer::Script));
        let script_layer = queue.layers.get(&RenderingLayer::Script).unwrap();
        assert_eq!(script_layer[0].frame_counter, 1);

        queue.draw(&mut video);

        assert!(!queue.layers.contains_key(&RenderingLayer::StatusText));
        assert!(!queue.layers.contains_key(&RenderingLayer::Script));
    }

    #[test]
    fn test_draw_zero_duration_item() {
        let mut queue = RenderQueue::new();
        let tracker = make_tracker_no_log(1);
        queue.enqueue(RenderingLayer::StatusText, tracker.clone(), 0);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        assert_eq!(tracker.render_count(), 0);
        assert_eq!(video.draw_count(), 1);
        assert!(!queue.layers.contains_key(&RenderingLayer::StatusText));
    }

    #[test]
    fn test_draw_partial_expiry() {
        let mut queue = RenderQueue::new();

        let tracker1 = make_tracker_no_log(1);
        let tracker2 = make_tracker_no_log(2);
        queue.enqueue(RenderingLayer::StatusText, tracker1.clone(), 1);
        queue.enqueue(RenderingLayer::StatusText, tracker2.clone(), 3);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        assert_eq!(tracker1.render_count(), 1);
        assert_eq!(tracker2.render_count(), 1);

        let layer = queue.layers.get(&RenderingLayer::StatusText).unwrap();
        assert_eq!(layer.len(), 1);
        assert_eq!(layer[0].frame_counter, 2);
    }

    #[test]
    fn test_draw_preserves_enqueue_order() {
        let mut queue = RenderQueue::new();

        let shared_log = Rc::new(RefCell::new(Vec::new()));
        let tracker1 = Rc::new(RenderTracker::new(1, shared_log.clone()));
        let tracker2 = Rc::new(RenderTracker::new(2, shared_log.clone()));
        let tracker3 = Rc::new(RenderTracker::new(3, shared_log.clone()));

        queue.enqueue(RenderingLayer::StatusText, tracker1.clone(), 2);
        queue.enqueue(RenderingLayer::StatusText, tracker2.clone(), 2);
        queue.enqueue(RenderingLayer::StatusText, tracker3.clone(), 2);

        let mut video = CountingVideo::new();
        queue.draw(&mut video);

        let order = shared_log.borrow().clone();
        assert_eq!(order, vec![tracker1.id, tracker2.id, tracker3.id]);
    }

    #[test]
    fn test_draw_preserves_order_across_multiple_frames() {
        let mut queue = RenderQueue::new();

        let shared_log = Rc::new(RefCell::new(Vec::new()));
        let tracker1 = Rc::new(RenderTracker::new(1, shared_log.clone()));
        let tracker2 = Rc::new(RenderTracker::new(2, shared_log.clone()));

        queue.enqueue(RenderingLayer::StatusText, tracker1.clone(), 3);
        queue.enqueue(RenderingLayer::StatusText, tracker2.clone(), 4);

        let mut video = CountingVideo::new();
        for _ in 0..4 {
            queue.draw(&mut video);
        }

        let order = shared_log.borrow().clone();
        assert_eq!(
            order,
            vec![
                tracker1.id,
                tracker2.id,
                tracker1.id,
                tracker2.id,
                tracker1.id,
                tracker2.id,
                tracker2.id,
            ]
        );
    }
}
