use super::Instance;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const FIXTURE_ENV: &str = "STARTUP_MANAGER_INSTANCE_FIXTURE";
const ID_ENV: &str = "STARTUP_MANAGER_INSTANCE_PROBE";

#[test]
#[ignore = "launches only as an isolated child of the multiprocess test"]
fn probe() {
    let dir = PathBuf::from(std::env::var_os(FIXTURE_ENV).expect("missing fixture"));
    let id = std::env::var(ID_ENV).expect("missing probe identity");
    let marker = |name| dir.join(format!("{id}-{name}"));
    while !dir.join("start").exists() {
        thread::sleep(Duration::from_millis(5));
    }
    let Some(instance) = Instance::acquire(&dir).unwrap() else {
        fs::write(marker("secondary"), []).unwrap();
        return;
    };
    let (wake, requests) = mpsc::channel();
    let _listener = instance.listen(move || wake.send(()).is_ok()).unwrap();
    fs::write(marker("primary"), []).unwrap();
    let mut pending = false;
    while !marker("stop").exists() {
        if requests.recv_timeout(Duration::from_millis(5)).is_ok() {
            pending = true;
            fs::write(marker("pending"), []).unwrap();
        }
        if pending && marker("ready").exists() {
            instance.acknowledge().unwrap();
            fs::write(marker("handled"), []).unwrap();
            pending = false;
        }
    }
}

struct Probe(Child);
impl Probe {
    fn start(dir: &Path, id: &str) -> Self {
        Self(
            Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "instance::tests::probe"])
                .env(FIXTURE_ENV, dir)
                .env(ID_ENV, id)
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        )
    }

    fn exit(&mut self) -> ExitStatus {
        let mut status = None;
        until(|| {
            status = self.0.try_wait().unwrap();
            status.is_some()
        });
        status.unwrap()
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}

#[track_caller]
fn until(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "instance probe did not make progress"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn concurrent_launches_forward_and_recover_after_shutdown() {
    let dir =
        std::env::temp_dir().join(format!("startup-manager-instance-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir).unwrap();
    let mark = |name: &str| fs::write(dir.join(name), []).unwrap();
    let present = |name: &str| dir.join(name).exists();
    let mut first = Probe::start(&dir, "first");
    let mut second = Probe::start(&dir, "second");
    mark("start");
    let (primary, secondary, owner, duplicate) = {
        until(|| present("first-primary") || present("second-primary"));
        if present("first-primary") {
            ("first", "second", &mut first, &mut second)
        } else {
            ("second", "first", &mut second, &mut first)
        }
    };
    until(|| dir.join(format!("{primary}-pending")).exists());
    assert!(duplicate.0.try_wait().unwrap().is_none());
    mark(format!("{primary}-ready").as_str());
    assert!(duplicate.exit().success());
    assert!(dir.join(format!("{secondary}-secondary")).exists());
    until(|| dir.join(format!("{primary}-handled")).exists());

    let mut active_relaunch = Probe::start(&dir, "active");
    assert!(active_relaunch.exit().success());
    assert!(present("active-secondary"));
    mark(format!("{primary}-stop").as_str());
    assert!(owner.exit().success());

    let mut closing = Probe::start(&dir, "closing");
    until(|| present("closing-primary"));
    let mut replacement = Probe::start(&dir, "replacement");
    until(|| present("closing-pending"));
    mark("closing-stop");
    assert!(closing.exit().success());
    until(|| present("replacement-primary"));

    let mut after_kill = Probe::start(&dir, "after-kill");
    until(|| present("replacement-pending"));
    replacement.0.kill().unwrap();
    assert!(!replacement.exit().success());
    until(|| present("after-kill-primary"));
    mark("after-kill-stop");
    assert!(after_kill.exit().success());

    fs::remove_dir_all(&dir).unwrap();
}
