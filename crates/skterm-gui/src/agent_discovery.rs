//! Identify agents independently of BSP layout and assemble sidebar rows from
//! borrowed terminals. Nothing in this module handles input or draws the UI.

use crate::layout::{PaneId, TabId, Workspace};
use skterm_core::Terminal;
use skterm_render::AgentSidebarItem;

impl Workspace {
    /// Collect stable owner IDs alongside the card content in display order.
    pub fn scan_ai_agents(&self, cache: &mut ProcessTreeCache) -> Vec<AgentSidebarItem> {
        cache.refresh_if_needed();
        let mut items = Vec::new();
        let mut leaves = Vec::new();
        for (tab_idx, tab) in self.tabs.iter().enumerate() {
            leaves.clear();
            tab.root.collect_leaves(&mut leaves);
            for &(pane_id, terminal) in &leaves {
                let pane = PaneSummary {
                    tab_id: tab.id,
                    tab_idx,
                    pane_id,
                    is_focused: tab_idx == self.active_tab_idx && tab.active_pane_id == pane_id,
                    terminal,
                };
                if let Some(item) = pane.sidebar_item(cache) {
                    items.push(item);
                }
            }
        }
        items
    }
}

struct PaneSummary<'a> {
    tab_id: TabId,
    tab_idx: usize,
    pane_id: PaneId,
    is_focused: bool,
    terminal: &'a Terminal,
}

impl PaneSummary<'_> {
    fn sidebar_item(self, cache: &mut ProcessTreeCache) -> Option<AgentSidebarItem> {
        let Self {
            tab_id,
            tab_idx,
            pane_id,
            is_focused,
            terminal,
        } = self;
        let shell_pid = terminal.process_id();
        let (agent_pid, agent_name) = cache.detect_agent(terminal, shell_pid)?;
        let osc_status = terminal.active_program_status();
        let mut project_name = if agent_pid > 0 {
            cache.get_project_name(agent_pid)
        } else if let Some(spid) = shell_pid {
            cache.get_project_name(spid)
        } else {
            "workspace".to_string()
        };
        if project_name == "workspace" {
            if let Some(cwd) = terminal.current_working_directory() {
                if let Some(name) = std::path::Path::new(&cwd)
                    .file_name()
                    .and_then(|s| s.to_str())
                {
                    if !name.is_empty() {
                        project_name = name.to_string();
                    }
                }
            }
        }

        let location_label = format!("Tab {} · #{}", tab_idx + 1, pane_id);
        let osc7501_title = osc_status
            .and_then(|r| r.title.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let title_summary = if let Some(custom) = terminal
            .custom_label
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            custom.to_string()
        } else if let Some(osc_t) = osc7501_title {
            osc_t.to_string()
        } else if terminal.state.title != "skTerm" && !terminal.state.title.is_empty() {
            terminal.state.title.clone()
        } else {
            "Double-click to name...".to_string()
        };

        let (status, status_message, is_active_output) = if let Some(rec) = osc_status {
            let st = skterm_render::AgentStatus::from_program_status(rec);
            let msg = rec
                .msg
                .clone()
                .or_else(|| rec.progress.map(|p| format!("{} ({p}%)", st.label())));
            let active = rec.state == skterm_core::ProgramStatusState::Working;
            (st, msg, active)
        } else {
            (
                skterm_render::AgentStatus::Idle,
                None,
                terminal.is_active_output(),
            )
        };

        Some(AgentSidebarItem {
            tab_id,
            pane_id,
            agent_name,
            project_name,
            location_label,
            title_summary,
            is_active_output,
            is_focused,
            status,
            status_message,
        })
    }
}

impl ProcessTreeCache {
    fn detect_agent(&self, terminal: &Terminal, shell_pid: Option<u32>) -> Option<(u32, String)> {
        let mut found_agent: Option<(u32, String)> = None;

        if let Some(spid) = shell_pid {
            if let Some((agent_pid, name)) = self.find_agent_descendant(spid) {
                found_agent = Some((agent_pid, name.to_string()));
            }
        }

        // Also check the PTY's foreground process group leader in case a wrapper
        // script re-parented the agent process while keeping it in the foreground.
        if found_agent.is_none() {
            if let Some(fg_pid) = terminal.foreground_process_group_id() {
                if Some(fg_pid) != shell_pid {
                    if let Some((agent_pid, name)) = self.find_agent_descendant(fg_pid) {
                        found_agent = Some((agent_pid, name.to_string()));
                    }
                }
            }
        }

        if found_agent.is_none() {
            if let Some(fg_name) = terminal.foreground_process_name() {
                if let Some(name) = ProcessTreeCache::match_agent_command(&fg_name) {
                    let pid = terminal
                        .foreground_process_group_id()
                        .or(shell_pid)
                        .unwrap_or(0);
                    found_agent = Some((pid, name.to_string()));
                }
            }
        }

        let osc_status = terminal.active_program_status();

        if found_agent.is_none() {
            if let Some(rec) = osc_status {
                if let Some(ref app) = rec.app {
                    let pid = terminal
                        .foreground_process_group_id()
                        .or(shell_pid)
                        .unwrap_or(0);
                    found_agent = Some((pid, osc7501_app_to_agent_name(app)));
                }
            }
        }

        if found_agent.is_none() {
            let title_lower = terminal.state.title.to_lowercase();
            if title_lower.contains("jetski") {
                let pid = shell_pid.unwrap_or(0);
                found_agent = Some((pid, "Jetski".to_string()));
            } else if title_lower.contains("antigravity") || title_lower.contains("agy") {
                let pid = shell_pid.unwrap_or(0);
                found_agent = Some((pid, "Antigravity CLI".to_string()));
            } else if title_lower.contains("claude") {
                let pid = shell_pid.unwrap_or(0);
                found_agent = Some((pid, "Claude Code".to_string()));
            } else if title_lower.contains("gemini") {
                let pid = shell_pid.unwrap_or(0);
                found_agent = Some((pid, "Gemini CLI".to_string()));
            } else if title_lower.contains("aider") {
                let pid = shell_pid.unwrap_or(0);
                found_agent = Some((pid, "Aider".to_string()));
            } else if title_lower.contains("codex") {
                let pid = shell_pid.unwrap_or(0);
                found_agent = Some((pid, "Codex CLI".to_string()));
            } else if osc_status.is_some() {
                let pid = terminal
                    .foreground_process_group_id()
                    .or(shell_pid)
                    .unwrap_or(0);
                let fallback_name = terminal
                    .foreground_process_name()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| "AI Agent".to_string());
                found_agent = Some((pid, fallback_name));
            }
        }

        found_agent
    }
}

/// Map an `OSC 7501` `app=...` identifier to its canonical display name in the AI Agents sidebar.
pub fn osc7501_app_to_agent_name(app: &str) -> String {
    match app.trim().to_ascii_lowercase().as_str() {
        "agy" | "antigravity" | "antigravity-cli" => "Antigravity CLI".to_string(),
        "jetski" => "Jetski".to_string(),
        "claude" | "claude-code" => "Claude Code".to_string(),
        "gemini" | "gemini-cli" => "Gemini CLI".to_string(),
        "codex" | "codex-cli" => "Codex CLI".to_string(),
        "aider" => "Aider".to_string(),
        other if !other.is_empty() => {
            if let Some(brand) = ProcessTreeCache::match_agent_command(other) {
                brand.to_string()
            } else {
                app.trim().to_string()
            }
        }
        _ => "AI Agent".to_string(),
    }
}

/// Choose the default CLI command sent when clicking `+ New` in the AI Agents sidebar.
pub fn default_new_agent_command() -> &'static [u8] {
    fn in_path(bin: &str) -> bool {
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                if dir.join(bin).is_file() {
                    return true;
                }
            }
        }
        false
    }

    if in_path("agy") {
        b"agy\r"
    } else if in_path("jetski")
        || std::path::Path::new("/google/bin/releases/jetski-devs/tools/cli").exists()
    {
        b"jetski\r"
    } else if in_path("claude") {
        b"claude\r"
    } else if in_path("gemini")
        || std::path::Path::new("/google/bin/releases/gemini-cli/tools/gemini").exists()
    {
        b"gemini\r"
    } else if in_path("codex") {
        b"codex\r"
    } else if in_path("aider") {
        b"aider\r"
    } else {
        b"agy\r"
    }
}

/// Parent PID -> its child `(pid, process name)` pairs, shared with the
/// background refresh thread that repopulates the tree off the UI thread.
type ChildrenMap =
    std::sync::Arc<std::sync::Mutex<std::collections::HashMap<u32, Vec<(u32, String)>>>>;

/// Cached system process tree and CWD lookups for low-overhead AI Agent discovery.
pub struct ProcessTreeCache {
    last_refresh: Option<std::time::Instant>,
    children_map: ChildrenMap,
    #[allow(dead_code)]
    is_refreshing: std::sync::Arc<std::sync::atomic::AtomicBool>,
    cwd_cache: std::collections::HashMap<u32, String>,
}

impl Default for ProcessTreeCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
fn linux_child_pids(pid: u32) -> Option<Vec<u32>> {
    let task_dir = std::fs::read_dir(format!("/proc/{}/task", pid)).ok()?;
    let mut children = Vec::new();
    let mut any_children_file = false;
    for entry in task_dir.flatten() {
        let children_path = entry.path().join("children");
        if let Ok(content) = std::fs::read_to_string(&children_path) {
            any_children_file = true;
            for tok in content.split_whitespace() {
                if let Ok(cpid) = tok.parse::<u32>() {
                    if !children.contains(&cpid) {
                        children.push(cpid);
                    }
                }
            }
        }
    }
    if any_children_file {
        Some(children)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn linux_match_process(pid: u32) -> Option<&'static str> {
    if let Ok(bytes) = std::fs::read(format!("/proc/{}/cmdline", pid)) {
        if !bytes.is_empty() {
            let s = String::from_utf8_lossy(&bytes);
            let cmd = s
                .split('\0')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            if let Some(agent) = ProcessTreeCache::match_agent_command(&cmd) {
                return Some(agent);
            }
        }
    }
    if let Ok(exe) = std::fs::read_link(format!("/proc/{}/exe", pid)) {
        let exe_str = exe.to_string_lossy();
        let clean_exe = exe_str.strip_suffix(" (deleted)").unwrap_or(&exe_str);
        if let Some(agent) = ProcessTreeCache::match_agent_command(clean_exe) {
            return Some(agent);
        }
    }
    if let Ok(comm) = std::fs::read_to_string(format!("/proc/{}/comm", pid)) {
        if let Some(agent) = ProcessTreeCache::match_agent_command(comm.trim()) {
            return Some(agent);
        }
    }
    None
}

impl ProcessTreeCache {
    pub fn new() -> Self {
        Self {
            last_refresh: None,
            children_map: std::sync::Arc::new(std::sync::Mutex::new(
                std::collections::HashMap::new(),
            )),
            is_refreshing: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            cwd_cache: std::collections::HashMap::new(),
        }
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    fn collect_ps_children_map() -> std::collections::HashMap<u32, Vec<(u32, String)>> {
        let mut new_map: std::collections::HashMap<u32, Vec<(u32, String)>> =
            std::collections::HashMap::new();
        if let Ok(output) = std::process::Command::new("ps")
            .args(["-ax", "-o", "pid=,ppid=,args="])
            .output()
        {
            if let Ok(text) = String::from_utf8(output.stdout) {
                for line in text.lines() {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 3 {
                        if let (Ok(pid), Ok(ppid)) =
                            (parts[0].parse::<u32>(), parts[1].parse::<u32>())
                        {
                            let cmd_line = parts[2..].join(" ").to_lowercase();
                            new_map.entry(ppid).or_default().push((pid, cmd_line));
                        }
                    }
                }
            }
        }
        new_map
    }

    pub fn refresh_if_needed(&mut self) {
        if let Some(last) = self.last_refresh {
            if last.elapsed() < std::time::Duration::from_millis(1200) {
                return;
            }
        }
        let is_first_refresh = self.last_refresh.is_none();
        self.last_refresh = Some(std::time::Instant::now());
        self.cwd_cache.clear();

        // On Linux, `find_agent_descendant` walks `/proc/<pid>/task/*/children` directly
        // in microseconds without spawning `ps` or touching unrelated system processes;
        // on Windows, `is_first_refresh` is unused as well.
        #[cfg(not(all(unix, not(target_os = "linux"))))]
        {
            let _ = is_first_refresh;
        }

        #[cfg(all(unix, not(target_os = "linux")))]
        {
            // Populate synchronously on the very first refresh when opening the sidebar
            // so the initial frame immediately shows running agents.
            if is_first_refresh {
                let new_map = Self::collect_ps_children_map();
                if let Ok(mut guard) = self.children_map.lock() {
                    *guard = new_map;
                }
                return;
            }

            if self
                .is_refreshing
                .compare_exchange(
                    false,
                    true,
                    std::sync::atomic::Ordering::SeqCst,
                    std::sync::atomic::Ordering::SeqCst,
                )
                .is_err()
            {
                return;
            }

            let map_arc = self.children_map.clone();
            let flag_arc = self.is_refreshing.clone();

            std::thread::spawn(move || {
                let new_map = Self::collect_ps_children_map();
                if let Ok(mut guard) = map_arc.lock() {
                    *guard = new_map;
                }
                flag_arc.store(false, std::sync::atomic::Ordering::SeqCst);
            });
        }
    }

    pub fn match_agent_command(cmd_line: &str) -> Option<&'static str> {
        let lower = cmd_line.trim().to_lowercase();
        if lower.is_empty() {
            return None;
        }

        // Exclude background daemons, sidecars, MCP helper servers, and telemetry/install scripts.
        if lower.contains("jetski-hub-server")
            || lower.contains("/cmd/hub/server/")
            || lower.contains("jetski-sidecar")
            || lower.contains("install_jetski")
            || lower.contains("install-jetski")
            || lower.contains("gemini_api_proxy")
            || lower.contains("launch_mcp_server")
            || lower.contains("mcp_server")
            || lower.contains("/crudd/log_usage")
        {
            return None;
        }

        for raw_token in lower.split_whitespace() {
            let token = raw_token.trim_matches(|c: char| c == '"' || c == '\'');
            if token.is_empty() {
                continue;
            }

            // Skip leading KEY=VALUE environment assignments (e.g. `NODE_OPTIONS=... claude`).
            if !token.starts_with('-') && token.contains('=') && !token.starts_with('/') {
                continue;
            }

            // Check explicit agent flags (e.g. `--app_data_dir=jetski` passed by Jetski SAR wrapper).
            if token == "--app_data_dir=jetski" || token.starts_with("--app_data_dir=jetski/") {
                return Some("Jetski");
            }
            if token == "--app_data_dir=antigravity"
                || token == "--app_data_dir=agy"
                || token.starts_with("--app_data_dir=antigravity/")
                || token.starts_with("--app_data_dir=agy/")
            {
                return Some("Antigravity CLI");
            }

            // Check known path patterns for SAR / runfiles / npm / node_modules / release wrappers.
            if token.contains("/jetski/cmd/cli/")
                || token.contains("/jetski/cli/")
                || token.contains("/jetski-devs/tools/")
            {
                return Some("Jetski");
            }
            if token.contains("/antigravity/cmd/cli/")
                || token.contains("/antigravity/cli/")
                || token.contains("/antigravity-devs/tools/")
                || token.contains("@google/antigravity")
            {
                return Some("Antigravity CLI");
            }
            if token.contains("@anthropic-ai/claude-code")
                || token.contains("/claude-code/")
                || token.contains("/.claude/local/")
            {
                return Some("Claude Code");
            }
            if token.contains("@google/gemini-cli")
                || token.contains("/google_gemini_cli/")
                || token.contains("/gemini-cli/tools/gemini")
                || token.contains("/sar.gemini.")
            {
                return Some("Gemini CLI");
            }
            if token.contains("@openai/codex") {
                return Some("Codex CLI");
            }

            let base = std::path::Path::new(token)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(token);
            let base = base
                .strip_suffix(".exe")
                .or_else(|| base.strip_suffix(".cmd"))
                .or_else(|| base.strip_suffix(".js"))
                .or_else(|| base.strip_suffix(".mjs"))
                .or_else(|| base.strip_suffix(".py"))
                .unwrap_or(base);

            if base == "jetski" || base == "jetski-cli" {
                return Some("Jetski");
            } else if base == "agy" || base == "antigravity" || base == "antigravity-cli" {
                return Some("Antigravity CLI");
            } else if base == "claude" || base == "claude-code" {
                return Some("Claude Code");
            } else if base == "gemini" || base == "gemini-cli" || base == "gemini_impl" {
                return Some("Gemini CLI");
            } else if base == "aider" || base == "aider-chat" {
                return Some("Aider");
            } else if base == "codex" || base == "codex-cli" {
                return Some("Codex CLI");
            }

            // Skip flags (e.g. `-e`, `--no-warnings`, `-m`, `-l`, `-c`).
            if token.starts_with('-') {
                continue;
            }

            // Allow transparent wrappers, shells, and language runtimes to continue
            // scanning the next token (the script or module being executed).
            let is_wrapper_or_runtime = matches!(
                base,
                "sh" | "bash"
                    | "zsh"
                    | "fish"
                    | "dash"
                    | "ksh"
                    | "env"
                    | "sudo"
                    | "nohup"
                    | "nice"
                    | "time"
                    | "caffeinate"
                    | "setsid"
                    | "node"
                    | "nodejs"
                    | "bun"
                    | "deno"
                    | "tsx"
                    | "npx"
                    | "pnpx"
                    | "bunx"
                    | "python"
                    | "python2"
                    | "python3"
                    | "uv"
                    | "uvx"
                    | "pipx"
                    | "cli"
                    | "cli_internal"
            ) || base.starts_with("python3.");

            if !is_wrapper_or_runtime {
                // First non-wrapper executable was not an agent (e.g. `grep jetski`, `vim claude.md`,
                // `git checkout gemini`); stop so positional arguments do not false-positive.
                return None;
            }
        }
        None
    }

    /// Search `root_pid` and its descendant processes for a known AI Agent CLI.
    pub fn find_agent_descendant(&self, root_pid: u32) -> Option<(u32, &'static str)> {
        #[cfg(target_os = "linux")]
        {
            let mut queue = std::collections::VecDeque::new();
            queue.push_back(root_pid);
            let mut visited = std::collections::HashSet::new();
            visited.insert(root_pid);

            while let Some(curr_pid) = queue.pop_front() {
                if visited.len() > 128 {
                    break;
                }
                if let Some(agent_name) = linux_match_process(curr_pid) {
                    return Some((curr_pid, agent_name));
                }
                if let Some(children) = linux_child_pids(curr_pid) {
                    for child_pid in children {
                        if visited.insert(child_pid) {
                            queue.push_back(child_pid);
                        }
                    }
                }
            }
        }

        let guard = self.children_map.lock().ok()?;
        if guard.is_empty() {
            return None;
        }
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(root_pid);
        let mut visited = std::collections::HashSet::new();
        visited.insert(root_pid);

        while let Some(curr_pid) = queue.pop_front() {
            if let Some(children) = guard.get(&curr_pid) {
                for (child_pid, cmd_line) in children {
                    if !visited.insert(*child_pid) {
                        continue;
                    }
                    if let Some(agent_name) = Self::match_agent_command(cmd_line) {
                        return Some((*child_pid, agent_name));
                    }
                    queue.push_back(*child_pid);
                }
            }
        }
        None
    }

    pub fn get_project_name(&mut self, pid: u32) -> String {
        if pid == 0 {
            return "workspace".to_string();
        }
        if let Some(cached) = self.cwd_cache.get(&pid) {
            return cached.clone();
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(path) = std::fs::read_link(format!("/proc/{}/cwd", pid)) {
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    let name_str = name.to_string();
                    self.cwd_cache.insert(pid, name_str.clone());
                    return name_str;
                }
            }
        }
        #[cfg(target_os = "macos")]
        {
            if let Some(path_str) = skterm_core::process_cwd(pid as i32) {
                let name = std::path::Path::new(&path_str)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&path_str)
                    .to_string();
                if !name.is_empty() {
                    self.cwd_cache.insert(pid, name.clone());
                    return name;
                }
            }
            if let Ok(output) = std::process::Command::new("lsof")
                .args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
                .output()
            {
                if let Ok(text) = String::from_utf8(output.stdout) {
                    for line in text.lines() {
                        if let Some(path_str) = line.strip_prefix('n') {
                            let name = std::path::Path::new(path_str)
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or(path_str)
                                .to_string();
                            self.cwd_cache.insert(pid, name.clone());
                            return name;
                        }
                    }
                }
            }
        }
        // Cache fallback so we never repeatedly run failing lookups on every frame
        self.cwd_cache.insert(pid, "workspace".to_string());
        "workspace".to_string()
    }
}
