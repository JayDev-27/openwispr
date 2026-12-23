//! Looks for a newer release on GitHub. Runs only when the user asks.
use crate::bar::{self, View};
use crate::native;

fn newer(tag: &str, now: &str) -> bool {
    let n = |s: &str| s.trim_start_matches('v').split(['.', '-']).map(|x| x.parse().unwrap_or(0)).take(3).collect::<Vec<u32>>();
    n(tag) > n(now)
}

pub fn check() {
    bar::show(View::Message("Checking for updates…".into()));
    let api = crate::REPO.replace("https://github.com/", "https://api.github.com/repos/") + "/releases/latest";
    let got = ureq::get(&api).header("User-Agent", "open-wispr").header("Accept", "application/vnd.github+json").call();
    let msg = match got.map(|mut r| r.body_mut().read_to_string()) {
        Ok(Ok(t)) => match serde_json::from_str::<serde_json::Value>(&t).ok().and_then(|v| v["tag_name"].as_str().map(str::to_string)) {
            Some(tag) if newer(&tag, env!("CARGO_PKG_VERSION")) => { native::open_url(&format!("{}/releases/latest", crate::REPO)); format!("Open Wispr {} is ready to download", tag.trim_start_matches('v')) }
            Some(_) => "You're on the latest version".into(),
            None => "Couldn't read the release list".into(),
        },
        Err(ureq::Error::StatusCode(404)) => "You're on the latest version".into(), // nothing published yet
        _ => "Couldn't reach GitHub".into(),
    };
    bar::show(View::Message(msg));
}

#[cfg(test)]
mod tests {
    #[test]
    fn compares_versions() {
        assert!(super::newer("v0.10.0", "0.9.9"));
        assert!(!super::newer("v0.1.0", "0.1.0"));
        assert!(!super::newer("0.0.9", "0.1.0"));
    }
}
