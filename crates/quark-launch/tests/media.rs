//! Live fake-camera test: a synthesized device plays our generated clip into a
//! real `<video>`, and the track label must not betray the fake device.
//!
//! Skipped unless `QUARK_TEST_BROWSER` points at a Chromium-family binary.

use std::time::Duration;

use quark_core::device::{DeviceKind, Os};
use quark_core::generate;
use quark_core::geo::Geo;
use quark_core::media::{write_test_y4m, MediaPolicy};
use quark_launch::{LaunchOptions, LaunchedBrowser};
use serde_json::Value;

// getUserMedia needs a secure context — a file:// page qualifies, a data: URL
// does not — so the page is written to disk and loaded over file://.
const PAGE_HTML: &str = "<!doctype html><html><body><video id=v autoplay playsinline muted></video>\
<script>window.__m={pending:true};(async()=>{try{\
const s=await navigator.mediaDevices.getUserMedia({video:true,audio:true});\
document.getElementById('v').srcObject=s;\
const vt=s.getVideoTracks()[0],at=s.getAudioTracks()[0];\
window.__m={pending:false,ok:true,videoLabel:vt&&vt.label,audioLabel:at&&at.label,\
videos:s.getVideoTracks().length,audios:s.getAudioTracks().length};}\
catch(e){window.__m={pending:false,ok:false,error:String(e)};}})();</script></body></html>";

#[test]
fn fake_camera_plays_and_label_is_not_fake() {
    let Ok(exe) = std::env::var("QUARK_TEST_BROWSER") else {
        eprintln!("skipping media test: set QUARK_TEST_BROWSER");
        return;
    };

    let clip = std::env::temp_dir().join(format!("quark-cam-{}.y4m", std::process::id()));
    write_test_y4m(&clip, 640, 480, 60, 30).unwrap();
    let page = std::env::temp_dir().join(format!("quark-cam-{}.html", std::process::id()));
    std::fs::write(&page, PAGE_HTML).unwrap();

    let mut profile = generate::profile("cam", Os::Windows, DeviceKind::Desktop, Geo::frankfurt(), 3);
    profile.media = MediaPolicy::fake().with_video(&clip);
    profile.start_url = Some(format!("file://{}", page.display()));

    let opts = LaunchOptions {
        executable: Some(exe.into()),
        headless: true,
        extra_args: vec!["--no-sandbox".into(), "--disable-gpu".into()],
        ..Default::default()
    };

    let mut b = LaunchedBrowser::launch(&profile, &opts).expect("launch");

    // Wait for getUserMedia to resolve.
    let mut m = Value::Null;
    for _ in 0..50 {
        if let Ok(v) = b.evaluate("window.__m || null") {
            if v.get("pending").and_then(Value::as_bool) == Some(false) {
                m = v;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    // The synthesized camera really plays our clip.
    let probe = b.probe_playback("video", 1500).expect("probe");
    b.kill();
    let _ = std::fs::remove_file(&clip);
    let _ = std::fs::remove_file(&page);

    eprintln!("getUserMedia: {m}");
    eprintln!("playback: {probe:?}");

    assert_eq!(m.get("ok").and_then(Value::as_bool), Some(true), "getUserMedia succeeded");
    assert!(m.get("videos").and_then(Value::as_u64).unwrap_or(0) >= 1, "a video track");
    assert!(probe.found && probe.video_width >= 1, "fake frames decoded ({})", probe.video_width);
    assert!(probe.is_playing(), "the <video> clock advanced (really playing)");

    // Neither track label may expose the fake device ("Fake ...") or leak the
    // backing file path.
    for key in ["videoLabel", "audioLabel"] {
        let label = m.get(key).and_then(Value::as_str).unwrap_or("");
        let low = label.to_lowercase();
        assert!(
            !low.contains("fake") && !label.contains('/') && !label.contains('\\'),
            "{key} betrays the fake device: {label:?}"
        );
    }
}
