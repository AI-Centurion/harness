use std::cell::RefCell;
use std::sync::Mutex;

use serde_json::{json, Value};

use super::super::api::{CallError, Request};
use super::super::tests::{file, temporary_home, with_google, DOC};
use super::*;

/// A project with one Google document, "Plan", in Drive.
struct Fixture {
    db: Db,
    home: PathBuf,
    project: String,
}

impl Fixture {
    fn new() -> Fixture {
        let c = db::open(":memory:").unwrap();
        create_table(&c).unwrap();
        let project = db::create_project(&c, "A").unwrap().id;
        Fixture { db: Mutex::new(c), home: temporary_home(), project }
    }

    /// Copies the document, which holds `content`; gives its copy.
    fn add(&self, content: &str) -> Copy {
        with_google(plan(content, "2027-01-01"), |g| assert!(copy_to_project(&self.db, &self.home, g, &self.project, "plan").unwrap()));
        self.copies().remove(0)
    }

    fn copies(&self) -> Vec<Copy> {
        with_db(&self.db, all).unwrap()
    }

    fn remove(&self, path: &Path) -> Result<bool, String> {
        with_db(&self.db, |c| remove_project_context(c, &self.home, &self.project, &path.to_string_lossy()))
    }
}

/// Google's answers while the document holds `content`, last changed at `modified_at`.
fn plan<'a>(content: &'a str, modified_at: &'a str) -> impl Fn(&str, &str) -> Value + 'a {
    move |_, url| {
        if url.contains("/export") {
            return json!(content);
        }
        let mut about = file("plan", "Plan", DOC);
        about["modifiedTime"] = json!(modified_at);
        about
    }
}

fn contents(copy: &Copy) -> String {
    std::fs::read_to_string(copy.path.join("Plan.md")).unwrap()
}

#[test]
fn a_document_is_added_to_the_projects_context_as_a_read_only_copy() {
    let f = Fixture::new();
    let copy = f.add("first");
    assert_eq!(contents(&copy), "\"first\"");
    let mode = std::fs::metadata(copy.path.join("Plan.md")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o444);
    let contexts = with_db(&f.db, |c| db::list_projects(c, false)).unwrap().remove(0).project_contexts;
    assert_eq!(contexts.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), [copy.path.to_string_lossy()]);
    assert_eq!(add(&f.db, &f.home, &f.project, "plan"), Ok(false));
}

#[test]
fn adding_needs_a_real_project_and_a_sign_in() {
    let f = Fixture::new();
    assert_eq!(add(&f.db, &f.home, "../other", "plan"), Err("No project with id ../other.".into()));
    assert!(add(&f.db, &f.home, &f.project, "plan").unwrap_err().starts_with("Google is not connected."));
}

#[test]
fn a_document_taken_off_the_project_is_deleted_and_any_other_folder_stays() {
    let f = Fixture::new();
    let copy = f.add("first");
    let folder = f.home.join("code");
    std::fs::create_dir_all(&folder).unwrap();
    with_db(&f.db, |c| db::add_project_context(c, &f.project, &folder.to_string_lossy())).unwrap();
    assert_eq!((f.remove(&copy.path), f.remove(&folder)), (Ok(true), Ok(true)));
    assert!(!copy.path.exists() && folder.exists());
    assert_eq!(f.remove(&folder), Ok(false));
}

#[test]
fn a_copy_is_written_again_only_when_the_document_changed() {
    let f = Fixture::new();
    f.add("first");
    let update_from = |content: &str, modified_at: &str| {
        let calls = with_google(plan(content, modified_at), |g| update(&f.db, &f.home, g, &f.copies()[0]).unwrap());
        (calls.len(), contents(&f.copies()[0]))
    };
    assert_eq!(update_from("second", "2027-01-01"), (1, "\"first\"".into()), "the document itself is not read");
    assert_eq!(update_from("second", "2027-01-02"), (2, "\"second\"".into()));
    assert_eq!(update_from("third", "2027-01-02"), (1, "\"second\"".into()));
}

#[test]
fn a_document_taken_off_the_project_while_it_is_updated_leaves_no_copy() {
    let f = Fixture::new();
    let copy = f.add("first");
    assert_eq!(f.remove(&copy.path), Ok(true));
    with_google(plan("second", "2027-01-02"), |g| update(&f.db, &f.home, g, &copy).unwrap());
    assert!(!copy.path.exists());
}

#[test]
fn the_earlier_copy_stays_when_the_document_cannot_be_read() {
    let f = Fixture::new();
    let copy = f.add("first");
    let asked = RefCell::new(0);
    let answers = plan("second", "2027-01-02");
    let send = |r: &Request| {
        *asked.borrow_mut() += 1;
        if r.url.contains("/export") { Err(CallError::Other("Could not reach Google.".into())) } else { Ok(answers(r.method, &r.url).to_string().into_bytes()) }
    };
    let error = update(&f.db, &f.home, &Google { token: "t".into(), send: &send }, &copy).unwrap_err();
    assert_eq!((error.as_str(), asked.into_inner()), ("\"Plan\" could not be copied. Could not reach Google.", 2));
    assert_eq!(contents(&copy), "\"first\"");
    assert_eq!(std::fs::read_dir(copy.path.parent().unwrap()).unwrap().count(), 1, "nothing half-written stays");
}
