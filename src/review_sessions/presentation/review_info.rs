use super::ReviewInfo;

impl ReviewInfo {
    pub fn url(&self, port: u16) -> String {
        format!("http://127.0.0.1:{port}{}", self.path())
    }
    pub fn path(&self) -> String {
        format!("/r/{}/{}", self.repo, self.alias)
    }
}
