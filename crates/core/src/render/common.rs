pub struct Border {
    pub(crate) width: usize,
    pub(crate) color: u32,
}

impl Border {
    pub fn new(width: usize, color: u32) -> Self {
        Self { width, color }
    }
}
