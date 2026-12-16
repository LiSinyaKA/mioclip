//! Online & local `flyclip.rules/v1` rule subscription store, mirror failover fetcher,
//! and forward-compatible manifest cache.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flyclip_core::AppCaptureMode;
use flyclip_core::manifest::{
    CURRENT_APP_VERSION, CompiledRules, MAX_MANIFEST_BYTES, ResolvedRuleItem, ResolvedRuleManifest,
    RuleErrorCode, RuleManifestError, RuleSupportStatus, parse_and_validate_manifest,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::settings::{self, Settings};

/// Default official GitHub raw URL for FlyClip capture rules.
pub const OFFICIAL_RULES_URL: &str =
    "https://raw.githubusercontent.com/flyclip-app/flyclip-rules/main/rules/official.json";
/// Reserved manifest identifier of the official ruleset.
pub const OFFICIAL_SUBSCRIPTION_ID: &str = "flyclip-official";
/// Fallback cache TTL (12 hours) when a manifest omits `ttlSec`.
pub const DEFAULT_TTL_SEC: u64 = 12 * 3600;
const MIN_TTL_SEC: u64 = 300;
const MAX_TTL_SEC: u64 = 7 * 86_400;

static NEXT_TICKET: AtomicU64 = AtomicU64::new(1);

/// Initial seed copy of `flyclip-official` (`flyclip.rules/v1`) so offline first runs have
/// official capture adapters immediately before the first background HTTP sync finishes.
pub const SEED_OFFICIAL_MANIFEST: &str = r#"{
  "schema": "flyclip.rules/v1",
  "id": "flyclip-official",
  "name": {
    "zh": "FlyClip 官方规则集",
    "en": "FlyClip Official Rules"
  },
  "description": {
    "zh": "官方维护的应用取词策略、深度输入区适配与系统工具防误触规则。",
    "en": "Official capture strategies, deep input-area adapters, and false-trigger prevention rules."
  },
  "author": "FlyClip Team",
  "homepage": "https://github.com/flyclip-app/flyclip-rules",
  "version": "1.2.0",
  "updatedAt": "2026-12-16T02:10:00Z",
  "minAppVersion": "0.1.0",
  "ttlSec": 43200,
  "rules": [
    {
      "id": "image-viewers",
      "name": {
        "zh": "图片与媒体查看器（禁止误触粘贴）",
        "en": "Image & Media Viewers (Read-Only)"
      },
      "description": {
        "zh": "将独立看图软件与聊天媒体预览窗标记为只读区域，防止长按或双击误触发粘贴工具条。",
        "en": "Marks dedicated image viewers and media preview popups read-only so hold/double-click never trigger paste."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": [
        {
          "process": [
            "microsoft.photos.exe",
            "photos.exe",
            "honeyview.exe",
            "imageglass.exe",
            "irfanview.exe",
            "i_view64.exe",
            "i_view32.exe",
            "xnview.exe",
            "xnviewmp.exe",
            "fsviewer.exe",
            "nomacs.exe",
            "jpegview.exe",
            "qview.exe",
            "massigra.exe"
          ]
        },
        {
          "windowClass": [
            "imagepreviewwnd",
            "wechatimagepreviewwnd",
            "mmui::imagepreviewwindow",
            "photo_lightweight_viewer",
            "photos_photoviewer",
            "qimageview",
            "imagepreview"
          ]
        },
        {
          "windowTitle": [
            "图片查看器",
            "图片预览",
            "查看图片",
            "图片查看",
            "媒体查看器",
            "image viewer",
            "image preview",
            "media viewer",
            "photo viewer"
          ]
        }
      ],
      "adapter": {
        "editable": "never"
      }
    },
    {
      "id": "file-managers",
      "name": {
        "zh": "文件管理器防误触",
        "en": "File Managers Guard"
      },
      "description": {
        "zh": "非文本光标拖拽文件夹或列表项时不弹出工具条，仅在重命名或路径输入框提供粘贴。",
        "en": "Suppresses non-IBeam drag gestures over file lists while preserving paste inside Win32 Edit controls."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "explorer.exe",
          "totalcmd.exe",
          "totalcmd64.exe",
          "dopus.exe",
          "directoryopus.exe",
          "onecommander.exe",
          "files.exe",
          "xyplorer.exe",
          "q-dir.exe",
          "tablacus.exe",
          "freecommander.exe",
          "clover.exe",
          "xplorer2.exe",
          "xplorer2_64.exe",
          "xplorer2_uc.exe",
          "doublecmd.exe",
          "speedcommander.exe",
          "altap.exe"
        ]
      },
      "adapter": {
        "suppressNonIbeam": true,
        "editable": "win32_edit_only"
      }
    },
    {
      "id": "remote-control-apps",
      "name": {
        "zh": "远程控制与串流软件（完全静默）",
        "en": "Remote Desktop & Streaming Apps (Disabled)"
      },
      "description": {
        "zh": "在 UU 远程等远程桌面与串流窗口内完全静默，避免宿主端工具条抢占远端鼠标拖拽与长按操作。",
        "en": "Silences FlyClip inside remote control windows like UU Remote so local popups never intercept remote mouse gestures."
      },
      "kind": "app",
      "apiVersion": 1,
      "match": {
        "process": [
          "gameviewer.exe",
          "gameviewerserver.exe"
        ]
      },
      "mode": "disabled"
    },
    {
      "id": "office-docs-slides",
      "name": {
        "zh": "Microsoft Word 与 PowerPoint 深度适配",
        "en": "Microsoft Word & PowerPoint Deep Adapter"
      },
      "description": {
        "zh": "采用纯 UIA 无感取词并将工具条置于选区下方以避开原生浮动格式栏，支持文档正文与文本框内的长按/双击粘贴。",
        "en": "Uses non-invasive Pure UIA capture, anchors below selections to avoid native mini-toolbars, and enables paste inside pages and slides."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "winword.exe",
          "powerpnt.exe"
        ]
      },
      "adapter": {
        "mode": "pure_uia",
        "preferPlace": "below",
        "editable": "client_cursors",
        "editableCursors": [
          "ibeam"
        ],
        "clientAreaOnly": true
      }
    },
    {
      "id": "wps-docs-slides",
      "name": {
        "zh": "WPS 文字与演示深度适配",
        "en": "WPS Writer & Presentation Deep Adapter"
      },
      "description": {
        "zh": "兼容 WPS 自绘文本光标与分阶段剪贴板，支持纯 UIA 取词及文本编辑区长按/双击粘贴。",
        "en": "Supports WPS custom text cursors, Pure UIA capture, below-selection placement, and staged clipboard compatibility."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "wps.exe",
          "wpp.exe"
        ]
      },
      "adapter": {
        "mode": "pure_uia",
        "cursorExempt": true,
        "stagedWriteMs": 135,
        "preferPlace": "below",
        "editable": "client_cursors",
        "editableCursors": [
          "ibeam",
          "custom"
        ],
        "clientAreaOnly": true
      }
    },
    {
      "id": "office-spreadsheets",
      "name": {
        "zh": "Excel 与 WPS 表格深度适配",
        "en": "Excel & WPS Spreadsheets Deep Adapter"
      },
      "description": {
        "zh": "框选单元格与拖拽行列时自动静默（不触发蚂蚁线），双击进入单元格或公式栏出现文本光标时支持取词与长按/双击粘贴。",
        "en": "Silences non-IBeam cell range drags (no marching ants) while enabling selection capture and paste inside active cells and the formula bar."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "excel.exe",
          "et.exe"
        ]
      },
      "adapter": {
        "mode": "pure_uia",
        "suppressNonIbeam": true,
        "preferPlace": "below",
        "editable": "client_cursors",
        "editableCursors": [
          "ibeam"
        ],
        "clientAreaOnly": true
      }
    },
    {
      "id": "pdf-caj-readers",
      "name": {
        "zh": "PDF 与 CAJ 阅读器剪贴板兼容",
        "en": "PDF & CAJ Readers Clipboard Compatibility"
      },
      "description": {
        "zh": "允许自绘光标下的剪贴板取词，并等待多阶段剪贴板写入完成再读取结果。",
        "en": "Bypasses cursor-shape gating for custom-drawn cursors and waits for staged clipboard writes to settle."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "acrobat.exe",
          "wps.exe",
          "wpspdf.exe",
          "cajviewer.exe",
          "foxitphantom.exe"
        ]
      },
      "adapter": {
        "cursorExempt": true,
        "stagedWriteMs": 135
      }
    },
    {
      "id": "herdr-terminal",
      "name": {
        "zh": "Herdr 终端与 Agent 输入区适配",
        "en": "Herdr Terminal & Agent Input Adapter"
      },
      "description": {
        "zh": "适配 Herdr GPUI 终端自动复制选区与多编码智能体输入区，禁止发送 Ctrl+C 以防中断前台进程。",
        "en": "Enables terminal auto-copy capture and agent TUI paste gestures in Herdr without injecting Ctrl+C."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "herdr-app.exe"
        ]
      },
      "adapter": {
        "uia": "skip",
        "autoCopyMs": 160,
        "allowCtrlC": false,
        "allowDeferred": false,
        "editable": "client_cursors",
        "editableCursors": [
          "ibeam",
          "arrow",
          "hidden"
        ],
        "clientAreaOnly": true,
        "clientInsets": {
          "top": 40
        }
      }
    },
    {
      "id": "ssh-posix-terminals",
      "name": {
        "zh": "SSH 与 POSIX 终端快捷方式适配",
        "en": "SSH & POSIX Terminals Adapter"
      },
      "description": {
        "zh": "在 Git Bash、PuTTY、Xshell、MobaXterm 等传统终端中改用 Ctrl+Insert / Shift+Insert 复制粘贴并读取划词自动复制，避免发送 Ctrl+C 中断会话。",
        "en": "Uses Ctrl+Insert / Shift+Insert and selection auto-copy in terminals such as Git Bash, PuTTY, Xshell, and MobaXterm instead of Ctrl+C."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "mintty.exe",
          "putty.exe",
          "kitty.exe",
          "xshell.exe",
          "mobaxterm.exe",
          "mobaxterm_personal*.exe",
          "securecrt.exe",
          "alacritty.exe",
          "wezterm-gui.exe"
        ]
      },
      "adapter": {
        "autoCopyMs": 100,
        "copyShortcut": "ctrl+insert",
        "pasteShortcut": "shift+insert",
        "editable": "client_cursors",
        "editableCursors": [
          "ibeam",
          "arrow"
        ],
        "clientAreaOnly": true
      }
    },
    {
      "id": "code-editors-terminals",
      "name": {
        "zh": "代码编辑器、IDE 与终端输入区识别",
        "en": "Code Editors, IDEs & Terminals"
      },
      "description": {
        "zh": "在常见纯文本/代码编辑器、IDE 和终端窗口内直接识别为可编辑输入区，加速长按与双击粘贴。",
        "en": "Recognizes editors, IDEs, and terminals as editable surfaces for instant hold/double-click paste support."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "notepad.exe",
          "notepad++.exe",
          "notepad--.exe",
          "notepad2.exe",
          "notepad3.exe",
          "notepad4.exe",
          "notepadnext.exe",
          "emeditor.exe",
          "emed64.exe",
          "emed32.exe",
          "editplus.exe",
          "ultraedit.exe",
          "uex.exe",
          "uex64.exe",
          "sublime_text.exe",
          "textpad.exe",
          "geany.exe",
          "kate.exe",
          "scite.exe",
          "cudatext.exe",
          "bowpad.exe",
          "hbuilderx.exe",
          "hx.exe",
          "code.exe",
          "vscodium.exe",
          "cursor.exe",
          "windsurf.exe",
          "zed.exe",
          "neovide.exe",
          "gvim.exe",
          "nvim.exe",
          "emacs.exe",
          "windowsterminal.exe",
          "devenv.exe",
          "clion.exe",
          "clion64.exe",
          "idea.exe",
          "idea64.exe",
          "pycharm.exe",
          "pycharm64.exe",
          "webstorm.exe",
          "webstorm64.exe",
          "goland.exe",
          "goland64.exe",
          "rider.exe",
          "rider64.exe",
          "rustrover.exe",
          "rustrover64.exe",
          "datagrip.exe",
          "datagrip64.exe",
          "rubymine.exe",
          "rubymine64.exe",
          "studio64.exe",
          "fleet.exe"
        ]
      },
      "adapter": {
        "editable": "always",
        "clientInsets": {
          "top": 40
        }
      }
    },
    {
      "id": "web-browsers",
      "name": {
        "zh": "主流浏览器识别与网址规则联动",
        "en": "Web Browsers & URL Rule Integration"
      },
      "description": {
        "zh": "识别主流浏览器窗口、地址栏控件及标题后缀，用于按网址精准过滤划词触发。",
        "en": "Identifies web browsers, address bar AutomationIds, and title suffixes for website exclusion rules."
      },
      "kind": "adapter",
      "apiVersion": 1,
      "match": {
        "process": [
          "chrome.exe",
          "msedge.exe",
          "brave.exe",
          "firefox.exe",
          "arc.exe",
          "vivaldi.exe",
          "opera.exe",
          "operagx.exe",
          "zen.exe",
          "waterfox.exe",
          "librewolf.exe",
          "floorp.exe",
          "tor.exe",
          "icecat.exe",
          "palemoon.exe",
          "mullvadbrowser.exe",
          "chromium.exe",
          "thorium.exe",
          "360se.exe",
          "360chrome.exe",
          "360chrome_x64.exe",
          "qqbrowser.exe",
          "sogouexplorer.exe",
          "2345explorer.exe",
          "maxthon.exe",
          "centbrowser.exe",
          "yandex.exe",
          "whale.exe",
          "coccoc.exe",
          "catsxp.exe",
          "slimjet.exe",
          "quark.exe",
          "ucbrowser.exe",
          "duckduckgo.exe",
          "sidekick.exe",
          "googlechrome.exe",
          "google-chrome.exe",
          "iexplore.exe",
          "*browser.exe"
        ]
      },
      "adapter": {
        "isBrowser": true,
        "addressBarIds": [
          "addressEditBox",
          "urlbar-input",
          "view_1020"
        ],
        "titleSuffixes": [
          "Google Chrome",
          "Google Chrome (Incognito)",
          "Google Chrome (无痕模式)",
          "Microsoft Edge",
          "Microsoft\u200B Edge",
          "InPrivate",
          "Mozilla Firefox",
          "Brave",
          "Opera",
          "Opera GX",
          "Vivaldi",
          "360安全浏览器",
          "360极速浏览器",
          "360极速浏览器X",
          "QQ浏览器",
          "搜狗高速浏览器",
          "2345加速浏览器",
          "Cent Browser",
          "Arc",
          "Thorium",
          "Floorp",
          "Zen"
        ]
      }
    }
  ]
}"#;

/// Persisted metadata for one installed rule subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleSubscriptionRecord {
    pub id: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub disabled_rule_ids: Vec<String>,
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub last_synced_ms: Option<u64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_error_code: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SubscriptionStoreFile {
    #[serde(default)]
    initialized: bool,
    #[serde(default)]
    subscriptions: Vec<RuleSubscriptionRecord>,
}

/// Staged subscription awaiting user confirmation & item selection.
#[derive(Debug, Clone)]
pub struct PendingProbe {
    pub ticket: String,
    pub raw_json: String,
    pub manifest: ResolvedRuleManifest,
    pub source_url: Option<String>,
    pub etag: Option<String>,
}

/// Outcome returned from network fetch of one subscription.
pub enum FetchOutcome {
    NotModified,
    Updated {
        raw_json: String,
        manifest: ResolvedRuleManifest,
        etag: Option<String>,
    },
}

/// Result of syncing a subscription on a worker thread (locks released across I/O).
pub struct SyncUpdate {
    pub id: String,
    pub outcome: Result<FetchOutcome, RuleFetchError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFetchError {
    pub code: &'static str,
    pub message: String,
}

impl RuleFetchError {
    fn from_manifest(err: RuleManifestError) -> Self {
        Self {
            code: err.code.as_str(),
            message: err.message,
        }
    }

    pub fn format_wire(&self) -> String {
        format!("[{}] {}", self.code, self.message)
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn write_atomic(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)
}

/// Extracts `url=...` when passed a `flyclip://subscribe-rules?url=...` deep link.
pub fn normalize_subscription_input(raw: &str) -> Result<String, RuleFetchError> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Subscription URL is empty".into(),
        });
    }
    if let Some(rest) = trimmed.strip_prefix("flyclip://") {
        let (action, query) = rest.split_once('?').unwrap_or((rest, ""));
        if !matches!(action.trim_matches('/'), "subscribe-rules" | "rules") {
            return Err(RuleFetchError {
                code: "INVALID_URL",
                message: "Unsupported flyclip:// action".into(),
            });
        }
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=')
                && k == "url"
            {
                let decoded = percent_decode(v);
                return validate_http_url(decoded.trim());
            }
        }
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Missing url parameter in flyclip://subscribe-rules link".into(),
        });
    }
    validate_http_url(trimmed)
}

fn percent_decode(s: &str) -> String {
    let mut bytes = Vec::with_capacity(s.len());
    let mut it = s.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            if let (Some(h1), Some(h2)) = (it.next(), it.next())
                && let Ok(val) = u8::from_str_radix(&format!("{}{}", h1 as char, h2 as char), 16)
            {
                bytes.push(val);
                continue;
            }
        } else if b == b'+' {
            bytes.push(b' ');
            continue;
        }
        bytes.push(b);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Validates an external subscription URL (`https://...`, or localhost HTTP for tests).
pub fn validate_http_url(raw: &str) -> Result<String, RuleFetchError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.contains(char::is_whitespace)
        || trimmed.contains('#')
        || trimmed.chars().any(|c| c.is_control())
    {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Invalid subscription URL".into(),
        });
    }
    let after_scheme = if let Some(rest) = trimmed.strip_prefix("https://") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://") {
        let host = rest.split(['/', ':']).next().unwrap_or_default();
        if host != "127.0.0.1" && host != "localhost" {
            return Err(RuleFetchError {
                code: "INVALID_URL",
                message: "Subscription URL must use HTTPS".into(),
            });
        }
        rest
    } else {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Subscription URL must start with https://".into(),
        });
    };

    let authority = after_scheme.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return Err(RuleFetchError {
            code: "INVALID_URL",
            message: "Subscription URL must not include credentials or empty host".into(),
        });
    }
    Ok(trimmed.to_string())
}

/// Builds mirror/direct candidate URLs respecting `updatePriority` (`"mirror"` or `"official"`).
pub fn candidate_urls(url: &str, update_priority: &str) -> Vec<String> {
    let is_github = url.starts_with("https://raw.githubusercontent.com/")
        || url.starts_with("https://github.com/");
    if !is_github {
        return vec![url.to_string()];
    }
    let gh1 = format!("https://gh-proxy.com/{url}");
    let gh2 = format!("https://gh-proxy.org/{url}");
    if update_priority == "official" {
        vec![url.to_string(), gh1, gh2]
    } else {
        vec![gh1, gh2, url.to_string()]
    }
}

/// Fetches and validates a manifest from `url` with mirror failover and ETag support.
pub fn fetch_manifest(
    url: &str,
    etag: Option<&str>,
    force: bool,
    update_priority: &str,
) -> Result<FetchOutcome, RuleFetchError> {
    let clean_url = validate_http_url(url)?;
    let candidates = candidate_urls(&clean_url, update_priority);
    let agent = flyclip_exec::http::agent(Duration::from_secs(15), false);
    let mut last_err = RuleFetchError {
        code: "NETWORK_ERROR",
        message: "Failed to fetch subscription".into(),
    };

    for candidate in candidates {
        let mut req = agent.get(&candidate);
        if !force && let Some(tag) = etag.filter(|s| !s.is_empty()) {
            req = req.header("If-None-Match", tag);
        }
        match req.call() {
            Ok(mut resp) => {
                let status = resp.status().as_u16();
                if status == 304 {
                    return Ok(FetchOutcome::NotModified);
                }
                if !(200..300).contains(&status) {
                    last_err = RuleFetchError {
                        code: "NETWORK_ERROR",
                        message: format!("HTTP {status}"),
                    };
                    continue;
                }
                let next_etag = resp
                    .headers()
                    .get("etag")
                    .and_then(|v| v.to_str().ok())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string);
                let bytes = match resp
                    .body_mut()
                    .with_config()
                    .limit((MAX_MANIFEST_BYTES + 1) as u64)
                    .read_to_vec()
                {
                    Ok(b) => b,
                    Err(e) => {
                        last_err = RuleFetchError {
                            code: "NETWORK_ERROR",
                            message: e.to_string(),
                        };
                        continue;
                    }
                };
                if bytes.len() > MAX_MANIFEST_BYTES {
                    return Err(RuleFetchError {
                        code: RuleErrorCode::TooLarge.as_str(),
                        message: format!("Rule manifest exceeds {MAX_MANIFEST_BYTES} bytes"),
                    });
                }
                let raw_json = match String::from_utf8(bytes) {
                    Ok(s) => s,
                    Err(_) => {
                        return Err(RuleFetchError {
                            code: RuleErrorCode::InvalidJson.as_str(),
                            message: "Manifest is not valid UTF-8".into(),
                        });
                    }
                };
                // Version / schema errors must surface immediately instead of retrying mirrors.
                let manifest = parse_and_validate_manifest(&raw_json, CURRENT_APP_VERSION)
                    .map_err(RuleFetchError::from_manifest)?;
                return Ok(FetchOutcome::Updated {
                    raw_json,
                    manifest,
                    etag: next_etag,
                });
            }
            Err(e) => {
                last_err = RuleFetchError {
                    code: "NETWORK_ERROR",
                    message: e.to_string(),
                };
            }
        }
    }

    Err(last_err)
}

/// Probes a URL (`https://` or `flyclip://`) or local file content without saving it yet.
pub fn probe_raw_source(
    kind: &str,
    value: &str,
    update_priority: &str,
) -> Result<PendingProbe, RuleFetchError> {
    let ticket = format!("sub-{}", NEXT_TICKET.fetch_add(1, Ordering::Relaxed));
    match kind {
        "url" => {
            let source_url = normalize_subscription_input(value)?;
            let outcome = fetch_manifest(&source_url, None, true, update_priority)?;
            let FetchOutcome::Updated {
                raw_json,
                manifest,
                etag,
            } = outcome
            else {
                return Err(RuleFetchError {
                    code: "NETWORK_ERROR",
                    message: "Unexpected 304 on fresh fetch".into(),
                });
            };
            Ok(PendingProbe {
                ticket,
                raw_json,
                manifest,
                source_url: Some(source_url),
                etag,
            })
        }
        "file" | "drop" => {
            let raw_json = if kind == "drop" {
                read_dropped_json_uri(value)?
            } else {
                if value.len() > MAX_MANIFEST_BYTES {
                    return Err(RuleFetchError {
                        code: RuleErrorCode::TooLarge.as_str(),
                        message: format!("Rule file exceeds {MAX_MANIFEST_BYTES} bytes"),
                    });
                }
                value.to_string()
            };
            let manifest = parse_and_validate_manifest(&raw_json, CURRENT_APP_VERSION)
                .map_err(RuleFetchError::from_manifest)?;
            Ok(PendingProbe {
                ticket,
                raw_json,
                manifest,
                source_url: None,
                etag: None,
            })
        }
        _ => Err(RuleFetchError {
            code: "INVALID_REQUEST",
            message: "Unsupported subscription source kind".into(),
        }),
    }
}

fn read_dropped_json_uri(raw_uri: &str) -> Result<String, RuleFetchError> {
    let trimmed = raw_uri.trim();
    let path = if let Some(rest) = trimmed.strip_prefix("file:///") {
        let decoded = percent_decode(rest).replace('/', "\\");
        PathBuf::from(decoded)
    } else if trimmed.starts_with("file://") {
        return Err(RuleFetchError {
            code: "INVALID_REQUEST",
            message: "Expected a local file".into(),
        });
    } else {
        PathBuf::from(trimmed)
    };
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext != "json" || !path.is_file() {
        return Err(RuleFetchError {
            code: "INVALID_REQUEST",
            message: "Please drop a local .json rule file".into(),
        });
    }
    let meta = fs::metadata(&path).map_err(|e| RuleFetchError {
        code: "INVALID_REQUEST",
        message: e.to_string(),
    })?;
    if meta.len() > MAX_MANIFEST_BYTES as u64 {
        return Err(RuleFetchError {
            code: RuleErrorCode::TooLarge.as_str(),
            message: format!("Rule file exceeds {MAX_MANIFEST_BYTES} bytes"),
        });
    }
    fs::read_to_string(&path).map_err(|e| RuleFetchError {
        code: RuleErrorCode::InvalidJson.as_str(),
        message: e.to_string(),
    })
}

/// Manages rule subscriptions, disk cache, and compiled runtime rules on disk.
#[derive(Debug)]
pub struct SubscriptionManager {
    base_dir: Option<PathBuf>,
    records: Vec<RuleSubscriptionRecord>,
    manifests: HashMap<String, ResolvedRuleManifest>,
}

impl SubscriptionManager {
    /// Loads subscriptions from `%APPDATA%\flyclip` (or seeds official rules on first run).
    pub fn load() -> Self {
        Self::load_in(settings::config_dir())
    }

    /// Loads or initializes subscriptions in `base_dir` (exposed for isolated unit tests).
    pub fn load_in(base_dir: Option<PathBuf>) -> Self {
        let Some(dir) = base_dir else {
            let mut mgr = Self {
                base_dir: None,
                records: Vec::new(),
                manifests: HashMap::new(),
            };
            mgr.seed_in_memory();
            return mgr;
        };

        let index_path = dir.join("rule_subscriptions.json");
        let cache_dir = dir.join("rules_cache");

        if !index_path.exists() {
            let mut mgr = Self {
                base_dir: Some(dir),
                records: Vec::new(),
                manifests: HashMap::new(),
            };
            if let Ok(manifest) =
                parse_and_validate_manifest(SEED_OFFICIAL_MANIFEST, CURRENT_APP_VERSION)
            {
                let disabled_rule_ids = manifest
                    .items
                    .iter()
                    .filter(|i| !i.enabled_by_default)
                    .map(|i| i.id.clone())
                    .collect();
                mgr.records.push(RuleSubscriptionRecord {
                    id: OFFICIAL_SUBSCRIPTION_ID.into(),
                    url: Some(OFFICIAL_RULES_URL.into()),
                    enabled: true,
                    disabled_rule_ids,
                    etag: None,
                    last_synced_ms: None,
                    last_error: None,
                    last_error_code: None,
                });
                mgr.manifests
                    .insert(OFFICIAL_SUBSCRIPTION_ID.into(), manifest);
                let _ = write_atomic(
                    &cache_dir.join(format!("{OFFICIAL_SUBSCRIPTION_ID}.json")),
                    SEED_OFFICIAL_MANIFEST.as_bytes(),
                );
                let _ = mgr.persist_index();
            }
            return mgr;
        }

        let store: SubscriptionStoreFile = match fs::read_to_string(&index_path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(e) => {
                tracing::warn!("failed to read {}: {e}", index_path.display());
                SubscriptionStoreFile::default()
            }
        };

        let mut mgr = Self {
            base_dir: Some(dir),
            records: store.subscriptions,
            manifests: HashMap::new(),
        };

        for rec in &mut mgr.records {
            let cache_path = cache_dir.join(format!("{}.json", rec.id));
            match fs::read_to_string(&cache_path) {
                Ok(raw) => match parse_and_validate_manifest(&raw, CURRENT_APP_VERSION) {
                    Ok(mut manifest) => {
                        let disabled: HashSet<&str> =
                            rec.disabled_rule_ids.iter().map(String::as_str).collect();
                        for item in &mut manifest.items {
                            item.enabled = item.status == RuleSupportStatus::Supported
                                && !disabled.contains(item.id.as_str());
                        }
                        mgr.manifests.insert(rec.id.clone(), manifest);
                    }
                    Err(err) => {
                        rec.last_error = Some(err.message);
                        rec.last_error_code = Some(err.code.as_str().into());
                    }
                },
                Err(_) if rec.id == OFFICIAL_SUBSCRIPTION_ID => {
                    if let Ok(manifest) =
                        parse_and_validate_manifest(SEED_OFFICIAL_MANIFEST, CURRENT_APP_VERSION)
                    {
                        let _ = write_atomic(&cache_path, SEED_OFFICIAL_MANIFEST.as_bytes());
                        mgr.manifests.insert(rec.id.clone(), manifest);
                    }
                }
                Err(_) => {}
            }
        }

        mgr
    }

    fn seed_in_memory(&mut self) {
        if let Ok(manifest) =
            parse_and_validate_manifest(SEED_OFFICIAL_MANIFEST, CURRENT_APP_VERSION)
        {
            self.records.push(RuleSubscriptionRecord {
                id: OFFICIAL_SUBSCRIPTION_ID.into(),
                url: Some(OFFICIAL_RULES_URL.into()),
                enabled: true,
                disabled_rule_ids: Vec::new(),
                etag: None,
                last_synced_ms: None,
                last_error: None,
                last_error_code: None,
            });
            self.manifests
                .insert(OFFICIAL_SUBSCRIPTION_ID.into(), manifest);
        }
    }

    fn cache_path(&self, id: &str) -> Option<PathBuf> {
        self.base_dir
            .as_ref()
            .map(|d| d.join("rules_cache").join(format!("{id}.json")))
    }

    fn persist_index(&self) -> Result<(), String> {
        let Some(dir) = &self.base_dir else {
            return Ok(());
        };
        let payload = SubscriptionStoreFile {
            initialized: true,
            subscriptions: self.records.clone(),
        };
        let text = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
        write_atomic(&dir.join("rule_subscriptions.json"), &text).map_err(|e| e.to_string())
    }

    /// Compiles manual local rules together with all enabled, supported subscribed rules.
    pub fn compile(&self, settings: &Settings) -> CompiledRules {
        let mut active_items: Vec<ResolvedRuleItem> = Vec::new();
        for rec in &self.records {
            if !rec.enabled {
                continue;
            }
            if let Some(manifest) = self.manifests.get(&rec.id) {
                for item in &manifest.items {
                    if item.is_active() {
                        active_items.push(item.clone());
                    }
                }
            }
        }
        CompiledRules::compile(&settings.app_rules, &settings.excluded_urls, &active_items)
    }

    /// Snapshots due (or forced/startup) sync targets so HTTP requests run outside any mutex.
    pub fn sync_targets(
        &self,
        only_id: &str,
        force: bool,
    ) -> Vec<(String, String, Option<String>)> {
        let is_startup = only_id == "@startup";
        let target_id = if is_startup { "" } else { only_id };
        let now = now_ms();
        let mut targets = Vec::new();
        for rec in &self.records {
            if !target_id.is_empty() && rec.id != target_id {
                continue;
            }
            if target_id.is_empty() && !rec.enabled {
                continue;
            }
            let Some(url) = &rec.url else {
                continue;
            };
            if !force && !is_startup {
                let ttl_sec = self
                    .manifests
                    .get(&rec.id)
                    .and_then(|m| m.ttl_sec)
                    .unwrap_or(DEFAULT_TTL_SEC)
                    .clamp(MIN_TTL_SEC, MAX_TTL_SEC);
                if let Some(last) = rec.last_synced_ms
                    && now.saturating_sub(last) < ttl_sec * 1_000
                {
                    continue;
                }
            }
            targets.push((rec.id.clone(), url.clone(), rec.etag.clone()));
        }
        targets
    }

    /// Applies completed HTTP fetch outcomes without losing working caches on remote errors.
    pub fn apply_sync_updates(&mut self, updates: Vec<SyncUpdate>) -> bool {
        if updates.is_empty() {
            return false;
        }
        let now = now_ms();
        let mut changed = false;

        for update in updates {
            let Some(rec_idx) = self.records.iter().position(|r| r.id == update.id) else {
                continue;
            };
            match update.outcome {
                Ok(FetchOutcome::NotModified) => {
                    let rec = &mut self.records[rec_idx];
                    rec.last_synced_ms = Some(now);
                    rec.last_error = None;
                    rec.last_error_code = None;
                    changed = true;
                }
                Ok(FetchOutcome::Updated {
                    raw_json,
                    mut manifest,
                    etag,
                }) => {
                    let cache_path = self.cache_path(&manifest.id);
                    if let Some(path) = cache_path {
                        let _ = write_atomic(&path, raw_json.as_bytes());
                    }
                    let rec = &mut self.records[rec_idx];
                    let disabled: HashSet<&str> =
                        rec.disabled_rule_ids.iter().map(String::as_str).collect();
                    for item in &mut manifest.items {
                        item.enabled = item.status == RuleSupportStatus::Supported
                            && !disabled.contains(item.id.as_str());
                    }
                    rec.etag = etag;
                    rec.last_synced_ms = Some(now);
                    rec.last_error = None;
                    rec.last_error_code = None;
                    let key = rec.id.clone();
                    self.manifests.insert(key, manifest);
                    changed = true;
                }
                Err(err) => {
                    let rec = &mut self.records[rec_idx];
                    rec.last_error = Some(err.message);
                    rec.last_error_code = Some(err.code.into());
                    changed = true;
                }
            }
        }

        if changed {
            let _ = self.persist_index();
        }
        changed
    }

    /// Saves a confirmed probe result with user-selected rule IDs.
    pub fn install_probe(
        &mut self,
        mut probe: PendingProbe,
        selected_ids: Option<&[String]>,
    ) -> Result<(), String> {
        let selected_set: Option<HashSet<&str>> =
            selected_ids.map(|ids| ids.iter().map(String::as_str).collect());
        let mut disabled_rule_ids = Vec::new();
        for item in &mut probe.manifest.items {
            if item.status != RuleSupportStatus::Supported {
                item.enabled = false;
                continue;
            }
            let checked = match &selected_set {
                Some(set) => set.contains(item.id.as_str()),
                None => item.enabled_by_default,
            };
            item.enabled = checked;
            if !checked {
                disabled_rule_ids.push(item.id.clone());
            }
        }

        let id = probe.manifest.id.clone();
        if let Some(path) = self.cache_path(&id) {
            write_atomic(&path, probe.raw_json.as_bytes()).map_err(|e| e.to_string())?;
        }

        let rec = RuleSubscriptionRecord {
            id: id.clone(),
            url: probe.source_url,
            enabled: true,
            disabled_rule_ids,
            etag: probe.etag,
            last_synced_ms: Some(now_ms()),
            last_error: None,
            last_error_code: None,
        };
        if let Some(existing) = self.records.iter_mut().find(|r| r.id == id) {
            *existing = rec;
        } else {
            self.records.push(rec);
        }
        self.manifests.insert(id, probe.manifest);
        self.persist_index()
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| "Unknown subscription".to_string())?;
        rec.enabled = enabled;
        self.persist_index()
    }

    pub fn set_rule_enabled(
        &mut self,
        sub_id: &str,
        rule_id: &str,
        enabled: bool,
    ) -> Result<(), String> {
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.id == sub_id)
            .ok_or_else(|| "Unknown subscription".to_string())?;
        rec.disabled_rule_ids.retain(|id| id != rule_id);
        if !enabled {
            rec.disabled_rule_ids.push(rule_id.to_string());
        }
        if let Some(manifest) = self.manifests.get_mut(sub_id)
            && let Some(item) = manifest.items.iter_mut().find(|i| i.id == rule_id)
            && item.status == RuleSupportStatus::Supported
        {
            item.enabled = enabled;
        }
        self.persist_index()
    }

    pub fn update_url(
        &mut self,
        id: &str,
        new_url: &str,
        raw_json: String,
        mut manifest: ResolvedRuleManifest,
        etag: Option<String>,
    ) -> Result<(), String> {
        if manifest.id != id {
            return Err(format!(
                "Manifest id {:?} does not match {:?}",
                manifest.id, id
            ));
        }
        let path = self.cache_path(id);
        if let Some(p) = path {
            write_atomic(&p, raw_json.as_bytes()).map_err(|e| e.to_string())?;
        }
        let rec = self
            .records
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| "Unknown subscription".to_string())?;
        let disabled: HashSet<&str> = rec.disabled_rule_ids.iter().map(String::as_str).collect();
        for item in &mut manifest.items {
            item.enabled =
                item.status == RuleSupportStatus::Supported && !disabled.contains(item.id.as_str());
        }
        rec.url = Some(new_url.to_string());
        rec.etag = etag;
        rec.last_synced_ms = Some(now_ms());
        rec.last_error = None;
        rec.last_error_code = None;
        self.manifests.insert(id.to_string(), manifest);
        self.persist_index()
    }

    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let before = self.records.len();
        self.records.retain(|r| r.id != id);
        if self.records.len() == before {
            return Err("Unknown subscription".into());
        }
        self.manifests.remove(id);
        if let Some(path) = self.cache_path(id) {
            let _ = fs::remove_file(path);
        }
        self.persist_index()
    }

    /// Serializes a preview payload for a newly probed subscription manifest.
    pub fn describe_probe(&self, probe: &PendingProbe, english: bool) -> Value {
        let existing = self.manifests.get(&probe.manifest.id);
        describe_manifest_fields(
            &probe.manifest,
            None,
            probe.source_url.as_deref(),
            true,
            probe.manifest.ttl_sec,
            english,
            Some(probe.ticket.as_str()),
            existing.map(|m| m.version.as_str()),
        )
    }

    /// Serializes all installed subscriptions for the UI snapshot.
    pub fn describe_all(&self, english: bool) -> Vec<Value> {
        self.records
            .iter()
            .map(|rec| {
                if let Some(manifest) = self.manifests.get(&rec.id) {
                    describe_manifest_fields(
                        manifest,
                        Some(rec),
                        rec.url.as_deref(),
                        rec.enabled,
                        manifest.ttl_sec,
                        english,
                        None,
                        None,
                    )
                } else {
                    json!({
                        "id": rec.id,
                        "name": rec.id,
                        "description": "",
                        "author": null,
                        "homepage": null,
                        "version": "",
                        "url": rec.url,
                        "isLocal": rec.url.is_none(),
                        "enabled": rec.enabled,
                        "lastSyncedMs": rec.last_synced_ms,
                        "lastError": rec.last_error,
                        "lastErrorCode": rec.last_error_code,
                        "activeCount": 0,
                        "totalCount": 0,
                        "incompatibleCount": 0,
                        "rules": [],
                    })
                }
            })
            .collect()
    }
}

#[allow(clippy::too_many_arguments)]
fn describe_manifest_fields(
    manifest: &ResolvedRuleManifest,
    record: Option<&RuleSubscriptionRecord>,
    url: Option<&str>,
    enabled: bool,
    _ttl_sec: Option<u64>,
    english: bool,
    ticket: Option<&str>,
    previous_version: Option<&str>,
) -> Value {
    let mut active_count = 0usize;
    let mut incompatible_count = 0usize;
    let mut rules_json = Vec::with_capacity(manifest.items.len());

    for item in &manifest.items {
        if item.is_active() {
            active_count += 1;
        }
        if item.status != RuleSupportStatus::Supported {
            incompatible_count += 1;
        }
        let status = match item.status {
            RuleSupportStatus::Supported => "supported",
            RuleSupportStatus::UpgradeRequired => "upgrade_required",
            RuleSupportStatus::Unsupported => "unsupported",
        };
        rules_json.push(json!({
            "id": item.id,
            "name": item.name.resolve(english),
            "description": item.description.as_ref().map(|d| d.resolve(english)).unwrap_or_default(),
            "kind": item.kind.as_str(),
            "mode": item.mode.map(|m: AppCaptureMode| m.as_str()),
            "enabled": if ticket.is_some() { item.enabled_by_default && item.status == RuleSupportStatus::Supported } else { item.enabled },
            "status": status,
            "compatReason": item.compat_reason,
            "requiredVersion": item.required_version,
            "summary": item.summary(),
        }));
    }

    let mut obj = json!({
        "id": manifest.id,
        "name": manifest.name.resolve(english),
        "description": manifest.description.as_ref().map(|d| d.resolve(english)).unwrap_or_default(),
        "author": manifest.author,
        "homepage": manifest.homepage,
        "version": manifest.version,
        "url": url,
        "isLocal": url.is_none(),
        "enabled": enabled,
        "lastSyncedMs": record.and_then(|r| r.last_synced_ms),
        "lastError": record.and_then(|r| r.last_error.as_deref()),
        "lastErrorCode": record.and_then(|r| r.last_error_code.as_deref()),
        "activeCount": active_count,
        "totalCount": manifest.items.len(),
        "incompatibleCount": incompatible_count,
        "rules": rules_json,
    });
    if let (Some(t), Value::Object(map)) = (ticket, &mut obj) {
        map.insert("ticket".into(), json!(t));
        map.insert("existing".into(), json!(previous_version.is_some()));
        if let Some(prev) = previous_version {
            map.insert("previousVersion".into(), json!(prev));
        }
    }
    obj
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_official_manifest_parses_cleanly_with_zero_incompatibilities() {
        let dir = std::env::temp_dir().join("flyclip-subs-seed-test");
        let _ = fs::remove_dir_all(&dir);

        let mgr = SubscriptionManager::load_in(Some(dir.clone()));
        assert_eq!(mgr.records.len(), 1);
        assert_eq!(mgr.records[0].id, OFFICIAL_SUBSCRIPTION_ID);
        let manifest = &mgr.manifests[OFFICIAL_SUBSCRIPTION_ID];
        assert_eq!(manifest.items.len(), 11);
        assert!(
            manifest
                .items
                .iter()
                .all(|i| i.status == RuleSupportStatus::Supported && i.enabled)
        );

        let compiled = mgr.compile(&Settings::default());
        assert_eq!(compiled.active_rule_count(), 11);
        assert!(compiled.is_process_disabled("gameviewer.exe"));
        assert!(compiled.is_process_disabled("gameviewerserver.exe"));
        assert_eq!(
            compiled.resolve_process_mode("excel.exe"),
            Some(AppCaptureMode::PureUia)
        );
        assert_eq!(
            compiled.resolve_process_mode("winword.exe"),
            Some(AppCaptureMode::PureUia)
        );
        assert_eq!(
            compiled.clipboard_policy_for_process("acrobat.exe"),
            (Some(135), true)
        );
        assert_eq!(
            compiled.clipboard_policy_for_process("herdr-app.exe"),
            (None, false)
        );
        let mintty_policy = compiled.action_policy_for_process("mintty.exe");
        assert_eq!(
            mintty_policy.copy_shortcut,
            flyclip_core::manifest::CopyShortcut::CtrlInsert
        );
        assert_eq!(
            mintty_policy.paste_shortcut,
            flyclip_core::manifest::PasteShortcut::ShiftInsert
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn startup_sync_bypasses_ttl_while_focus_sync_respects_ttl() {
        let dir = std::env::temp_dir().join("flyclip-subs-startup-sync-test");
        let _ = fs::remove_dir_all(&dir);

        let mut mgr = SubscriptionManager::load_in(Some(dir.clone()));
        mgr.records[0].last_synced_ms = Some(now_ms());
        assert!(mgr.sync_targets("", false).is_empty());
        assert_eq!(mgr.sync_targets("@startup", false).len(), 1);
        assert_eq!(mgr.sync_targets("", true).len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleted_official_subscription_stays_deleted_across_reloads() {
        let dir = std::env::temp_dir().join("flyclip-subs-delete-test");
        let _ = fs::remove_dir_all(&dir);

        let mut mgr = SubscriptionManager::load_in(Some(dir.clone()));
        mgr.remove(OFFICIAL_SUBSCRIPTION_ID).unwrap();

        let reloaded = SubscriptionManager::load_in(Some(dir.clone()));
        assert!(reloaded.records.is_empty());
        assert_eq!(
            reloaded.compile(&Settings::default()).active_rule_count(),
            0
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn toggle_rule_and_preserve_cache_on_upgrade_required_sync_error() {
        let dir = std::env::temp_dir().join("flyclip-subs-toggle-test");
        let _ = fs::remove_dir_all(&dir);

        let mut mgr = SubscriptionManager::load_in(Some(dir.clone()));
        mgr.set_rule_enabled(OFFICIAL_SUBSCRIPTION_ID, "herdr-terminal", false)
            .unwrap();
        let compiled = mgr.compile(&Settings::default());
        assert_eq!(compiled.active_rule_count(), 10);
        assert_eq!(
            compiled.clipboard_policy_for_process("herdr-app.exe"),
            (None, true)
        );

        mgr.apply_sync_updates(vec![SyncUpdate {
            id: OFFICIAL_SUBSCRIPTION_ID.into(),
            outcome: Err(RuleFetchError {
                code: "UPGRADE_REQUIRED",
                message: "Rule format v2 requires newer FlyClip".into(),
            }),
        }]);

        let reloaded = SubscriptionManager::load_in(Some(dir.clone()));
        assert_eq!(
            reloaded.records[0].last_error_code.as_deref(),
            Some("UPGRADE_REQUIRED")
        );
        // Existing healthy cached rules continue working despite remote v2 error.
        assert_eq!(
            reloaded.compile(&Settings::default()).active_rule_count(),
            10
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn deep_link_and_candidate_mirror_order() {
        let url = normalize_subscription_input(
            "flyclip://subscribe-rules?url=https%3A%2F%2Fraw.githubusercontent.com%2Fflyclip-app%2Fflyclip-rules%2Fmain%2Frules%2Fofficial.json",
        )
        .unwrap();
        assert_eq!(url, OFFICIAL_RULES_URL);

        let mirror_order = candidate_urls(&url, "mirror");
        assert!(mirror_order[0].starts_with("https://gh-proxy.com/"));
        assert!(mirror_order[1].starts_with("https://gh-proxy.org/"));
        assert_eq!(mirror_order[2], OFFICIAL_RULES_URL);

        let official_order = candidate_urls(&url, "official");
        assert_eq!(official_order[0], OFFICIAL_RULES_URL);
        assert!(official_order[1].starts_with("https://gh-proxy.com/"));
    }
}
