//! What fits on one screen. The watched board is cut to it, because a terminal scrolls
//! away what is longer.

use crate::block::Block;
use crate::text::Text;
use crate::theme;

/// Return the lines of a block that fit on a screen of that size. The last one says how
/// many do not.
pub fn fitted(block: &Block, width: usize, height: usize) -> Vec<Text> {
    let mut lines = block.render(width);
    if lines.len() > height {
        let shown = height.saturating_sub(1);
        let hidden = lines.len() - shown;
        lines.truncate(shown);
        lines.push(theme::warning(&format!("{hidden} more lines do not fit here")));
    }
    lines
}
