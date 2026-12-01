//! Fake camera & microphone for automation.
//!
//! A lot of flows gate on media: "allow camera to continue", a liveness check, a
//! video call, a mic permission. Running headful on a server there is no real
//! webcam — and even with one, you rarely want to expose it. Chromium can
//! synthesize a capture device and, better, play a **file** into it, so
//! `getUserMedia` returns a real `MediaStreamTrack` carrying frames you choose.
//!
//! This module models that policy and can generate a lifelike test clip (a
//! moving Y4M pattern) so the fake camera shows motion rather than a frozen
//! frame. It is pure data + a tiny file writer; the launch layer turns it into
//! Chromium flags.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;

/// Policy for synthetic camera / microphone devices.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaPolicy {
    /// Synthesize a fake camera + microphone so `getUserMedia` always succeeds,
    /// with no real hardware touched.
    #[serde(default)]
    pub fake_devices: bool,
    /// Auto-accept the camera/mic permission prompt (no user click needed).
    /// Essential for unattended automation.
    #[serde(default)]
    pub auto_grant: bool,
    /// Play this file into the fake **camera** (`.y4m` or `.mjpeg`). Without it
    /// Chromium shows its default spinning pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_file: Option<PathBuf>,
    /// Play this 16-bit PCM `.wav` into the fake **microphone**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_file: Option<PathBuf>,
}

impl MediaPolicy {
    /// A fully unattended fake camera + mic: devices present, permission
    /// auto-granted. Point `video_file` at a clip for a lifelike feed.
    pub fn fake() -> Self {
        Self {
            fake_devices: true,
            auto_grant: true,
            video_file: None,
            audio_file: None,
        }
    }

    /// Attach a video clip to the fake camera.
    pub fn with_video(mut self, path: impl Into<PathBuf>) -> Self {
        self.video_file = Some(path.into());
        self
    }

    /// Attach an audio clip to the fake microphone.
    pub fn with_audio(mut self, path: impl Into<PathBuf>) -> Self {
        self.audio_file = Some(path.into());
        self
    }

    /// The Chromium flags this policy implies. Appended at launch.
    pub fn launch_flags(&self) -> Vec<String> {
        let mut a = Vec::new();
        if !self.fake_devices {
            return a;
        }
        a.push("--use-fake-device-for-media-stream".to_string());
        if self.auto_grant {
            a.push("--use-fake-ui-for-media-stream".to_string());
        }
        if let Some(v) = &self.video_file {
            a.push(format!("--use-file-for-fake-video-capture={}", v.display()));
        }
        if let Some(au) = &self.audio_file {
            a.push(format!("--use-file-for-fake-audio-capture={}", au.display()));
        }
        a
    }
}

/// Write a small, lifelike Y4M clip (a moving diagonal gradient) that Chromium
/// can play into the fake camera. YUV420, so chroma planes are half-size.
///
/// `fps` frames are written; a few seconds (e.g. 90 frames at 30 fps) loops
/// smoothly. Returns the path for chaining.
pub fn write_test_y4m(
    path: &Path,
    width: u32,
    height: u32,
    frames: u32,
    fps: u32,
) -> Result<PathBuf> {
    // YUV420 needs even dimensions.
    let w = (width & !1).max(2);
    let h = (height & !1).max(2);
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    writeln!(f, "YUV4MPEG2 W{w} H{h} F{fps}:1 Ip A1:1 C420jpeg")?;

    let (cw, ch) = (w / 2, h / 2);
    let mut y_plane = vec![0u8; (w * h) as usize];
    let mut u_plane = vec![0u8; (cw * ch) as usize];
    let mut v_plane = vec![0u8; (cw * ch) as usize];

    for frame in 0..frames {
        // A diagonal luma gradient that scrolls, so there is real motion.
        let shift = frame * 6;
        for y in 0..h {
            for x in 0..w {
                let val = ((x + y + shift) & 0xFF) as u8;
                y_plane[(y * w + x) as usize] = val;
            }
        }
        // Slowly rotating chroma so colour shifts over time (looks alive).
        let u_val = (128.0 + 64.0 * ((frame as f64) * 0.08).sin()) as u8;
        let v_val = (128.0 + 64.0 * ((frame as f64) * 0.08).cos()) as u8;
        for b in u_plane.iter_mut() {
            *b = u_val;
        }
        for b in v_plane.iter_mut() {
            *b = v_val;
        }

        writeln!(f, "FRAME")?;
        f.write_all(&y_plane)?;
        f.write_all(&u_plane)?;
        f.write_all(&v_plane)?;
    }
    f.flush()?;
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_emits_no_flags() {
        assert!(MediaPolicy::default().launch_flags().is_empty());
    }

    #[test]
    fn fake_policy_flags() {
        let flags = MediaPolicy::fake()
            .with_video("/tmp/cam.y4m")
            .with_audio("/tmp/mic.wav")
            .launch_flags();
        assert!(flags.iter().any(|f| f == "--use-fake-device-for-media-stream"));
        assert!(flags.iter().any(|f| f == "--use-fake-ui-for-media-stream"));
        assert!(flags.iter().any(|f| f.contains("--use-file-for-fake-video-capture=/tmp/cam.y4m")));
        assert!(flags.iter().any(|f| f.contains("--use-file-for-fake-audio-capture=/tmp/mic.wav")));
    }

    #[test]
    fn no_autogrant_omits_ui_flag() {
        let mut p = MediaPolicy::fake();
        p.auto_grant = false;
        assert!(!p.launch_flags().iter().any(|f| f.contains("fake-ui")));
    }

    #[test]
    fn y4m_has_valid_header_and_frame_count() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("quark-y4m-test-{}.y4m", std::process::id()));
        write_test_y4m(&path, 320, 240, 10, 30).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes[..40]);
        assert!(text.starts_with("YUV4MPEG2 W320 H240 F30:1"), "header: {text}");
        let frame_markers = bytes.windows(6).filter(|w| w == b"FRAME\n").count();
        assert_eq!(frame_markers, 10, "one marker per frame");
        // Each frame is w*h + 2*(w/2*h/2) = 320*240*3/2 bytes of plane data.
        let expected = 40usize /*approx header*/; // sanity: file is much bigger than header
        assert!(bytes.len() > expected + 10 * (320 * 240 * 3 / 2));
        let _ = std::fs::remove_file(&path);
    }
}
