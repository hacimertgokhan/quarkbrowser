// Copyright 2026 The Quark Browser Authors. MIT License.
//
// QuarkProfile — the engine-side (Tier 0) reader for a Quark identity.
//
// A single patched Chromium build serves every profile: at startup the engine
// reads the JSON profile named by the QUARK_PROFILE environment variable (the
// same `Profile` that quark-core generates) and exposes the spoofed values to
// the small patches that replace Chromium's real fingerprint sources. Because
// the values come from the engine itself — not from JavaScript injected into the
// page — there is no runtime JS trace for a detector to find.
//
// This file is meant to be compiled *inside* a Chromium checkout (it uses
// //base). It is added to the tree by the Tier 0 build; it does not build in the
// pure-Rust workspace. See ../README.md and ../../build/README.md.
//
// STATUS: foundation. Untested until a patched engine is actually built on
// adequate hardware (Chromium needs ~100 GB disk, 16 GB+ RAM, hours). The build
// is where these are verified — not the Rust CI.

#ifndef QUARK_PROFILE_H_
#define QUARK_PROFILE_H_

#include <string>
#include <vector>

#include "base/no_destructor.h"

namespace quark {

// Immutable, lazily-loaded view of the active Quark identity. Thread-safe to
// read after the first access (loaded once, then const).
class QuarkProfile {
 public:
  // The process-wide instance. Loads QUARK_PROFILE on first use; if the env var
  // is unset or the file is unreadable, Active()==false and every getter returns
  // the engine default (so an un-profiled build behaves like stock Chromium).
  static const QuarkProfile& Get();

  bool Active() const { return active_; }

  // navigator / UA-CH surface.
  const std::string& UserAgent() const { return user_agent_; }
  const std::string& Platform() const { return platform_; }
  const std::string& Vendor() const { return vendor_; }
  const std::vector<std::string>& Languages() const { return languages_; }
  unsigned HardwareConcurrency() const { return hardware_concurrency_; }
  unsigned DeviceMemoryGb() const { return device_memory_gb_; }
  unsigned MaxTouchPoints() const { return max_touch_points_; }

  // GPU surface (WebGL UNMASKED_* / WebGPU adapter).
  const std::string& WebglVendor() const { return webgl_vendor_; }
  const std::string& WebglRenderer() const { return webgl_renderer_; }

  // Geo surface.
  const std::string& Timezone() const { return timezone_; }
  const std::string& Locale() const { return locale_; }

 private:
  friend class base::NoDestructor<QuarkProfile>;
  QuarkProfile();
  ~QuarkProfile();

  // Reads and parses QUARK_PROFILE. Returns true if a profile was loaded.
  bool Load();

  bool active_ = false;
  std::string user_agent_;
  std::string platform_;
  std::string vendor_;
  std::vector<std::string> languages_;
  unsigned hardware_concurrency_ = 0;
  unsigned device_memory_gb_ = 0;
  unsigned max_touch_points_ = 0;
  std::string webgl_vendor_;
  std::string webgl_renderer_;
  std::string timezone_;
  std::string locale_;
};

}  // namespace quark

#endif  // QUARK_PROFILE_H_
