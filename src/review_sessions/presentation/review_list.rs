use std::fmt::{self, Display, Formatter};

use crate::review_sessions::domain::ListedReview;

pub struct ReviewList<'a> {
    pub rows: &'a [ListedReview],
}

impl Display for ReviewList<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.rows.is_empty() {
            return writeln!(f, "No open reviews.");
        }
        for ListedReview { port, review: row } in self.rows {
            writeln!(
                f,
                "{}  {} → {}  {}  {}{}",
                row.label(),
                row.branch,
                row.base,
                row.url(*port),
                row.root.display(),
                if row.available { "" } else { "  Unavailable" }
            )?;
        }
        Ok(())
    }
}
