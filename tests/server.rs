//! The HTTP surface, against a real server.
//!
//! Driven over the wire rather than by handing the router a request: the
//! browser talks to a process, and everything between the socket and the map on
//! disk — the composition root, the listener, git, the store — is part of what
//! can break. Injecting fakes underneath would test the handlers and vouch for
//! none of that.

mod common;

use common::{Repo, numbered};
use serde_json::Value;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A running `farol open`, killed when the test ends.
struct Serving {
    repo: Repo,
    child: Child,
    port: u16,
    id: String,
}

impl Serving {
    /// A branch with one mapped file and a note on it, already being served.
    fn new() -> Self {
        Self::with(&["--no-watch"])
    }

    fn with(extra: &[&str]) -> Self {
        Self::over(mapped(), extra)
    }

    /// The same, over a review the test built itself — for the ones that need
    /// something `mapped` does not have, like a file the branch deleted.
    fn over(repo: Repo, extra: &[&str]) -> Self {
        Self::over_from(repo, extra, &[])
    }

    /// Started from inside an agent session, which is to say with the
    /// variables its harness exports.
    fn from_session(env: &[(&str, &str)]) -> Self {
        Self::over_from(mapped(), &["--no-watch"], env)
    }

    fn over_from(repo: Repo, extra: &[&str], env: &[(&str, &str)]) -> Self {
        // Never deliver test prompts to a CLI installed on the host.
        let agents = repo.path().join(".farol-config/farol/agents");
        std::fs::create_dir_all(&agents).unwrap();
        if !agents.join("providers.json").exists() {
            std::fs::write(
                agents.join("providers.json"),
                include_str!("fixtures/unavailable-providers.json"),
            )
            .unwrap();
        }
        // Each test owns its listener and gets an ephemeral port.
        let mut args = vec![
            "open".to_string(),
            "--no-browser".to_string(),
            "--foreground".to_string(),
            "--initial-port".to_string(),
            "0".to_string(),
        ];
        args.extend(extra.iter().map(|s| s.to_string()));

        let mut child = repo
            .command(&args.iter().map(String::as_str).collect::<Vec<_>>())
            .envs(env.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("farol open should start");

        let port = port_from(child.stdout.take().expect("stdout was piped"));
        let serving = Serving {
            repo,
            child,
            port,
            id: first_review(port)["id"].as_str().unwrap().into(),
        };
        serving
            .try_get("/api/review")
            .expect("the server should have come up");
        serving
    }

    fn url(&self, path: &str) -> String {
        let global = path.starts_with("/api/authoring")
            || path.starts_with("/api/highlights")
            || path.starts_with("/api/config")
            || path.starts_with("/api/sessions")
            || path == "/api/lenses"
            || (path.starts_with("/api/lenses/") && path != "/api/lenses/seen");
        if !global && let Some(resource) = path.strip_prefix("/api/") {
            return format!(
                "http://127.0.0.1:{}/api/sessions/{}/{resource}",
                self.port, self.id
            );
        }
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    /// Ask until it answers, or give up.
    fn try_get(&self, path: &str) -> Option<String> {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            let out = Command::new("curl")
                .args(["-sf", &self.url(path)])
                .output()
                .ok()?;
            if out.status.success() {
                return Some(String::from_utf8_lossy(&out.stdout).into_owned());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    fn get(&self, path: &str) -> String {
        self.try_get(path)
            .unwrap_or_else(|| panic!("GET {path} never answered"))
    }

    fn json(&self, path: &str) -> Value {
        serde_json::from_str(&self.get(path)).expect("the body should be json")
    }

    fn file_mark(&self, path: &str, viewed: bool) -> String {
        let review = self.json("/api/review");
        let file = review["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|block| block["files"].as_array().unwrap())
            .find(|file| file["path"] == path)
            .unwrap();
        serde_json::json!({"path": path, "viewed": viewed, "contentVersion": file["contentVersion"]}).to_string()
    }

    /// The comments on one file, which is the only cut the page ever asks for
    /// and therefore the shape they go out in.
    fn comments_on(&self, path: &str) -> Vec<Value> {
        match self.json("/api/comments")["files"].get(path) {
            Some(here) => here.as_array().expect("a file holds a list").clone(),
            None => Vec::new(),
        }
    }

    /// How many are open across the whole review.
    fn comment_count(&self) -> usize {
        self.json("/api/comments")["files"]
            .as_object()
            .expect("the comments go out keyed by file")
            .values()
            .map(|here| here.as_array().unwrap().len())
            .sum()
    }

    /// Status code and body, for the requests that are meant to be refused.
    fn probe(&self, method: &str, path: &str, body: Option<&str>) -> (u32, String) {
        self.probe_headers(method, path, body, &[])
    }

    fn probe_headers(
        &self,
        method: &str,
        path: &str,
        body: Option<&str>,
        headers: &[(&str, &str)],
    ) -> (u32, String) {
        let mut args = vec![
            "-s".to_string(),
            "-o".to_string(),
            "/dev/stderr".to_string(),
            "-w".to_string(),
            "%{http_code}".to_string(),
            "-X".to_string(),
            method.to_string(),
        ];
        if let Some(body) = body {
            args.extend([
                "-H".to_string(),
                "content-type: application/json".to_string(),
                "-d".to_string(),
                body.to_string(),
            ]);
        }
        for (name, value) in headers {
            args.extend(["-H".into(), format!("{name}: {value}")]);
        }
        args.extend(["--max-time".into(), "5".into()]);
        args.push(self.url(path));

        let out = Command::new("curl")
            .args(&args)
            .output()
            .expect("curl runs");
        (
            String::from_utf8_lossy(&out.stdout).trim().parse().unwrap(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        // `SIGTERM`, not `kill`: the server shuts down cleanly and the process
        // runs its exit handlers. Cutting it down mid-flight would also throw
        // away the coverage it recorded, which is how the drop in these files
        // was first noticed.
        let terminated = Command::new("kill")
            .args(["-TERM", &self.child.id().to_string()])
            .status()
            .is_ok_and(|s| s.success());

        if !terminated {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

/// A branch with a map worth serving: two blocks, all three levels of prose,
/// and a file in focus.
fn mapped() -> Repo {
    let repo = Repo::new();
    repo.feature();
    repo.write("src/b.rs", &numbered(20));
    repo.write("Cargo.lock", "checksums\n");
    repo.commit("more to review");
    repo.derive();
    repo.core_block(&["src/a.rs"]);
    repo.ok(&["file", "update", "core", "src/a.rs", "--note", "start here"]);
    repo.ok(&[
        "line",
        "add",
        "core",
        "src/a.rs",
        "10-12",
        "--note",
        "the actual fix",
    ]);
    repo.ok(&[
        "block",
        "add",
        "wiring",
        "--title",
        "The wiring",
        "--context",
        "why",
        "src/b.rs",
    ]);
    repo.ok(&["file", "add", "wiring", "Cargo.lock"]);
    repo
}

/// A review with an old side worth commenting on: one file the branch deleted
/// whole, and one it edited in place so the same line number exists on both
/// sides and means two different things.
fn with_a_deletion() -> Repo {
    let repo = Repo::new();
    repo.write("src/gone.rs", &numbered(6));
    repo.write("src/keep.rs", &numbered(20));
    repo.commit("what the branch will take away and change");
    repo.feature();
    repo.git(&["rm", "-q", "src/gone.rs"]);
    repo.write(
        "src/keep.rs",
        &numbered(20).replace("line 5\n", "line five\n"),
    );
    repo.commit("delete one file and edit another");
    repo.derive();
    repo.core_block(&["src/a.rs", "src/gone.rs", "src/keep.rs"]);
    repo
}

/// The port the server actually got, off the line it prints on the way up.
/// Reading it back is the only account that cannot be stale.
fn port_from(stdout: std::process::ChildStdout) -> u16 {
    use std::io::{BufRead, BufReader};

    BufReader::new(stdout)
        .lines()
        .map_while(Result::ok)
        .find_map(|line| port_in(&line))
        .expect("the server never said where it was listening")
}

fn port_in(line: &str) -> Option<u16> {
    line.split_once("http://127.0.0.1:")?
        .1
        .split('/')
        .next()?
        .trim()
        .parse()
        .ok()
}

fn first_review(port: u16) -> Value {
    let mut response = ureq::get(format!("http://127.0.0.1:{port}/api/sessions"))
        .call()
        .unwrap();
    let rows: Vec<Value> =
        serde_json::from_str(&response.body_mut().read_to_string().unwrap()).unwrap();
    rows.into_iter().next().unwrap()
}

#[test]
fn foreign_hosts_and_origins_cannot_read_any_local_surface() {
    let s = Serving::new();
    for path in [
        "/api/review",
        "/api/file?path=src/a.rs",
        "/api/lines?path=src/a.rs&from=1&to=2",
        "/api/comments",
        "/api/github",
        "/api/watch",
        "/health",
        "/",
    ] {
        for headers in [
            vec![("Host", "foreign.example")],
            vec![("Origin", "http://foreign.example")],
            vec![("Sec-Fetch-Site", "cross-site")],
        ] {
            let (status, body) = s.probe_headers("GET", path, None, &headers);
            assert_eq!(status, 403, "{path}: {headers:?}: {body}");
            assert!(body.contains("local review page"), "{body}");
        }
    }
}

#[test]
fn foreign_origins_cannot_change_state_or_start_publication() {
    let s = Serving::new();
    let before = s.json("/api/review");
    for (method, path, body) in [
        (
            "POST",
            "/api/viewed",
            r#"{"path":"src/a.rs","viewed":true}"#,
        ),
        (
            "POST",
            "/api/comments",
            r#"{"path":"src/a.rs","from":1,"to":1,"body":"unwanted"}"#,
        ),
        ("DELETE", "/api/comments/nonexistent", ""),
        ("POST", "/api/comments/nonexistent/send", ""),
        (
            "POST",
            "/api/comments/nonexistent/replies",
            r#"{"body":"unwanted"}"#,
        ),
        (
            "PUT",
            "/api/config",
            r#"{"key":"send_instruction","value":"unwanted"}"#,
        ),
        ("DELETE", "/api/config/send-instruction", ""),
        (
            "POST",
            "/api/lenses",
            r#"{"title":"x","group":"pr","prompt":"x"}"#,
        ),
        ("PUT", "/api/lenses/overview", r#"{"enabled":false}"#),
        ("DELETE", "/api/lenses/overview", ""),
        (
            "POST",
            "/api/lenses/seen",
            r#"{"lens":"overview","target":{"kind":"pr"},"seen":true}"#,
        ),
        ("POST", "/api/comments/nonexistent/generate", "{}"),
        (
            "POST",
            "/api/comments/nonexistent/pending",
            r#"{"body":"unwanted"}"#,
        ),
        (
            "PUT",
            "/api/comments/nonexistent/pending",
            r#"{"body":"unwanted"}"#,
        ),
        ("DELETE", "/api/comments/nonexistent/pending", ""),
        (
            "POST",
            "/api/github/review",
            r#"{"verdict":"comment","summary":"unwanted"}"#,
        ),
        ("PUT", "/api/mode", r#"{"mode":"peer"}"#),
        (
            "PUT",
            "/api/session",
            r#"{"base":"nonexistent","watch":false}"#,
        ),
    ] {
        let (status, response) = s.probe_headers(
            method,
            path,
            Some(body),
            &[("Origin", "http://foreign.example")],
        );
        assert_eq!(status, 403, "{method} {path}: {response}");
    }
    assert_eq!(
        s.json("/api/review"),
        before,
        "rejected requests must not change the review or session"
    );
    assert_eq!(s.comment_count(), 0);
    assert!(
        !s.repo
            .path()
            .join(".farol-config/farol/github-credential.json")
            .exists()
    );
}

#[test]
fn the_local_page_and_cli_can_still_read_and_update_the_review() {
    let s = Serving::new();
    for host in [
        format!("127.0.0.1:{}", s.port),
        format!("localhost:{}", s.port),
    ] {
        let origin = format!("http://{host}");
        let headers = [
            ("Host", host.as_str()),
            ("Origin", origin.as_str()),
            ("Sec-Fetch-Site", "same-origin"),
        ];
        assert_eq!(s.probe_headers("GET", "/api/review", None, &headers).0, 200);
        assert_eq!(
            s.probe_headers(
                "POST",
                "/api/viewed",
                Some(&s.file_mark("src/a.rs", true)),
                &headers
            )
            .0,
            200
        );
    }
    assert_eq!(s.json("/api/review")["viewedFiles"], 1);
    let result = s.repo.ok(&["open", "--no-browser", "--no-watch"]);
    assert!(
        result.contains(&s.url("")),
        "the CLI must reuse its existing server: {result}"
    );
    assert_eq!(s.json("/health")["port"], s.port);
}

// ---- what the screen is built from --------------------------------------

#[test]
fn the_review_arrives_in_the_order_the_author_chose() {
    let s = Serving::new();

    let review = s.json("/api/review");

    assert_eq!(review["branch"], "feature/x");
    assert_eq!(review["base"], "main");
    let blocks = review["blocks"].as_array().unwrap();
    assert_eq!(blocks[0]["slug"], "core");
    assert_eq!(blocks[1]["slug"], "wiring");
    assert_eq!(blocks[1]["title"], "The wiring");
}

#[test]
fn every_level_of_prose_the_session_wrote_reaches_the_browser() {
    // Block context, file note and line note are the whole product; if any of
    // them stops at the API the screen is a plain diff viewer.
    let s = Serving::new();

    let review = s.json("/api/review");

    let core = &review["blocks"][0];
    assert_eq!(core["context"], "c");
    let file = &core["files"][0];
    assert_eq!(file["path"], "src/a.rs");
    assert_eq!(file["note"], "start here");
    assert_eq!(file["lineNotes"][0]["text"], "the actual fix");
    assert_eq!(file["lineNotes"][0]["from"], 10);
    assert_eq!(file["lineNotes"][0]["to"], 12);
}

#[test]
fn files_are_optional_without_a_canonical_focus_field() {
    let s = Serving::new();

    let review = s.json("/api/review");

    let a = &review["blocks"][0]["files"][0];
    assert_eq!(a["path"], "src/a.rs");
    assert!(a.get("focus").is_none());
    assert_eq!(a["folded"], true);
}

#[test]
fn a_map_the_comparison_has_outlived_offers_nothing_to_read() {
    // The branch was merged and the local `main` moved up to it, so
    // `main...HEAD` is empty while the map still names four files. Offering
    // them anyway is what left the page on "Loading diff…": the pane asked for
    // a diff and this same server refused it.
    let s = Serving::new();
    assert_eq!(s.json("/api/review")["totalFiles"], 3);
    let map_before = maps(&s.repo);

    s.repo.git(&["branch", "-f", "main", "HEAD"]);

    let review = s.json("/api/review");
    assert_eq!(review["totalFiles"], 0);
    assert!(review["blocks"].as_array().unwrap().is_empty(), "{review}");
    assert!(
        review["unmapped"].as_array().unwrap().is_empty(),
        "{review}"
    );

    // And the file the map still names is refused, which is why it must not be
    // offered.
    assert_eq!(s.probe("GET", "/api/file?path=src/a.rs", None).0, 400);

    assert_eq!(
        maps(&s.repo),
        map_before,
        "reading the review must not rewrite the map to repair the display"
    );
}

#[test]
fn only_the_files_that_left_the_comparison_go() {
    // Half a merge: `main` moves up to the first commit of the branch, so
    // `src/a.rs` is now on both sides and the second commit is all that is
    // left to review.
    let s = Serving::new();
    s.repo.git(&["branch", "-f", "main", "HEAD~1"]);

    let review = s.json("/api/review");

    // `core` held only src/a.rs, which is on main now: the block goes with it
    // rather than leaving a band of prose over no diff.
    assert_eq!(review["blocks"].as_array().unwrap().len(), 1, "{review}");
    assert_eq!(review["blocks"][0]["slug"], "wiring");
    assert_eq!(review["blocks"][0]["files"][0]["path"], "src/b.rs");
    assert_eq!(review["blocks"][0]["files"][1]["path"], "Cargo.lock");
    assert_eq!(review["totalFiles"], 2);
    assert!(
        review["unmapped"].as_array().unwrap().is_empty(),
        "what is left is still mapped: {review}"
    );
    assert_eq!(s.probe("GET", "/api/file?path=src/a.rs", None).0, 400);
    assert_eq!(s.probe("GET", "/api/file?path=src/b.rs", None).0, 200);
}

/// Every stored map version, as bytes. What a test asserts has not moved when
/// it says the map is left alone.
fn maps(repo: &Repo) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for branch in std::fs::read_dir(repo.path().join(".git/farol")).unwrap() {
        let dir = branch.unwrap().path().join("maps");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            found.push((
                path.display().to_string(),
                std::fs::read_to_string(&path).unwrap(),
            ));
        }
    }
    found.sort();
    found
}

#[test]
fn the_diff_of_a_file_comes_back_with_the_line_numbers_the_notes_anchor_to() {
    let s = Serving::new();

    let diff = s.json("/api/file?path=src/a.rs");

    assert_eq!(diff["path"], "src/a.rs");
    assert_eq!(diff["binary"], false);
    let lines = diff["hunks"][0]["lines"].as_array().unwrap();
    assert!(
        lines.iter().any(|l| l["newNumber"] == 10),
        "the line the note points at has to be in the diff"
    );
}

#[test]
fn what_the_screen_reads_is_named_the_way_the_screen_names_things() {
    // Every other answer is built in `view.rs` and comes out in one
    // convention. The diff used to be the stored type serialised whole, so it
    // arrived in another, and carried two fields the screen has no use for.
    let s = Serving::new();

    let diff = s.json("/api/file?path=src/a.rs");

    assert!(diff["hunks"][0]["newStart"].is_number(), "{diff}");
    assert!(diff["lineCount"].is_number(), "{diff}");
    assert!(diff.get("old_path").is_none(), "{diff}");
    assert!(diff.get("new_content_hash").is_none(), "{diff}");
}

#[test]
fn the_lines_around_a_hunk_come_back_when_the_reader_opens_the_gap() {
    // What the diff never printed, read off the file itself. The numbers are
    // the page's job: it has the hunks and works out what each line is called
    // on both sides.
    let s = Serving::new();

    let opened = s.json("/api/lines?path=src/a.rs&from=40&to=43");

    assert_eq!(
        opened["lines"].as_array().unwrap(),
        &vec!["line 40", "line 41", "line 42", "line 43"]
    );
}

#[test]
fn opening_past_the_end_of_the_file_stops_at_the_end() {
    // The last gap is asked for in twenty-line steps like any other, and the
    // file ends where it ends. Trimmed rather than refused: the reader asked
    // to see what is there.
    let s = Serving::new();

    let opened = s.json("/api/lines?path=src/a.rs&from=58&to=78");

    let lines = opened["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[2], "line 60");
}

#[test]
fn a_path_outside_the_review_cannot_be_read_a_line_at_a_time_either() {
    // The same door as the diff route, which is the one that matters: reading
    // arbitrary lines of arbitrary files is the worse of the two holes.
    let s = Serving::new();

    let (status, body) = s.probe("GET", "/api/lines?path=../../etc/passwd&from=1&to=20", None);

    assert_eq!(status, 400);
    assert!(body.contains("passwd"), "{body}");
}

#[test]
fn a_path_outside_the_review_is_refused_rather_than_served() {
    // The pane is driven by the path in the query; without this a crafted
    // request would read any file in the repository.
    let s = Serving::new();

    let (status, body) = s.probe("GET", "/api/file?path=../../etc/passwd", None);

    assert_eq!(status, 400);
    assert!(body.contains("passwd"), "{body}");
}

// ---- what the reviewer leaves behind ------------------------------------

#[test]
fn marking_a_file_read_survives_a_reload() {
    let s = Serving::new();
    assert_eq!(s.json("/api/review")["viewedFiles"], 0);

    let (status, body) = s.probe("POST", "/api/viewed", Some(&s.file_mark("src/a.rs", true)));
    assert_eq!(status, 200);

    let review = s.json("/api/review");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        review,
        "the write confirms the same progress as reopening the page"
    );
    assert_eq!(review["viewedFiles"], 1);
    assert_eq!(review["blocks"][0]["files"][0]["viewed"], true);
}

#[test]
fn marking_a_file_read_is_written_to_the_git_dir() {
    // It has to outlive the process, or every restart would start the review
    // over.
    let s = Serving::new();
    s.probe("POST", "/api/viewed", Some(&s.file_mark("src/a.rs", true)));

    let state = s.repo.path().join(".git/farol/feature-x/state.json");
    let raw = std::fs::read_to_string(&state)
        .unwrap_or_else(|e| panic!("{} should exist: {e}", state.display()));

    assert!(raw.contains("src/a.rs"), "{raw}");
}

#[test]
fn a_stale_file_check_cannot_mark_or_unmark_the_replacement_blob() {
    let s = Serving::new();
    let old_mark = s.file_mark("src/a.rs", true);
    let old_unmark = s.file_mark("src/a.rs", false);
    let unchanged_neighbor = s.file_mark("src/b.rs", true);
    s.repo.write("src/a.rs", "Unseen replacement\n");
    s.repo.commit("replace file contents");
    s.repo.derive();

    assert_eq!(s.probe("POST", "/api/viewed", Some(&old_mark)).0, 409);
    assert_eq!(s.json("/api/review")["viewedFiles"], 0);
    assert_eq!(
        s.probe("POST", "/api/viewed", Some(&s.file_mark("src/a.rs", true)))
            .0,
        200
    );
    assert_eq!(s.probe("POST", "/api/viewed", Some(&old_unmark)).0, 409);
    assert_eq!(s.json("/api/review")["viewedFiles"], 1);
    assert_eq!(
        s.probe("POST", "/api/viewed", Some(&unchanged_neighbor)).0,
        200,
        "an unrelated commit does not invalidate the content the reviewer actually read"
    );
}

#[test]
fn an_old_summary_check_requires_the_displayed_answer_and_block_contents() {
    let s = Serving::new();
    let write = |text| {
        s.repo.write_lens("summary", &["--block", "wiring"], text);
    };
    let mark = || {
        let lens = &s.json("/api/review")["blocks"][1]["lenses"][0];
        serde_json::json!({"lens": lens["id"], "target": lens["target"], "contentVersion": lens["contentVersion"], "seen": true}).to_string()
    };
    write("First answer.");
    let first = mark();
    write("Rewritten on the same commit.");
    let second = mark();
    assert_eq!(s.probe("POST", "/api/lenses/seen", Some(&first)).0, 409);
    assert_eq!(
        s.json("/api/review")["blocks"][1]["lenses"][0]["seen"],
        false
    );
    s.repo.write("src/b.rs", &numbered(30));
    s.repo.commit("change a covered file");
    s.repo.derive();
    assert_eq!(s.probe("POST", "/api/lenses/seen", Some(&second)).0, 409);
    assert_eq!(s.json("/api/review")["viewedFiles"], 0);
    s.repo.keep_lens("summary", &["--block", "wiring"]);
    let (status, confirmed) = s.probe("POST", "/api/lenses/seen", Some(&mark()));
    assert_eq!(status, 200);
    assert_eq!(
        serde_json::from_str::<Value>(&confirmed).unwrap()["blocks"][1]["lenses"][0]["seen"],
        true
    );
}

#[test]
fn a_tick_can_be_taken_back() {
    let s = Serving::new();
    s.probe("POST", "/api/viewed", Some(&s.file_mark("src/a.rs", true)));

    s.probe("POST", "/api/viewed", Some(&s.file_mark("src/a.rs", false)));

    assert_eq!(s.json("/api/review")["viewedFiles"], 0);
}

#[test]
fn marking_a_path_outside_the_review_is_refused() {
    let s = Serving::new();

    let (status, _) = s.probe(
        "POST",
        "/api/viewed",
        Some(r#"{"path":"elsewhere.rs","viewed":true,"contentVersion":"obsolete"}"#),
    );

    assert_eq!(status, 409);
    assert_eq!(s.json("/api/review")["viewedFiles"], 0);
}

// ---- what the reviewer writes back --------------------------------------

#[test]
fn a_thread_on_a_lens_or_a_block_is_written_from_the_page_and_read_under_it() {
    let s = Serving::new();

    let (status, body) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"lens":"overview","target":{"kind":"pr"},"body":"This misses the cache."}"#),
    );
    assert_eq!(status, 200, "{body}");
    let (status, body) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"block":"core","body":"Why is this its own block?"}"#),
    );
    assert_eq!(status, 200, "{body}");

    let all = s.json("/api/comments");
    assert_eq!(
        all["lenses"]["pr:overview"][0]["body"],
        "This misses the cache."
    );
    assert_eq!(all["lenses"]["pr:overview"][0]["about"]["kind"], "lens");
    assert_eq!(
        all["blocks"]["core"][0]["about"]["slug"], "core",
        "a thread on a block's description comes back under the block"
    );

    let (status, body) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"block":"Not A Slug","body":"?"}"#),
    );
    assert_eq!(
        status, 400,
        "an id farol would not write is refused at the edge: {body}"
    );
}

#[test]
fn a_comment_written_from_the_page_can_be_read_and_closed() {
    // The whole life of a comment over the wire, in one go: each step is only
    // worth anything if the one before it stuck.
    let s = Serving::new();
    assert_eq!(s.comment_count(), 0);

    let (status, body) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/a.rs","from":10,"to":12,"body":"Why this order?"}"#),
    );
    assert_eq!(status, 200, "{body}");
    let id = serde_json::from_str::<Value>(&body).unwrap()["id"]
        .as_str()
        .expect("the new comment comes back with the id to address it by")
        .to_string();

    let all = s.comments_on("src/a.rs");
    assert_eq!(all[0]["about"]["path"], "src/a.rs");
    assert_eq!(all[0]["about"]["from"], 10);
    assert_eq!(all[0]["about"]["to"], 12);
    assert_eq!(all[0]["body"], "Why this order?");

    // Closing is answering, and an answered question is not kept: what comes
    // back is the list of what is still waiting.
    let (status, _) = s.probe("DELETE", &format!("/api/comments/{id}"), None);
    assert_eq!(status, 204);
    assert_eq!(s.comment_count(), 0);
}

#[test]
fn a_comment_is_written_to_the_git_dir_as_markdown() {
    // The file is the point: it outlives the server, and it is meant to be
    // opened in an editor.
    let s = Serving::new();
    s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/a.rs","from":10,"to":12,"body":"Why this order?"}"#),
    );

    let dir = s.repo.path().join(".git/farol/feature-x/comments");
    let written = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{} should exist: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect::<Vec<_>>();

    assert_eq!(written.len(), 1);
    assert_eq!(written[0].extension().unwrap(), "md");
    let raw = std::fs::read_to_string(&written[0]).unwrap();
    assert!(raw.contains("path: src/a.rs"), "{raw}");
    assert!(raw.contains("side: new"), "{raw}");
    assert!(raw.contains("lines: 10-12"), "{raw}");
    assert!(
        !raw.contains("resolved"),
        "there is no answered state to store: {raw}"
    );
    assert!(raw.contains("Why this order?"), "{raw}");
}

#[test]
fn a_comment_the_review_cannot_hold_is_refused() {
    // Both ways of asking for a line that is not there: a file outside the
    // window, and a span past the end of one inside it. Either would render
    // nowhere.
    let s = Serving::new();

    let (outside, _) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"elsewhere.rs","from":1,"to":1,"body":"Why?"}"#),
    );
    let (past_end, _) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/a.rs","from":9000,"to":9001,"body":"Why?"}"#),
    );

    assert_eq!(outside, 400);
    assert_eq!(past_end, 400);
    assert_eq!(s.comment_count(), 0);
}

#[test]
fn a_comment_file_edited_into_nonsense_is_reported_to_the_page() {
    // The reviewer opens the markdown, breaks the header, and the comment stops
    // rendering. Without this the page shows nothing and says nothing, which
    // reads as though they never wrote it.
    let s = Serving::new();
    s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/a.rs","from":10,"to":12,"body":"Why this order?"}"#),
    );
    let dir = s.repo.path().join(".git/farol/feature-x/comments");
    let file = std::fs::read_dir(&dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::write(&file, "somebody deleted the header\n").unwrap();

    let answer = s.json("/api/comments");

    assert!(answer["files"].as_object().unwrap().is_empty());
    let unreadable = answer["unreadable"].as_array().unwrap();
    assert_eq!(unreadable.len(), 1);
    // Named the way the review is read. The header is gone here, so all that
    // is left to know it by is what the reviewer wrote.
    assert_eq!(unreadable[0]["excerpt"], "somebody deleted the header");
    assert!(
        unreadable[0]["why"]
            .as_str()
            .unwrap()
            .contains("header is gone"),
        "{unreadable:?}"
    );
    // And the file to open, from the root of the worktree rather than the disk.
    assert_eq!(
        unreadable[0]["file"].as_str().unwrap(),
        format!(
            ".git/farol/feature-x/comments/{}",
            file.file_name().unwrap().to_str().unwrap()
        )
    );
}

#[test]
fn a_comment_on_a_removed_line_survives_the_page_being_reloaded() {
    // The whole of the old side over the wire: written on a file the branch
    // deleted, kept with the side it was read on, and read back the way a
    // reload reads it. Nothing else in the review has a line 2 to confuse it
    // with, and the file has no new side at all.
    let s = Serving::over(with_a_deletion(), &["--no-watch"]);

    let (status, body) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/gone.rs","side":"old","from":2,"to":4,"body":"Where did this go?"}"#),
    );
    assert_eq!(status, 200, "{body}");

    let all = s.comments_on("src/gone.rs");
    assert_eq!(all[0]["about"]["path"], "src/gone.rs");
    assert_eq!(all[0]["about"]["side"], "old");
    assert_eq!(all[0]["about"]["from"], 2);
    assert_eq!(all[0]["about"]["to"], 4);

    // And on disk, which is what outlives the server.
    let dir = s.repo.path().join(".git/farol/feature-x/comments");
    let file = std::fs::read_dir(&dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let raw = std::fs::read_to_string(file).unwrap();
    assert!(raw.contains("side: old"), "{raw}");
    assert!(raw.contains("lines: 2-4"), "{raw}");
}

#[test]
fn a_file_that_is_gone_has_no_new_side_to_comment_on() {
    // The other half of the same rule. Its new side reaches nowhere, and a
    // comment there is one GitHub would refuse after the reviewer wrote it.
    let s = Serving::over(with_a_deletion(), &["--no-watch"]);

    let (status, _) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/gone.rs","side":"new","from":2,"to":2,"body":"Why?"}"#),
    );

    assert_eq!(status, 400);
}

#[test]
fn the_same_numbers_on_the_two_sides_are_two_different_comments() {
    // Line 5 of `src/keep.rs` was rewritten, so it exists on both sides. Read
    // back by number alone the two questions would be one.
    let s = Serving::over(with_a_deletion(), &["--no-watch"]);
    for side in ["old", "new"] {
        let (status, body) = s.probe(
            "POST",
            "/api/comments",
            Some(&format!(
                r#"{{"path":"src/keep.rs","side":"{side}","from":5,"to":5,"body":"about the {side} line 5"}}"#
            )),
        );
        assert_eq!(status, 200, "{body}");
    }

    let all = s.comments_on("src/keep.rs");
    assert_eq!(all.len(), 2);
    for one in &all {
        assert_eq!(one["about"]["from"], 5);
        assert_eq!(
            one["body"],
            format!(
                "about the {} line 5",
                one["about"]["side"].as_str().unwrap()
            ),
            "each kept the side it was written on"
        );
    }
}

#[test]
fn a_side_the_review_has_never_heard_of_is_refused() {
    let s = Serving::new();

    let (status, _) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/a.rs","side":"sideways","from":10,"to":10,"body":"Why?"}"#),
    );

    assert!(status >= 400, "{status}");
    assert_eq!(s.comment_count(), 0);
}

#[test]
fn closing_a_comment_that_is_not_there_is_refused_rather_than_ignored() {
    let s = Serving::new();

    let (status, _) = s.probe("DELETE", "/api/comments/nope", None);

    assert_eq!(status, 400);
}

// ---- sending the review -------------------------------------------------

#[test]
fn the_local_server_never_takes_a_credential() {
    // The token comes from gh at each call. A route that took one would be a
    // way to plant a credential from a page.
    let s = Serving::new();
    for (method, path, body) in [
        (
            "PUT",
            "/api/token",
            r#"{"host":"github.com","token":"fixture-only"}"#,
        ),
        ("POST", "/api/publish", r#"{"verdict":"comment"}"#),
    ] {
        let (status, _) = s.probe_headers(method, path, Some(body), &[]);
        assert_eq!(status, 404, "{path} must not exist");
    }
}

#[test]
fn a_repository_with_no_remote_has_no_pull_request_and_is_a_self_review() {
    let s = Serving::new();

    let github = s.json("/api/github");

    assert_eq!(github["connection"], "no-remote");
    assert_eq!(github["mode"]["mode"], "self");
    assert_eq!(github["pending"], serde_json::json!({}));
}

#[test]
fn the_mode_chosen_on_the_page_is_the_mode_the_review_is_in() {
    let s = Serving::new();

    let (status, body) = s.probe("PUT", "/api/mode", Some(r#"{"mode":"peer"}"#));

    assert_eq!(status, 200, "{body}");
    let github = s.json("/api/github");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap(),
        github["mode"]
    );
    assert_eq!(github["mode"]["mode"], "peer");
    assert_eq!(github["mode"]["reason"], "chosen by you");
    let (status, _) = s.probe("PUT", "/api/mode", Some(r#"{"mode":"sideways"}"#));
    assert!(status >= 400, "a mode that does not exist is refused");
}

#[test]
fn a_pending_comment_needs_a_pull_request_to_live_on() {
    let s = Serving::new();
    let id = write_comment(&s);

    let (status, body) = s.probe(
        "POST",
        &format!("/api/comments/{id}/pending"),
        Some(r#"{"body":"Rename it."}"#),
    );

    assert_eq!(status, 400);
    assert!(body.contains("no remote"), "{body}");
    let (status, body) = s.probe(
        "POST",
        "/api/github/review",
        Some(r#"{"verdict":"comment"}"#),
    );
    assert_eq!(status, 400);
    assert!(body.contains("no remote"), "{body}");
}

#[test]
fn writing_a_map_reaches_the_open_page_without_it_asking() {
    // The reviewer is reading; the skill rewrites the map next door. The page
    // has to find out, or it shows a review that no longer exists.
    let s = Serving::with(&[]);

    let watching = Command::new("curl")
        .args(["-sN", "--max-time", "8", &s.url("/api/watch")])
        .stdout(Stdio::piped())
        .spawn()
        .expect("curl should start");

    std::thread::sleep(Duration::from_millis(500));
    // With a file in it, because a block holding nothing in the comparison is
    // not rendered and this test is about the nudge, not about that rule. The
    // file is moved from the block that had it: a file belongs to one block.
    s.repo.ok(&["file", "remove", "wiring", "src/b.rs"]);
    s.repo.ok(&[
        "block",
        "add",
        "later",
        "--title",
        "Later",
        "--context",
        "written while reading",
        "src/b.rs",
    ]);

    let out = watching.wait_with_output().expect("curl should finish");
    let body = String::from_utf8_lossy(&out.stdout);

    assert!(body.contains("event: map"), "{body}");
    // The data line is what makes it an event at all. A message with an empty
    // data buffer is dropped by the browser instead of dispatched, so without
    // this the nudge arrives on the wire, satisfies curl, and never reaches the
    // page — which is exactly how this went unnoticed.
    assert!(body.contains("data: map"), "{body}");
    assert!(
        s.get("/api/review").contains("written while reading"),
        "the event must lead to fresh data"
    );
}

// ---- the frontend ---------------------------------------------------------

#[test]
fn the_page_itself_is_served_from_the_binary() {
    let s = Serving::new();

    let out = Command::new("curl")
        .args(["-s", "-D", "-", "-o", "/dev/stderr", &s.url("/")])
        .output()
        .expect("curl runs");
    let headers = String::from_utf8_lossy(&out.stdout);

    if headers.contains("404") {
        // `web/dist` is empty in a fresh checkout; the message has to say so.
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("just build"),
            "an unbuilt frontend has to say what to run"
        );
    } else {
        assert!(headers.contains("text/html"), "{headers}");
    }
}

#[test]
fn an_address_the_page_routes_itself_is_answered_as_the_page() {
    // `/settings/lenses` came back typed by its path, and the browser saved
    // the page as a file instead of opening Settings.
    let s = Serving::new();

    let out = Command::new("curl")
        .args([
            "-s",
            "-D",
            "-",
            "-o",
            "/dev/null",
            &s.url("/settings/lenses"),
        ])
        .output()
        .expect("curl runs");
    let headers = String::from_utf8_lossy(&out.stdout);

    if !headers.contains("404") {
        assert!(headers.contains("text/html"), "{headers}");
    }
}

// ---- refusing to start ----------------------------------------------------

#[test]
fn a_running_review_follows_commits_and_then_the_new_map() {
    let s = Serving::new();
    let original = s.json("/api/review");
    s.probe("POST", "/api/viewed", Some(&s.file_mark("src/a.rs", true)));
    s.repo.write("src/a.rs", "new content\n");
    s.repo.write("src/later.rs", "new file\n");
    s.repo.git(&["add", "src/a.rs", "src/later.rs"]);
    s.repo
        .git(&["commit", "-qm", "change the review", "--no-gpg-sign"]);
    let head = String::from_utf8(s.repo.git(&["rev-parse", "HEAD"]).stdout).unwrap();

    let behind = s.json("/api/review");
    assert_eq!(behind["generatedAt"], original["generatedAt"]);
    assert_eq!(
        behind["commitsBehind"], 1,
        "distance must use the current ref"
    );
    assert!(
        behind["unmapped"]
            .as_array()
            .unwrap()
            .contains(&Value::from("src/later.rs"))
    );
    assert_eq!(behind["blocks"][0]["files"][0]["viewed"], false);
    assert!(s.get("/api/file?path=src/a.rs").contains("new content"));
    assert!(
        s.get("/api/lines?path=src/a.rs&from=1&to=1")
            .contains("new content")
    );

    s.repo.derive();
    s.repo.ok(&[
        "block",
        "update",
        "core",
        "--context",
        "written for the new commit",
    ]);
    let current = s.json("/api/review");
    assert_eq!(current["generatedAt"], head.trim());
    assert_eq!(current["commitsBehind"], 0);
    assert_eq!(
        current["blocks"][0]["context"],
        "written for the new commit"
    );

    s.repo.git(&["rm", "src/a.rs"]);
    s.repo
        .git(&["commit", "-qm", "remove the old file", "--no-gpg-sign"]);
    s.repo.derive();
    assert!(!s.get("/api/review").contains("src/a.rs"));
    assert_eq!(s.probe("GET", "/api/file?path=src/a.rs", None).0, 400);
}

#[test]
fn explicit_arguments_update_the_same_process_and_port() {
    let s = Serving::new();
    let pid = s.json("/health")["pid"].clone();
    let head = String::from_utf8(s.repo.git(&["rev-parse", "HEAD"]).stdout).unwrap();
    let base = String::from_utf8(s.repo.git(&["rev-parse", "main"]).stdout).unwrap();
    s.repo.git(&["branch", "comparison", base.trim()]);

    for args in [
        vec![
            "open",
            "comparison",
            "HEAD",
            "--direct",
            "--foreground",
            "--initial-port",
            "0",
            "--no-browser",
        ],
        vec!["open", "main", head.trim(), "--no-browser"],
        vec!["open", "--no-browser", "--no-watch"],
    ] {
        let said = s.repo.ok(&args);
        assert!(said.contains(&s.url("")), "{said}");
        assert_eq!(s.json("/health")["pid"], pid);
        assert_eq!(s.repo.ok(&["reviews"]).lines().count(), 1);
        if args.contains(&"comparison") {
            assert_eq!(s.json("/api/sessions")[0]["base"], "comparison");
            assert_eq!(s.json("/api/review")["base"], "comparison");
        }
    }
    assert_eq!(
        s.json("/api/review")["base"],
        "main",
        "omitted options restore CLI defaults"
    );
    let before = s.json("/api/review");
    let error = s.repo.fails(&["open", "missing-ref", "--no-browser"]);
    assert!(error.contains("missing-ref"), "{error}");
    assert_eq!(
        s.json("/api/review"),
        before,
        "a refused scope must not replace the valid one"
    );
    assert_eq!(s.repo.ok(&["reviews"]).lines().count(), 1);
}

#[test]
fn changing_branches_reuses_the_worktree_and_reads_its_own_store() {
    let s = Serving::new();
    s.repo.git(&["switch", "-qc", "feature/other"]);
    s.repo.derive();
    s.repo.core_block(&["src/a.rs"]);
    s.repo
        .ok(&["block", "update", "core", "--context", "the other branch"]);

    let current = s.json("/api/review");
    assert_eq!(current["branch"], "feature/other");
    assert_eq!(current["blocks"][0]["context"], "the other branch");
    let pid = s.json("/health")["pid"].clone();
    assert!(s.repo.ok(&["open", "--no-browser"]).contains(&s.url("")));
    assert_eq!(s.json("/health")["pid"], pid);
    assert!(s.repo.ok(&["reviews"]).contains("feature/other"));
}

#[test]
fn a_symbolic_head_follows_changes_but_an_explicit_commit_stays_selected() {
    let s = Serving::new();
    let original = s.json("/api/review")["generatedAt"]
        .as_str()
        .unwrap()
        .to_string();
    s.repo.ok(&["open", "main", &original, "--no-browser"]);
    s.repo
        .git(&["commit", "--allow-empty", "-qm", "advance", "--no-gpg-sign"]);
    s.repo.derive();
    assert_eq!(s.json("/api/review")["generatedAt"], original);
    s.repo.ok(&["open", "main", "HEAD", "--no-browser"]);
    assert_ne!(s.json("/api/review")["generatedAt"], original);
}

#[test]
fn a_direct_comparison_uses_the_updated_window() {
    let s = Serving::new();
    s.repo.ok(&["open", "--no-browser"]);
    s.repo.write("src/a.rs", "uncommitted edit\n");
    assert!(
        !s.get("/api/file?path=src/a.rs")
            .contains("uncommitted edit"),
        "only commits are reviewed: work on disk stays out of the diff"
    );
    s.repo.ok(&["open", "HEAD", "--direct", "--no-browser"]);
    assert_eq!(
        s.probe("GET", "/api/file?path=src/a.rs", None).0,
        400,
        "HEAD compared with itself has no changed files"
    );
    s.repo.ok(&["open", "main", "--no-browser"]);
    assert_eq!(s.probe("GET", "/api/file?path=src/a.rs", None).0, 200);
}

#[test]
fn reaching_a_worktree_through_a_symlink_reuses_its_canonical_identity() {
    let s = Serving::new();
    let alias_dir = tempfile::tempdir().unwrap();
    let alias = alias_dir.path().join("review");
    std::os::unix::fs::symlink(s.repo.path(), &alias).unwrap();
    let result = s.repo.farol_in(&alias, &["open", "main", "--no-browser"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains(&s.url("")));
    assert_eq!(s.repo.ok(&["reviews"]).lines().count(), 1);
}

#[test]
fn removing_the_first_checkout_leaves_the_other_repository_readable() {
    let first = mapped();
    let second = mapped();
    let mut child = first
        .command(&[
            "open",
            "--initial-port",
            "0",
            "--foreground",
            "--no-browser",
        ])
        .env("FAROL_STATE_DIR", second.state_dir())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let port = port_from(child.stdout.take().unwrap());
    let first_id = first_review(port)["id"].as_str().unwrap().to_string();
    let server = Serving {
        repo: second,
        child,
        port,
        id: first_id.clone(),
    };
    server
        .repo
        .ok(&["open", "--no-browser", "--name", "second"]);
    drop(first);
    let rows = server.json("/api/sessions");
    let first = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == first_id)
        .unwrap();
    assert_eq!(first["available"], false);
    let second = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["alias"] == "second")
        .unwrap();
    assert_eq!(
        server.json(&format!(
            "/api/sessions/{}/review",
            second["id"].as_str().unwrap()
        ))["branch"],
        "feature/x"
    );
}

#[test]
fn linked_worktrees_share_a_port_but_have_independent_reviews() {
    let s = Serving::new();
    let linked = tempfile::tempdir().unwrap();
    s.repo.git(&[
        "worktree",
        "add",
        "-qb",
        "feature/linked",
        linked.path().to_str().unwrap(),
    ]);
    let derive = s.repo.farol_in(linked.path(), &["map", "derive"]);
    assert!(derive.status.success());
    let start = s
        .repo
        .farol_in(linked.path(), &["open", "--no-browser", "--no-watch"]);
    assert!(
        start.status.success(),
        "{}",
        String::from_utf8_lossy(&start.stderr)
    );
    let port = String::from_utf8_lossy(&start.stdout)
        .lines()
        .find_map(port_in)
        .unwrap();
    assert_eq!(port, s.port);
    let list = s.json("/api/sessions");
    let other = list
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] != s.id)
        .unwrap();
    let other_id = other["id"].as_str().unwrap();
    let label = format!(
        "{}/{}",
        other["repo"].as_str().unwrap(),
        other["alias"].as_str().unwrap()
    );
    let uri = format!("/api/sessions/{other_id}");
    assert_eq!(s.json(&format!("{uri}/review"))["branch"], "feature/linked");
    assert_eq!(
        s.probe("POST", "/api/viewed", Some(&s.file_mark("src/a.rs", true)))
            .0,
        200
    );
    assert_eq!(s.json(&format!("{uri}/review"))["viewedFiles"], 0);
    let thread = write_comment(&s);
    assert!(!s.get(&format!("{uri}/comments")).contains(&thread));
    assert_eq!(
        s.probe("PUT", &format!("{uri}/mode"), Some(r#"{"mode":"peer"}"#))
            .0,
        200
    );
    assert_eq!(s.json("/api/github")["mode"]["mode"], "self");
    let inbox = Inbox::new();
    let opened = s
        .repo
        .command(&["open", "--no-browser"])
        .current_dir(linked.path())
        .envs(inbox.env())
        .output()
        .unwrap();
    assert!(opened.status.success());
    assert_eq!(s.json(&format!("{uri}/comments"))["agent"], "Claude Code");
    assert_eq!(s.json("/api/comments")["agent"], Value::Null);
    let (status, linked_thread) = s.probe(
        "POST",
        &format!("{uri}/comments"),
        Some(r#"{"path":"src/a.rs","from":1,"to":1,"body":"Linked worktree only"}"#),
    );
    assert_eq!(status, 200, "{linked_thread}");
    let comment: Value = serde_json::from_str(&linked_thread).unwrap();
    let send = format!("{uri}/comments/{}/send", comment["id"].as_str().unwrap());
    assert_eq!(s.probe("POST", &send, None).0, 200);
    assert!(
        inbox.next()[1]["message"]["content"]
            .as_str()
            .unwrap()
            .contains("Linked worktree only")
    );
    let renamed = s.repo.farol_in(
        linked.path(),
        &["open", "--name", "renamed", "--no-browser"],
    );
    assert!(renamed.status.success());
    assert_eq!(s.json(&format!("{uri}/review"))["branch"], "feature/linked");
    let stable = format!(
        "/r/{}/w/{}",
        other["repo"].as_str().unwrap(),
        other["key"].as_str().unwrap()
    );
    assert_eq!(s.probe("GET", &stable, None).0, 307);
    assert!(
        s.repo
            .fails(&["open", "--name", "renamed", "--no-browser"])
            .contains("already open")
    );
    drop(linked);
    assert_eq!(
        s.json("/api/sessions")
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == other_id)
            .unwrap()["available"],
        false
    );
    let repo = label.split('/').next().unwrap();
    s.repo.ok(&["reviews", "close", &format!("{repo}/renamed")]);
    assert_eq!(s.probe("GET", &format!("{uri}/review"), None).0, 404);
    assert_eq!(s.json("/api/review")["viewedFiles"], 1);
}

#[test]
fn fetching_pushing_and_packing_refs_do_not_announce_a_branch_change() {
    let s = Serving::with(&[]);
    let remote = tempfile::tempdir().unwrap();
    s.repo
        .git(&["init", "--bare", "-q", remote.path().to_str().unwrap()]);
    s.repo
        .git(&["remote", "add", "origin", remote.path().to_str().unwrap()]);
    let watching = Command::new("curl")
        .args(["-sN", "--max-time", "4", &s.url("/api/watch")])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    s.repo.git(&["push", "origin", "HEAD:refs/heads/review"]);
    s.repo.git(&["fetch", "origin"]);
    s.repo.git(&["branch", "unrelated"]);
    s.repo.git(&["tag", "v1"]);
    s.repo.git(&["pack-refs", "--all", "--prune"]);
    s.repo.ok(&[
        "block",
        "add",
        "watch-probe",
        "--title",
        "Watch probe",
        "--context",
        "Prove notifications are active",
    ]);
    let output = watching.wait_with_output().unwrap();
    let events = String::from_utf8_lossy(&output.stdout);
    assert!(
        events.contains("event: map"),
        "the watcher must be active for its silence to prove anything: {events}"
    );
    assert!(
        !events.contains("event: head"),
        "bookkeeping must not ask the reader to refresh: {events}"
    );
}

#[test]
fn shared_ref_changes_reach_a_linked_worktree_and_its_next_read() {
    let repo = mapped();
    let linked = tempfile::tempdir().unwrap();
    repo.git(&[
        "worktree",
        "add",
        "-qb",
        "feature/linked",
        linked.path().to_str().unwrap(),
    ]);
    assert!(
        repo.farol_in(linked.path(), &["map", "derive"])
            .status
            .success()
    );
    let mut child = repo
        .command(&[
            "open",
            "--foreground",
            "--no-browser",
            "--initial-port",
            "0",
        ])
        .current_dir(linked.path())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let port = port_from(child.stdout.take().unwrap());
    let s = Serving {
        repo,
        child,
        port,
        id: first_review(port)["id"].as_str().unwrap().into(),
    };
    s.get("/api/review");
    let watching = Command::new("curl")
        .args(["-sN", "--max-time", "5", &s.url("/api/watch")])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));

    let commit = s.repo.git(&[
        "commit-tree",
        "HEAD^{tree}",
        "-p",
        "HEAD",
        "-m",
        "advance shared ref",
    ]);
    let head = String::from_utf8(commit.stdout).unwrap();
    // Updating the shared ref externally leaves the worktree's private HEAD
    // and HEAD reflog untouched, so only watching common refs can see it.
    s.repo
        .git(&["update-ref", "refs/heads/feature/linked", head.trim()]);
    assert_eq!(s.json("/api/review")["commitsBehind"], 1);
    assert!(
        s.repo
            .farol_in(linked.path(), &["map", "derive"])
            .status
            .success()
    );
    assert_eq!(s.json("/api/review")["generatedAt"], head.trim());

    let output = watching.wait_with_output().unwrap();
    let events = String::from_utf8_lossy(&output.stdout);
    assert!(events.contains("event: head"), "{events}");
    assert!(events.contains("event: map"), "{events}");
}

#[test]
fn serve_will_not_start_without_a_map() {
    // Falling back to a plain diff viewer would make farol a worse version of
    // tools that already do that well.
    let repo = Repo::new();
    repo.feature();

    let out = repo.farol(&["open", "--initial-port", "0", "--no-browser", "--no-watch"]);

    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("feature/x"), "{err}");
}

#[test]
fn two_reviews_can_be_open_at_once() {
    // One per worktree is the ordinary case, so the second must find its own
    // port rather than colliding with the first.
    let first = Serving::new();
    let second = Serving::new();

    assert_ne!(first.port, second.port);
    assert!(first.get("/api/review").contains("feature/x"));
    assert!(second.get("/api/review").contains("feature/x"));
}

#[test]
fn serve_refuses_a_port_that_is_already_taken() {
    // Two farols on one port is an ordinary mistake; the message has to say
    // which port so the reviewer can pick another.
    let repo = Repo::new();
    repo.feature();
    repo.derive();
    repo.core_block(&["src/a.rs"]);

    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port();

    let out = repo.farol(&[
        "open",
        "--initial-port",
        &port.to_string(),
        "--no-browser",
        "--no-watch",
    ]);

    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(&port.to_string()), "{err}");
}

// ---- servers, and the terminal you get back -----------------------------

/// A review started the way a reviewer starts one: the command returns, and the
/// server stays.
struct Detached {
    repo: Repo,
    port: u16,
}

impl Detached {
    fn new() -> Self {
        let repo = mapped();
        let port = Self::start(&repo);
        Detached { repo, port }
    }

    /// Start one and read back the port it announced.
    fn start(repo: &Repo) -> u16 {
        let out = repo.farol(&["open", "--no-browser", "--no-watch", "--initial-port", "0"]);
        assert!(
            out.status.success(),
            "serve should have returned:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        said.lines()
            .find_map(port_in)
            .unwrap_or_else(|| panic!("serve should say where it landed:\n{said}"))
    }

    fn label(&self) -> String {
        let row = first_review(self.port);
        format!(
            "{}/{}",
            row["repo"].as_str().unwrap(),
            row["alias"].as_str().unwrap()
        )
    }

    fn answering(&self, port: u16) -> bool {
        Command::new("curl")
            .args(["-sf", &format!("http://127.0.0.1:{port}/api/sessions")])
            .output()
            .is_ok_and(|o| o.status.success())
    }

    /// The process behind a port, read out of the registry.
    ///
    /// Whether a *port* is free proves nothing here: these tests run alongside
    /// each other and the next server to start takes whatever was let go. The
    /// claim worth making is about the process that was asked to stop.
    fn pid_on(&self, port: u16) -> u32 {
        let file = self.repo.state_dir().join(format!("servers/{port}.json"));
        let raw = std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("{} should be registered: {e}", file.display()));
        serde_json::from_str::<Value>(&raw).unwrap()["pid"]
            .as_u64()
            .expect("an entry carries the pid") as u32
    }
}

/// Whether a process is still there, asked the way `stop` asks.
fn gone(pid: u32) -> bool {
    (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        !running(pid)
    })
}

fn running(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .output()
        .is_ok_and(|o| o.status.success())
}

impl Drop for Detached {
    fn drop(&mut self) {
        // Nothing else will: the process is not this test's child any more,
        // which is the whole point of it.
        if let Ok(raw) = std::fs::read(
            self.repo
                .state_dir()
                .join(format!("servers/{}.json", self.port)),
        ) && let Ok(entry) = serde_json::from_slice::<Value>(&raw)
            && let Some(pid) = entry["pid"].as_u64()
        {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .output();
        }
    }
}

#[test]
fn serve_hands_the_terminal_back_and_leaves_the_review_open() {
    let d = Detached::new();

    assert!(
        d.answering(d.port),
        "the server should still be serving after the command that started it returned"
    );
}

#[test]
fn a_server_that_is_running_can_be_found_from_anywhere() {
    // The point of the registry: you are in another directory, or another
    // terminal, and you want to know what is open.
    let d = Detached::new();

    let list = d.repo.ok(&["reviews"]);

    assert!(list.contains(&d.port.to_string()), "{list}");
    assert!(list.contains("feature/x → main"), "{list}");
    assert!(
        list.contains(&d.repo.path().to_string_lossy().to_string()),
        "{list}"
    );
}

#[test]
fn asking_for_the_same_review_twice_hands_back_the_one_already_open() {
    // Otherwise every `farol open` leaves another server behind, and the
    // reviewer ends up with a row of tabs showing the same thing.
    let d = Detached::new();

    let again = Detached::start(&d.repo);

    assert_eq!(again, d.port);
}

#[test]
fn a_page_watching_for_changes_does_not_keep_the_server_alive() {
    // Graceful shutdown waits for every connection in flight, and the change
    // stream is a connection that never ends on its own. Without the stream
    // listening for the signal, a single open page made `stop` time out, and
    // the process stayed on its port for good — invisible to the CLI, because
    // a server that has stopped accepting no longer answers `/health`.
    let d = Detached::new();
    let pid = d.pid_on(d.port);

    let mut watching = Command::new("curl")
        .args([
            "-sN",
            "--max-time",
            "30",
            &format!("http://127.0.0.1:{}/api/sessions/watch", d.port),
        ])
        .stdout(Stdio::null())
        .spawn()
        .expect("curl should start");
    // Long enough for the request to have been accepted and the handler to be
    // sitting on the channel.
    std::thread::sleep(Duration::from_millis(500));

    let out = d.repo.ok(&["reviews", "close", &d.label()]);

    assert!(out.contains("Closed"), "{out}");
    assert!(
        gone(pid),
        "the server should have stopped with a page watching"
    );
    let _ = watching.kill();
    let _ = watching.wait();
}

#[test]
fn stopping_a_server_ends_it_and_takes_it_off_the_list() {
    let d = Detached::new();
    let pid = d.pid_on(d.port);

    d.repo.ok(&["reviews", "close", &d.label()]);

    assert!(gone(pid), "the server should have been stopped");
    assert!(d.repo.ok(&["reviews"]).contains("No open reviews"));
}

#[test]
fn the_page_can_stop_its_own_server_and_it_takes_itself_off_the_list() {
    let d = Detached::new();
    let pid = d.pid_on(d.port);

    let status = Command::new("curl")
        .args([
            "-s",
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            "-X",
            "DELETE",
            &format!(
                "http://127.0.0.1:{}/api/sessions/{}",
                d.port,
                first_review(d.port)["id"].as_str().unwrap()
            ),
        ])
        .output()
        .expect("curl runs");
    assert_eq!(
        String::from_utf8_lossy(&status.stdout),
        "204",
        "the page hears that it worked before the server goes"
    );

    let gone = (0..50).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        !running(pid)
    });
    assert!(gone, "the server should have stopped");
    assert!(d.repo.ok(&["reviews"]).contains("No open reviews"));
}

#[test]
fn closing_a_review_requires_its_qualified_name() {
    let repo = mapped();
    assert!(
        repo.fails(&["reviews", "close", "missing/project"])
            .contains("missing/project")
    );
    assert!(!repo.farol(&["reviews", "close"]).status.success());
}

#[test]
fn nothing_running_is_an_answer_rather_than_silence() {
    let repo = mapped();

    assert!(repo.ok(&["reviews"]).contains("No open reviews."));
}

#[test]
fn a_server_stopped_from_outside_takes_itself_off_the_list() {
    // Not through `farol openrs stop`: a Ctrl-C, or a kill from a script.
    // Going out on its own is what graceful shutdown buys, and the difference
    // shows here — the file is gone the moment the process is, rather than
    // waiting for the next reader to sweep it up.
    let d = Detached::new();
    let pid = d.pid_on(d.port);
    let entry = d.repo.state_dir().join(format!("servers/{}.json", d.port));

    Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .expect("kill runs");

    let deadline = Instant::now() + Duration::from_secs(5);
    while running(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }

    assert!(gone(pid), "it should have stopped");
    assert!(
        !entry.exists(),
        "it should have taken its own entry out on the way"
    );
}

#[test]
fn a_server_that_stopped_answering_stops_being_listed() {
    // Alive is not the same as serving. A server can stop listening without
    // ending — freezing it is the cheapest way to arrange that — and until the
    // list asks the port, it goes on reporting a review nobody can open.
    let d = Detached::new();
    let pid = d.pid_on(d.port);
    assert!(d.repo.ok(&["reviews"]).contains(&d.port.to_string()));

    Command::new("kill")
        .args(["-STOP", &pid.to_string()])
        .status()
        .expect("kill runs");

    let list = d.repo.ok(&["reviews"]);

    assert!(
        running(pid),
        "it is still a process, it just does not answer"
    );
    assert!(!list.contains(&d.port.to_string()), "{list}");

    // And it is still reachable, because the entry was left where `stop` looks:
    // a list that hides a server must not also strand it.
    Command::new("kill")
        .args(["-CONT", &pid.to_string()])
        .status()
        .expect("kill runs");
    d.repo.ok(&["reviews", "close", &d.label()]);
    assert!(gone(pid));
}

#[test]
fn the_health_route_says_which_server_is_answering() {
    // What the list compares against. Without the process id, a port taken by
    // somebody else's review would pass for yours.
    let d = Detached::new();

    let answered = Command::new("curl")
        .args(["-sf", &format!("http://127.0.0.1:{}/health", d.port)])
        .output()
        .expect("curl runs");
    let health: Value =
        serde_json::from_slice(&answered.stdout).expect("health should answer json");

    assert_eq!(health["port"], d.port);
    assert_eq!(health["pid"], d.pid_on(d.port));
    assert_eq!(first_review(d.port)["branch"], "feature/x");
}

#[test]
fn a_section_save_reports_each_refusal_and_returns_the_last_successful_state() {
    let s = Serving::new();
    let (status, body) = s.probe(
        "PUT",
        "/api/config/instructions",
        Some(
            r#"[
        {"key":"send_instruction","value":"First"},
        {"key":"unknown","value":"Invalid key"},
        {"key":"pending_instruction","value":12},
        {"key":"pull_request_instruction","value":"Last"}
    ]"#,
        ),
    );
    assert_eq!(status, 200);
    let batch: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(batch["errors"].as_object().unwrap().len(), 2);
    assert!(batch["errors"]["unknown"].is_string());
    assert!(batch["errors"]["pending_instruction"].is_string());
    assert_eq!(batch["resource"], s.json("/api/config"));
    let fields = batch["resource"]["settings"].as_array().unwrap();
    assert!(
        fields
            .iter()
            .any(|row| row["key"] == "send_instruction" && row["value"] == "First")
    );
    assert!(
        fields
            .iter()
            .any(|row| row["key"] == "pull_request_instruction" && row["value"] == "Last")
    );
}

#[test]
fn browser_and_cli_share_preferences_without_restarting_the_server() {
    let s = Serving::new();
    let response = s.json("/api/config");
    let fields = response["settings"].as_array().unwrap();
    assert_eq!(fields.len(), 3 + usize::from(cfg!(target_os = "macos")));
    let instruction = &fields[fields.len() - 3];
    assert_eq!(instruction["key"], "send_instruction");
    assert_eq!(fields[fields.len() - 2]["key"], "pending_instruction");
    assert_eq!(fields.last().unwrap()["key"], "pull_request_instruction");
    assert_eq!(instruction["type"], "text");
    assert_eq!(instruction["value"], instruction["default"]);
    if cfg!(target_os = "macos") {
        assert_eq!(fields[0]["key"], "open_browser");
        assert_eq!(fields[0]["type"], "boolean");
        assert_eq!(fields[0]["title"], "Open browser automatically");
        assert_eq!(fields[0]["description"], Value::Null);
        assert_eq!(fields[0]["default"], true);
        assert_eq!(fields[0]["value"], true);
    }
    let listed: Value = serde_json::from_str(&s.repo.ok(&["config", "list"])).unwrap();
    assert_eq!(listed, response, "CLI and browser read the same catalog");
    s.repo.ok(&["config", "set", "open-browser", "false"]);
    if cfg!(target_os = "macos") {
        assert_eq!(s.json("/api/config")["settings"][0]["value"], false);
    }

    let (status, _) = s.probe(
        "PUT",
        "/api/config",
        Some(r#"{"key":"open_browser","value":true}"#),
    );
    assert_eq!(status, 200);
    let config: Value = serde_json::from_str(&s.repo.ok(&["config", "show"])).unwrap();
    assert_eq!(config["open_browser"], true);

    let (status, _) = s.probe(
        "PUT",
        "/api/config",
        Some(r#"{"key":"open_browser","value":"false"}"#),
    );
    assert_eq!(
        status, 400,
        "a string on a switch is the setting's to refuse"
    );
    let (status, _) = s.probe(
        "PUT",
        "/api/config",
        Some(r#"{"key":"unknown","value":false}"#),
    );
    assert_eq!(status, 400);
    let config: Value = serde_json::from_str(&s.repo.ok(&["config", "show"])).unwrap();
    assert_eq!(
        config["open_browser"], true,
        "invalid writes leave stored values alone"
    );

    let (status, body) = s.probe(
        "PUT",
        "/api/config",
        Some(r#"{"key":"send_instruction","value":"Only answer."}"#),
    );
    assert_eq!(status, 200, "{body}");
    let config: Value = serde_json::from_str(&s.repo.ok(&["config", "show"])).unwrap();
    assert_eq!(config["send_instruction"], "Only answer.");

    let (status, body) = s.probe("DELETE", "/api/config/send-instruction", None);
    assert_eq!(status, 200, "{body}");
    let after: Value = serde_json::from_str(&body).unwrap();
    let instruction = after["settings"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        instruction["value"], instruction["default"],
        "the reset answers with the configuration as it now stands"
    );
}

/// A session's inbox, standing in for Claude Code's: a socket that keeps the
/// one connection it is sent, whole.
struct Inbox {
    _dir: tempfile::TempDir,
    path: std::path::PathBuf,
    received: std::sync::mpsc::Receiver<String>,
}

impl Inbox {
    fn new() -> Self {
        use std::io::Read;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (tx, received) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut all = String::new();
                if stream.and_then(|mut s| s.read_to_string(&mut all)).is_ok() {
                    let _ = tx.send(all);
                }
            }
        });
        Self {
            _dir: dir,
            path,
            received,
        }
    }

    fn env(&self) -> Vec<(&'static str, String)> {
        vec![
            (
                "CLAUDE_CODE_MESSAGING_SOCKET",
                self.path.display().to_string(),
            ),
            ("CLAUDE_CODE_MESSAGING_TOKEN", "test-token".to_string()),
        ]
    }

    /// What the session was told, one message per connection.
    fn next(&self) -> Vec<Value> {
        let all = self
            .received
            .recv_timeout(Duration::from_secs(10))
            .expect("the session should have been sent something");
        all.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }
}

fn write_comment(s: &Serving) -> String {
    let (status, body) = s.probe(
        "POST",
        "/api/comments",
        Some(r#"{"path":"src/a.rs","from":10,"to":12,"body":"Why this order?"}"#),
    );
    assert_eq!(status, 200, "{body}");
    serde_json::from_str::<Value>(&body).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn the_shared_server_advances_the_review_queue_without_bypassing_the_active_session() {
    let inbox = Inbox::new();
    let env = inbox.env();
    let s = Serving::from_session(
        &env.iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect::<Vec<_>>(),
    );
    let first = write_comment(&s);
    let next = write_comment(&s);
    for (id, stage) in [(&first, "sent"), (&next, "queued")] {
        let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);
        assert_eq!(status, 200);
        let snapshot: Value = serde_json::from_str(&body).unwrap();
        let threads = snapshot["files"]["src/a.rs"].as_array().unwrap();
        let thread = threads.iter().find(|thread| &thread["id"] == id).unwrap();
        assert_eq!(thread["waiting"]["stage"], stage);
        if stage == "queued" {
            assert_eq!(thread["waiting"]["position"], 1);
        }
    }
    assert!(
        inbox.next()[1]["message"]["content"]
            .as_str()
            .unwrap()
            .contains(&first)
    );
    {
        let id = &first;
        let answered = s
            .repo
            .command(&["thread", "reply", id, "--text", "Done"])
            .envs(inbox.env())
            .output()
            .unwrap();
        assert!(
            answered.status.success(),
            "{}",
            String::from_utf8_lossy(&answered.stderr)
        );
    }
    // With the fixture's watcher disabled, reopening supplies the comments
    // notification after both replies have reached disk.
    s.repo.ok(&["open", "--no-browser", "--no-watch"]);
    assert!(
        inbox.next()[1]["message"]["content"]
            .as_str()
            .unwrap()
            .contains(&next)
    );
}

#[test]
fn a_sent_comment_arrives_on_the_socket_of_the_session_that_served() {
    let inbox = Inbox::new();
    let env = inbox.env();
    let s = Serving::from_session(
        &env.iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect::<Vec<_>>(),
    );
    assert_eq!(s.json("/api/comments")["agent"], "Claude Code");
    let id = write_comment(&s);

    let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);

    assert_eq!(status, 200, "{body}");
    let lines = inbox.next();
    assert_eq!(
        lines[0],
        serde_json::json!({"type": "auth", "token": "test-token"})
    );
    let content = lines[1]["message"]["content"].as_str().unwrap();
    assert!(
        content.starts_with(&format!(
            "A reviewer left a comment on this branch in farol (thread {id}):"
        )),
        "{content}"
    );
    assert!(
        content.contains("src/a.rs:10-12\n\nWhy this order?"),
        "{content}"
    );
    assert!(
        content.contains(&format!("farol thread ack {id}")),
        "{content}"
    );
    assert!(
        content.contains(&format!("farol thread reply {id}")),
        "{content}"
    );
    assert!(
        content.contains("change the code and say what you changed.\n\n"),
        "{content}"
    );
    assert!(
        content.ends_with("You may change the code to address the thread."),
        "with no pull request to tell, it is a self review: {content}"
    );
}

#[test]
fn generating_a_comment_never_sends_it_to_the_original_session() {
    let (server, inbox) = acp_review("2");
    let id = write_comment(&server);
    for body in ["{}", r#"{"recipient":{"kind":"origin"}}"#] {
        let (status, reason) =
            server.probe("POST", &format!("/api/comments/{id}/generate"), Some(body));
        assert_eq!(status, 400, "{reason}");
        assert!(reason.contains("provider"), "{reason}");
    }
    assert!(inbox.received.try_recv().is_err());
}

#[test]
fn a_send_carries_the_instruction_saved_from_the_cli_without_a_restart() {
    let inbox = Inbox::new();
    let env = inbox.env();
    let s = Serving::from_session(
        &env.iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect::<Vec<_>>(),
    );
    let id = write_comment(&s);
    s.repo
        .ok(&["config", "set", "send-instruction", "Only answer."]);

    let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);

    assert_eq!(status, 200, "{body}");
    let content = inbox.next()[1]["message"]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        content.contains("reads it.\n\nOnly answer.\n\n"),
        "{content}"
    );
}

#[test]
fn without_a_session_there_is_no_one_to_send_to() {
    let s = Serving::new();
    assert_eq!(s.json("/api/comments")["agent"], Value::Null);
    let id = write_comment(&s);

    let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);

    assert_eq!(status, 400);
    assert!(body.contains("no agent session"), "{body}");
}

#[test]
fn connect_only_attaches_an_agent_to_the_open_worktree() {
    let s = Serving::new();
    let inbox = Inbox::new();
    assert!(s.repo.fails(&["connect"]).contains("inside"));
    let before = s.json("/api/sessions");
    let linked = s
        .repo
        .command(&["connect"])
        .envs(inbox.env())
        .output()
        .unwrap();
    assert!(
        linked.status.success(),
        "{}",
        String::from_utf8_lossy(&linked.stderr)
    );
    assert_eq!(before, s.json("/api/sessions"));
    assert_eq!(s.json("/api/comments")["agent"], "Claude Code");
    let other = Repo::new();
    let absent = other
        .command(&["connect"])
        .env("FAROL_STATE_DIR", s.repo.state_dir())
        .envs(inbox.env())
        .output()
        .unwrap();
    assert!(!absent.status.success());
    assert_eq!(before, s.json("/api/sessions"));
}

#[test]
fn a_second_serve_from_another_session_redirects_where_comments_go() {
    let s = Serving::new();
    let inbox = Inbox::new();
    let mut again = s.repo.command(&["open", "--no-browser"]);
    for (name, value) in inbox.env() {
        again.env(name, value);
    }
    let out = again.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("/r/"));

    assert_eq!(s.json("/api/comments")["agent"], "Claude Code");
    let id = write_comment(&s);
    let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);
    assert_eq!(status, 200, "{body}");
    assert_eq!(inbox.next()[0]["type"], "auth");

    // A plain terminal knows no session, which is not the same as there being
    // none: the one already known stays.
    let plain = s.repo.ok(&["open", "--no-browser"]);
    assert!(plain.contains("/r/"));
    assert_eq!(s.json("/api/comments")["agent"], "Claude Code");
}

#[test]
fn a_session_that_is_gone_answers_with_what_to_do() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("gone.sock").display().to_string();
    let s = Serving::from_session(&[
        ("CLAUDE_CODE_MESSAGING_SOCKET", gone.as_str()),
        ("CLAUDE_CODE_MESSAGING_TOKEN", "test-token"),
    ]);
    let view = s.json("/api/comments");
    assert!(view["agent"].is_null());
    assert!(
        view["recipients"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["recipient"]["kind"] != "origin")
    );
    let id = write_comment(&s);

    let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);

    assert_eq!(status, 400);
    assert!(body.contains("no longer listening"), "{body}");
    assert!(body.contains("farol connect"), "{body}");
}

#[test]
fn the_agent_acknowledges_and_answers_from_its_shell_and_the_page_reads_the_conversation() {
    let inbox = Inbox::new();
    let env = inbox.env();
    let s = Serving::from_session(
        &env.iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect::<Vec<_>>(),
    );
    let id = write_comment(&s);
    let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);
    assert_eq!(status, 200, "{body}");
    inbox.next();
    assert_eq!(s.comments_on("src/a.rs")[0]["waiting"]["stage"], "sent");

    // What the agent runs, from the shell its harness gave it.
    let agent = |args: &[&str]| {
        let mut command = s.repo.command(args);
        for (name, value) in &env {
            command.env(name, value);
        }
        let out = command.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    agent(&["thread", "ack", &id]);
    assert_eq!(s.comments_on("src/a.rs")[0]["waiting"]["stage"], "working");
    assert_eq!(s.comments_on("src/a.rs")[0]["waiting"]["on"], "Claude Code");

    agent(&[
        "thread",
        "reply",
        &id,
        "--text",
        "Because the legacy format comes first.",
    ]);
    let comment = &s.comments_on("src/a.rs")[0];
    assert_eq!(
        comment["waiting"],
        Value::Null,
        "an answer settles what was owed"
    );
    assert_eq!(comment["replies"][0]["from"], "agent");
    assert_eq!(comment["replies"][0]["name"], "Claude Code");
    assert_eq!(
        comment["replies"][0]["body"],
        "Because the legacy format comes first."
    );
    assert_eq!(comment["body"], "Why this order?");

    let (status, body) = s.probe(
        "POST",
        &format!("/api/comments/{id}/replies"),
        Some(r#"{"body":"And the new one?"}"#),
    );
    assert_eq!(status, 200, "{body}");
    let (status, body) = s.probe("POST", &format!("/api/comments/{id}/send"), None);
    assert_eq!(status, 200, "{body}");
    let follow_up = inbox.next()[1]["message"]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        follow_up.contains(
            "Claude Code: Because the legacy format comes first.\n\nReviewer: And the new one?"
        ),
        "a follow-up carries the conversation: {follow_up}"
    );

    let listed = s.repo.ok(&["thread", "list"]);
    assert!(
        listed.contains("And the new one?"),
        "the agent reads the replies too: {listed}"
    );
}

#[test]
fn a_lens_written_from_the_cli_reaches_the_review_and_goes_outdated_when_its_file_changes() {
    let s = Serving::new();
    s.repo
        .write_lens("overview", &[], "It fixes `src/a.rs:10-12`.");
    s.repo
        .write_lens("tests", &["--file", "src/a.rs"], "- retries once");
    let past_the_end = s
        .repo
        .farol(&["lens", "write", "overview", "--text", "`src/a.rs:500`"]);
    assert!(
        !past_the_end.status.success(),
        "a citation past the end of the file is refused"
    );

    let review = s.json("/api/review");
    assert_eq!(review["lenses"][0]["id"], "overview");
    assert_eq!(review["lenses"][0]["state"], "written");
    assert!(review["lenses"][0]["references"].is_array());
    let a = &review["blocks"][0]["files"][0];
    assert_eq!(a["path"], "src/a.rs");
    assert_eq!(a["lenses"][0]["title"], "Tests");
    assert_eq!(a["folded"], true, "full files are optional");
    assert_eq!(
        review["blocks"][1]["files"][0]["folded"], true,
        "code starts folded unless focus or a lens asks for it: the reader's time comes first"
    );

    s.repo.write("src/a.rs", &numbered(61));
    s.repo.commit("one more line");
    s.repo.derive();
    let review = s.json("/api/review");
    assert_eq!(review["lenses"][0]["state"], "outdated");
    assert_eq!(
        review["blocks"][0]["files"][0]["lenses"][0]["state"], "outdated",
        "an outdated file lens is still drawn, so it still stands in for the code"
    );
    let derived = s.repo.derive();
    assert!(
        derived.contains("lenses to review"),
        "updating the map says there are lenses to review: {derived}"
    );
    let pending = s.repo.ok(&["lens", "pending"]);
    assert!(
        pending.contains("outdated: if it still holds, farol lens keep overview"),
        "{pending}"
    );
    s.repo.keep_lens("overview", &[]);
    let review = s.json("/api/review");
    assert_eq!(
        review["lenses"][0]["state"], "written",
        "a kept lens is in date again"
    );
    assert_eq!(review["lenses"][0]["text"], "It fixes `src/a.rs:10-12`.");
    let (status, body) = s.probe(
        "POST",
        "/api/lenses/seen",
        Some(&serde_json::json!({"lens":"overview","target":{"kind":"pr"},"seen":true, "contentVersion": review["lenses"][0]["contentVersion"]}).to_string()),
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["lenses"][0]["seen"],
        true
    );
    s.repo.write_lens("overview", &[], "Rewritten.");
    assert_eq!(
        s.json("/api/review")["lenses"][0]["seen"],
        false,
        "a lens the session rewrote asks to be read again"
    );
}

#[test]
fn a_changed_file_reopens_its_summary_and_leaves_its_neighbor_read() {
    let s = Serving::new();
    s.repo
        .write_lens("summary", &["--block", "wiring"], "How it fits together.");
    let tick = || {
        let (status, body) = s.probe(
            "POST",
            "/api/lenses/seen",
            Some(&serde_json::json!({"lens":"summary","target":{"kind":"block","slug":"wiring"},"seen":true, "contentVersion": s.json("/api/review")["blocks"][1]["lenses"][0]["contentVersion"]}).to_string()),
        );
        assert_eq!(status, 200, "{body}");
    };
    let assert_read = |expected: bool| {
        let review = s.json("/api/review");
        let wiring = &review["blocks"][1];
        assert_eq!(wiring["lenses"][0]["seen"], expected);
        assert_eq!(wiring["files"][0]["path"], "src/b.rs");
        assert_eq!(wiring["files"][0]["viewed"], expected);
        assert_eq!(
            wiring["files"][1]["viewed"], true,
            "the lockfile did not change"
        );

        let missing = if expected {
            serde_json::json!([])
        } else {
            serde_json::json!(["summary"])
        };
        assert_eq!(wiring["files"][0]["missingBlockLenses"], missing);
        assert_eq!(
            wiring["files"][1]["missingBlockLenses"],
            serde_json::json!([]),
            "the unchanged blob still counts even when the lens itself reopens"
        );
        assert_eq!(wiring["files"][1]["directlyViewed"], false);

        let status = s.repo.farol(&["github", "status"]);
        let report = String::from_utf8(status.stdout).unwrap();
        let listed = |path: &str| report.lines().any(|line| line.trim() == path);
        assert_eq!(listed("src/b.rs"), expected, "{report}");
        assert!(listed("Cargo.lock"), "{report}");
    };

    tick();
    assert_read(true);
    s.repo.write("src/b.rs", &numbered(21));
    s.repo.commit("change one covered file");
    s.repo.derive();
    assert_read(false);
    s.repo.keep_lens("summary", &["--block", "wiring"]);
    assert_read(false);
    tick();
    assert_read(true);

    s.repo.write("src/b.rs", &numbered(22));
    s.repo.commit("change it again");
    s.repo.derive();
    s.repo.keep_lens("summary", &["--block", "wiring"]);
    tick();
    assert_read(true);
}

#[test]
fn the_lens_catalog_is_edited_from_settings_and_the_cli_reads_the_same_one() {
    let s = Serving::new();
    let (status, body) = s.probe(
        "POST",
        "/api/lenses",
        Some(r#"{"title":"Migrations","group":"file","prompt":"What each migration does."}"#),
    );
    assert_eq!(status, 200, "{body}");
    let (status, _) = s.probe("PUT", "/api/lenses/overview", Some(r#"{"enabled":false}"#));
    assert_eq!(status, 200);

    let listed = s.repo.ok(&["lens", "list"]);
    assert!(listed.contains("[on ] migrations"), "{listed}");
    assert!(listed.contains("[off] overview"), "{listed}");
    let lenses = s.json("/api/lenses");
    assert_eq!(lenses["lenses"][0]["id"], "overview");
    assert_eq!(lenses["lenses"][0]["enabled"], false);
}

#[test]
fn resumed_sessions_return_their_final_answer_without_cli_instructions() {
    for version in ["1", "2"] {
        let (server, inbox) = acp_review(version);
        let thread = write_comment(&server);
        let path = format!("/api/comments/{thread}/send");
        assert_eq!(server.probe("POST", &path, None).0, 200);
        let result = settled_answer(&server);
        assert_eq!(result["replies"].as_array().unwrap().len(), 1);
        assert_eq!(result["replies"][0]["body"], "Answer.");
        assert_eq!(result["replies"][0]["name"], "Claude Code");
        assert!(inbox.received.try_recv().is_err());
    }
}

#[test]
fn a_direct_turn_shows_work_in_progress_without_a_shell_acknowledgement() {
    let (server, _inbox) = acp_review("working");
    let thread = write_comment(&server);
    let (status, _) = server.probe("POST", &format!("/api/comments/{thread}/send"), None);
    let stage = server.comments_on("src/a.rs")[0]["waiting"]["stage"].clone();
    server.repo.write("finish-turn", "done");
    assert_eq!(status, 200);
    assert_eq!(stage, "working");
    assert_eq!(settled_answer(&server)["replies"][0]["body"], "Answer.");
}

#[test]
fn an_unanswered_acp_turn_explains_the_outcome_and_releases_the_thread() {
    for (scenario, notice) in [
        ("lost", "could not confirm"),
        ("empty", "without a written answer"),
    ] {
        let (server, inbox) = acp_review(scenario);
        let thread = write_comment(&server);
        assert_eq!(
            server
                .probe("POST", &format!("/api/comments/{thread}/send"), None)
                .0,
            200
        );
        let result = settled_answer(&server);
        assert!(result["replies"].as_array().unwrap().is_empty());
        assert!(result["answerNotice"].as_str().unwrap().contains(notice));
        assert!(inbox.received.try_recv().is_err());
    }
}

#[test]
fn a_refused_resume_uses_the_native_inbox_with_reply_instructions() {
    let (server, inbox) = acp_review("refused");
    let thread = write_comment(&server);
    assert_eq!(
        server
            .probe("POST", &format!("/api/comments/{thread}/send"), None)
            .0,
        200
    );
    assert!(
        inbox.next()[1]["message"]["content"]
            .as_str()
            .unwrap()
            .contains("farol thread reply")
    );
}

#[test]
fn drafting_a_pull_request_requires_an_independent_provider() {
    let (server, inbox) = acp_review("draft");
    for body in [None, Some(r#"{"recipient":{"kind":"origin"}}"#)] {
        let (status, reason) = server.probe("POST", "/api/github/pull/draft", body);
        assert_eq!(status, 400, "{reason}");
        assert!(reason.contains("provider"), "{reason}");
    }
    assert!(inbox.received.try_recv().is_err());
}

fn settled_answer(server: &Serving) -> Value {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let comment = server.comments_on("src/a.rs").remove(0);
        if comment["waiting"].is_null() {
            return comment;
        }
        assert!(Instant::now() < deadline, "thread never settled: {comment}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn acp_review(scenario: &str) -> (Serving, Inbox) {
    use std::os::unix::fs::PermissionsExt;
    let inbox = Inbox::new();
    let mut env = inbox.env();
    let bin = inbox.path.parent().unwrap();
    let adapter = bin.join("claude-agent-acp");
    std::fs::write(&adapter, include_str!("fixtures/answer-acp.sh")).unwrap();
    std::fs::set_permissions(&adapter, std::fs::Permissions::from_mode(0o755)).unwrap();
    env.push((
        "PATH",
        format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
    ));
    env.push(("FAROL_TEST_ACP", scenario.into()));
    env.push(("CLAUDE_CODE_SESSION_ID", "original".into()));
    (
        Serving::from_session(
            &env.iter()
                .map(|(k, v)| (*k, v.as_str()))
                .collect::<Vec<_>>(),
        ),
        inbox,
    )
}

#[test]
fn provider_preferences_are_scoped_to_the_domain_and_the_selected_provider() {
    let repo = mapped();
    let dir = repo.path().join(".farol-config/farol/agents");
    std::fs::create_dir_all(&dir).unwrap();
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let program = fixtures.join("direct-provider.sh");
    let codex = fixtures.join("independent-codex.sh");
    std::fs::write(dir.join("providers.json"),serde_json::json!({
        "claude":{"label":"Claude Code","harness":"claude-code","executable":program,"env":{"FAROL_TEST_ACCOUNT":"personal"}},
        "offline":{"label":"Offline","harness":"claude-code","executable":program},
        "codex":{"label":"Codex","harness":"codex","executable":codex},
        "work":{"label":"Work Claude","harness":"claude-code","executable":program,"env":{"FAROL_TEST_ACCOUNT":"private-value"}}
    }).to_string()).unwrap();
    let server = Serving::over(repo, &["--no-watch"]);
    assert_eq!(
        server.json("/api/config/agents/logins"),
        serde_json::json!({
            "work":"signed-in","claude":"signed-in","offline":"signed-out","codex":"signed-in"
        }),
        "only the login state leaves the CLI, scoped to each provider environment"
    );
    let page = server.json("/api/config/agents");
    assert_eq!(page["domains"].as_array().unwrap().len(), 3);
    let provider = page["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "work")
        .unwrap();
    assert_eq!(
        provider["catalog"]["models"][0]["efforts"],
        serde_json::json!(["low", "high"])
    );
    assert!(!page.to_string().contains("private-value"));
    let update =
        serde_json::json!([{"key":"providers:work","kind":"provider","executable":program}]);
    let (_, body) = server.probe("PUT", "/api/config/agents", Some(&update.to_string()));
    let saved: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(saved["errors"], serde_json::json!({}));
    assert!(!body.contains("private-value"));
    assert_eq!(
        server.json("/api/config/agents/logins")["work"],
        "signed-in",
        "editing the executable retains the provider environment"
    );
    let save = |key: &str, preferred: &str, providers: Value| {
        let change = serde_json::json!([{"kind":"domain","key":key,"settings":{"preferred":preferred,"providers":providers}}]);
        let (status, body) = server.probe("PUT", "/api/config/agents", Some(&change.to_string()));
        assert_eq!(status, 200, "{body}");
        serde_json::from_str::<Value>(&body).unwrap()
    };
    let ask = |effort: &str| {
        save(
            "ask",
            "work",
            serde_json::json!({"work":{"model":"fixture-model","effort":effort,"manual":false}}),
        )
    };
    assert!(ask("unavailable")["errors"]["ask"].is_string());
    assert_eq!(ask("high")["errors"], serde_json::json!({}));
    let view = server.json("/api/comments");
    let recipients = view["recipients"].as_array().unwrap();
    let alternative = recipients
        .iter()
        .find(|r| r["recipient"]["provider"] == "claude")
        .unwrap();
    assert_eq!(alternative["model"], "Fixture model");
    assert_eq!(alternative["effort"], "medium");
    assert_eq!(recipients[0]["recipient"]["provider"], "work");
    assert_eq!(recipients[0]["domain"], "ask");
    assert_eq!(recipients[0]["effort"], "high");
    let draft_option = recipients
        .iter()
        .find(|r| r["domain"] == "pull-request" && r["recipient"]["provider"] == "work")
        .unwrap();
    assert_eq!(draft_option["effort"], "medium");
    let thread = write_comment(&server);
    assert_eq!(
        server
            .probe("POST", &format!("/api/comments/{thread}/send"), None)
            .0,
        200
    );
    let comment = settled_answer(&server);
    assert_eq!(comment["replies"][0]["name"], "Work Claude");
    assert_eq!(comment["replies"][0]["body"], "A fresh answer.");
    assert_eq!(
        server
            .probe("POST", "/api/config/agents/providers/work/refresh", None)
            .0,
        200
    );
    let offline = serde_json::json!({"recipient":{"kind":"independent","provider":"offline"}});
    assert_eq!(
        server
            .probe(
                "POST",
                &format!("/api/comments/{thread}/send"),
                Some(&offline.to_string())
            )
            .0,
        400
    );
    let once =
        serde_json::json!({"recipient":{"kind":"independent","provider":"claude"}}).to_string();
    let send = format!("/api/comments/{thread}/send");
    assert_eq!(
        server
            .probe("POST", &send, Some(r#"{"recipient":{"kind":"origin"}}"#))
            .0,
        400
    );
    assert_eq!(server.probe("POST", &send, Some(&once)).0, 200);
    let changed = settled_answer(&server);
    assert_eq!(changed["replies"][1]["name"], "Claude Code");
    assert_eq!(changed["replies"][1]["body"], "One send only.");
    assert_eq!(
        server.json("/api/comments")["recipients"][0]["label"],
        "Work Claude"
    );
    let (status, error) = server.probe("POST", "/api/github/pull/draft", Some(&once));
    assert_eq!(status, 200, "{error}");
    assert_eq!(
        serde_json::from_str::<Value>(&error).unwrap()["title"],
        "One draft"
    );
    let (status, error) = server.probe(
        "POST",
        &format!("/api/comments/{thread}/generate"),
        Some(&once),
    );
    assert_eq!(status, 200, "{error}");
    let pending = settled_answer(&server);
    assert!(
        pending["answerNotice"]
            .as_str()
            .unwrap()
            .contains("pending comment"),
        "the captured comment reached the GitHub writer"
    );
    assert_eq!(
        save(
            "pull-request",
            "codex",
            serde_json::json!({"codex":{"model":"draft-model","effort":"low","manual":false}})
        )["errors"],
        serde_json::json!({})
    );
    let (status, body) = server.probe("POST", "/api/github/pull/draft", None);
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["title"],
        "Independent title"
    );
    let saved: Value = serde_json::from_slice(
        &std::fs::read(
            server
                .repo
                .path()
                .join(".git/farol/feature-x/pull-request/draft.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(saved["title"], "Independent title");
    assert_eq!(saved["body"], "Review before opening");
}

#[test]
fn authoring_preview_uses_drafts_without_saving_and_related_edits_share_one_catalog() {
    let s = Serving::new();
    let before = s.json("/api/authoring");
    let drafts = serde_json::json!([
        {"key":"new-lens","change":{"kind":"add-lens","title":"Data flow","prompt":"Connect the writes","group":"block","enabled":true,"highlights":[{"highlightId":"new-highlight","additionalPrompt":"Include the caller"}]}},
        {"key":"new-highlight","change":{"kind":"add-highlight","title":"Write path","prompt":"Find the changed write","collapsed":true}}
    ]);
    let (status, preview) = s.probe("POST", "/api/authoring/skill", Some(&drafts.to_string()));
    assert_eq!(status, 200, "{preview}");
    assert!(preview.contains("Include the caller"));
    assert_eq!(
        s.json("/api/authoring"),
        before,
        "preview must never persist a draft"
    );
    let (status, saved) = s.probe("PUT", "/api/authoring", Some(&drafts.to_string()));
    assert_eq!(status, 200, "{saved}");
    let saved: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["created"]["new-highlight"], "write-path");
    assert!(saved["errors"].as_object().unwrap().is_empty());
    assert!(
        s.repo
            .ok(&["skill", "render"])
            .contains("Connect the writes")
    );
}

#[test]
fn unchecking_historical_credit_needs_no_current_content_version() {
    let s = Serving::new();
    s.repo
        .write_lens("summary", &["--block", "wiring"], "The wiring.");
    let lens = s.json("/api/review")["blocks"][1]["lenses"][0].clone();
    let mark = serde_json::json!({"lens":"summary","target":lens["target"],"seen":true,"contentVersion":lens["contentVersion"]});
    assert_eq!(
        s.probe("POST", "/api/lenses/seen", Some(&mark.to_string()))
            .0,
        200
    );
    s.repo
        .write_lens("summary", &["--block", "wiring"], "Rewritten explanation.");
    s.repo.write("src/b.rs", &numbered(21));
    s.repo.commit("change the wiring");
    s.repo.derive();
    let stale = s.json("/api/review")["blocks"][1]["lenses"][0].clone();
    assert_eq!(stale["seen"], false);
    assert_eq!(stale["canRemoveSeenMark"], true);
    let unmark = serde_json::json!({"lens":"summary","target":lens["target"],"seen":false});
    let (status, body) = s.probe("POST", "/api/lenses/seen", Some(&unmark.to_string()));
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        s.json("/api/review")["blocks"][1]["files"][1]["viewed"],
        false
    );
}

#[test]
fn an_import_uses_the_author_definitions_and_replaces_the_complete_answer_set() {
    let s = Serving::new();
    let output = tempfile::tempdir().unwrap();
    let bundle = output.path().join("report.json");
    s.repo
        .write_lens("overview", &[], "The author explanation.");
    s.repo
        .ok(&["map", "export", "--out", bundle.to_str().unwrap()]);
    s.repo
        .write_lens("risk", &[], "This answer is not in the bundle.");
    s.repo.ok(&[
        "lens",
        "set",
        "overview",
        "--prompt",
        "The recipient prompt",
    ]);
    s.repo.ok(&["map", "import", bundle.to_str().unwrap()]);
    let shown: Value = serde_json::from_str(&s.repo.ok(&["lens", "show", "overview"])).unwrap();
    assert_ne!(shown["lens"]["prompt"], "The recipient prompt");
    assert_eq!(shown["answer"]["text"], "The author explanation.");
    let absent: Value = serde_json::from_str(&s.repo.ok(&["lens", "show", "risk"])).unwrap();
    assert!(
        absent["answer"].is_null(),
        "reimport must remove answers absent from the bundle"
    );
    assert!(
        s.repo
            .ok(&["lens", "list"])
            .contains("The recipient prompt")
    );
    assert_eq!(s.json("/api/review")["importedDefinitions"], true);
}

#[test]
fn changing_only_instructions_does_not_block_reading_the_existing_explanation() {
    let s = Serving::new();
    s.repo
        .write_lens("summary", &["--block", "wiring"], "The wiring explanation.");
    s.repo.ok(&[
        "lens",
        "set",
        "summary",
        "--prompt",
        "Explain only the boundary.",
    ]);
    let lens = s.json("/api/review")["blocks"][1]["lenses"][0].clone();
    assert_eq!(lens["state"], "outdated");
    assert_eq!(lens["changed"], 0);
    assert_eq!(lens["canMarkSeen"], true);
    let mark = serde_json::json!({"lens":"summary","target":lens["target"],"seen":true,"contentVersion":lens["contentVersion"]});
    let (status, body) = s.probe("POST", "/api/lenses/seen", Some(&mark.to_string()));
    assert_eq!(status, 200, "{body}");
    assert_eq!(s.json("/api/review")["blocks"][1]["viewedFiles"], 2);
}

#[test]
fn file_views_identify_valid_lens_contributions_even_after_the_words_are_rewritten() {
    let s = Serving::new();
    let input = |text: &str| {
        serde_json::json!({
            "text":text,
            "references":[{"id":"implementation","target":{"kind":"file","path":"src/a.rs"},"display":"link"}],
            "highlights":[],"representedPaths":["src/a.rs"]
        })
    };
    let write = |text| {
        let output = s.repo.submit_lens("overview", &[], input(text));
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    write("The [implementation](ref:implementation) handles the change.");
    let lens = s.json("/api/review")["lenses"][0].clone();
    let mark = serde_json::json!({"lens":"overview","target":lens["target"],"seen":true,"contentVersion":lens["contentVersion"]});
    let (status, body) = s.probe("POST", "/api/lenses/seen", Some(&mark.to_string()));
    assert_eq!(status, 200, "{body}");
    write("The [implementation](ref:implementation) now has a clearer explanation.");
    let review = s.json("/api/review");
    assert_eq!(review["lenses"][0]["seen"], false);
    assert_eq!(
        review["blocks"][0]["files"][0]["seenByLenses"],
        serde_json::json!(["pr:overview"]),
        "a rewritten answer can retain reading credit for unchanged code"
    );
    s.repo.write("src/a.rs", &numbered(61));
    s.repo.commit("change the represented file");
    s.repo.derive();
    let review = s.json("/api/review");
    assert_eq!(
        review["blocks"][0]["files"][0]["seenByLenses"],
        serde_json::json!([]),
        "the old contribution cannot preview credit for a new blob"
    );
    assert_eq!(review["blocks"][0]["files"][0]["viewed"], false);
}
