// Copyright 2026 The Quark Browser Authors. MIT License.
//
// See quark_profile.h. Compiled inside a Chromium checkout (uses //base).
// STATUS: foundation — verified by the Tier 0 build, not the Rust CI.

#include "quark/quark_profile.h"

#include <memory>
#include <optional>
#include <string>
#include <string_view>

#include "base/command_line.h"
#include "base/environment.h"
#include "base/files/file_path.h"
#include "base/files/file_util.h"
#include "base/json/json_reader.h"
#include "base/no_destructor.h"
#include "base/values.h"

namespace quark {

namespace {

// Walk a "fingerprint.navigator.platform"-style dotted path using string_view
// so we avoid raw pointer arithmetic (-Wunsafe-buffer-usage).
const std::string* FindString(const base::DictValue& root,
                              std::string_view path) {
  const base::DictValue* cur = &root;
  while (true) {
    auto dot = path.find('.');
    if (dot == std::string_view::npos) {
      return cur ? cur->FindString(path) : nullptr;
    }
    std::string_view key = path.substr(0, dot);
    const base::DictValue* next = cur ? cur->FindDict(key) : nullptr;
    if (!next) {
      return nullptr;
    }
    cur = next;
    path = path.substr(dot + 1);
  }
}

std::optional<int> FindInt(const base::DictValue& root,
                           std::string_view dict_path,
                           std::string_view leaf) {
  const base::DictValue* d = root.FindDictByDottedPath(dict_path);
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
  std::string text;
  // Prefer an inline profile passed on the command line: child (renderer)
  // processes inherit it and it avoids renderer-sandbox file restrictions.
  const base::CommandLine* command_line = base::CommandLine::ForCurrentProcess();
  if (command_line && command_line->HasSwitch("quark-profile-json")) {
    text = command_line->GetSwitchValueASCII("quark-profile-json");
  } else {
    auto env = base::Environment::Create();
    std::optional<std::string> path = env->GetVar("QUARK_PROFILE");
    if (!path || path->empty()) {
      return false;
    }
    if (!base::ReadFileToString(base::FilePath::FromUTF8Unsafe(*path), &text)) {
      return false;
    }
  }
  if (text.empty()) {
    return false;
  }

  std::optional<base::Value> parsed =
      base::JSONReader::Read(text, base::JSON_PARSE_RFC);
  if (!parsed || !parsed->is_dict()) {
    return false;
  }
  const base::DictValue& root = parsed->GetDict();

  auto str = [&](std::string_view dotted) -> std::string {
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
  if (const std::string* lang = FindString(root, "geo.locale");
      lang && !lang->empty()) {
    languages_.push_back(*lang);
  }
  if (const base::ListValue* langs =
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
