// Copyright 2026 The Quark Browser Authors. MIT License.
//
// See quark_profile.h. Compiled inside a Chromium checkout (uses //base).
// STATUS: foundation — verified by the Tier 0 build, not the Rust CI.

#include "quark/quark_profile.h"

#include <memory>
#include <optional>
#include <string>

#include "base/environment.h"
#include "base/files/file_path.h"
#include "base/files/file_util.h"
#include "base/json/json_reader.h"
#include "base/no_destructor.h"
#include "base/values.h"

namespace quark {

namespace {

// The Profile JSON uses camelCase (see quark-core). Reach a nested string by a
// "fingerprint.navigator.platform"-style dotted path.
const std::string* FindString(const base::Value::Dict& root, const char* path) {
  const base::Value::Dict* cur = &root;
  std::string key;
  const char* p = path;
  while (true) {
    if (*p == '.' || *p == '\0') {
      if (*p == '\0') {
        return cur ? cur->FindString(key) : nullptr;
      }
      const base::Value::Dict* next = cur ? cur->FindDict(key) : nullptr;
      if (!next) {
        return nullptr;
      }
      cur = next;
      key.clear();
      ++p;
    } else {
      key.push_back(*p++);
    }
  }
}

std::optional<int> FindInt(const base::Value::Dict& root,
                           const char* dict_path,
                           const char* leaf) {
  const base::Value::Dict* d = root.FindDictByDottedPath(dict_path);
  return d ? d->FindInt(leaf) : std::nullopt;
}

}  // namespace

const QuarkProfile& QuarkProfile::Get() {
  static base::NoDestructor<QuarkProfile> instance;
  return *instance;
}

QuarkProfile::QuarkProfile() {
  active_ = Load();
}

QuarkProfile::~QuarkProfile() = default;

bool QuarkProfile::Load() {
  auto env = base::Environment::Create();
  std::string path;
  if (!env->GetVar("QUARK_PROFILE", &path) || path.empty()) {
    return false;
  }

  std::string text;
  if (!base::ReadFileToString(base::FilePath::FromUTF8Unsafe(path), &text)) {
    return false;
  }

  std::optional<base::Value> parsed = base::JSONReader::Read(text);
  if (!parsed || !parsed->is_dict()) {
    return false;
  }
  const base::Value::Dict& root = parsed->GetDict();

  auto str = [&](const char* dotted) -> std::string {
    const std::string* s = FindString(root, dotted);
    return s ? *s : std::string();
  };

  user_agent_ = str("fingerprint.navigator.userAgent");
  platform_ = str("fingerprint.navigator.platform");
  vendor_ = str("fingerprint.navigator.vendor");
  webgl_vendor_ = str("fingerprint.webgl.vendor");
  webgl_renderer_ = str("fingerprint.webgl.renderer");
  timezone_ = str("geo.timezone");
  locale_ = str("geo.locale");

  if (auto v = FindInt(root, "fingerprint.navigator", "hardwareConcurrency")) {
    hardware_concurrency_ = static_cast<unsigned>(*v);
  }
  if (auto v = FindInt(root, "fingerprint.navigator", "deviceMemory")) {
    device_memory_gb_ = static_cast<unsigned>(*v);
  }
  if (auto v = FindInt(root, "fingerprint.navigator", "maxTouchPoints")) {
    max_touch_points_ = static_cast<unsigned>(*v);
  }

  // The primary language, plus the accept-languages list.
  if (const std::string* lang = FindString(root, "geo.locale"); lang && !lang->empty()) {
    languages_.push_back(*lang);
  }
  if (const base::Value::List* langs =
          root.FindListByDottedPath("fingerprint.navigator.languages")) {
    languages_.clear();
    for (const base::Value& l : *langs) {
      if (l.is_string()) {
        languages_.push_back(l.GetString());
      }
    }
  }

  // A profile is only "active" if it carried at least the core identity.
  return !user_agent_.empty() && !platform_.empty();
}

}  // namespace quark
