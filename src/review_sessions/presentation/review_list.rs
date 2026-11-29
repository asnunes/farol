use std::fmt::{self, Display, Formatter};

use super::ReviewInfo;

pub struct ReviewList<'a> {
    pub base_url: &'a str,
    pub rows: &'a [ReviewInfo],
}

impl Display for ReviewList<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.rows.is_empty() {
            return writeln!(f, "No open reviews.");
        }
        for row in self.rows {
            writeln!(
                f,
                "{}  {} → {}  {}{}  {}{}",
                row.label(),
                row.branch,
                row.base,
                self.base_url,
                row.path(),
                row.root.display(),
                if row.available { "" } else { "  Unavailable" }
            )?;
        }
        Ok(())
    }
}
