# 02. PTY 跨平台抽象與事件迴圈規格 (PTY & Event Loop)

## 1. 跨平台 PTY 架構

透過 `portable-pty` 實現統一的作業系統底層終端抽象：
- **Windows**：調用 Windows ConPTY API (`CreatePseudoConsole`)，由系統核心負責虛擬終端轉譯。
- **macOS / Linux**：調用 POSIX `openpty()` / `forkpty()`，配置 `termios` 模式與信號捕捉 (`SIGWINCH`)。

```mermaid
graph LR
    subgraph "OS Kernel"
        ConPTY["Windows ConPTY"]
        PosixPTY["Unix /dev/pts (openpty)"]
    end

    subgraph "skterm-core::pty"
        PtyWrapper["PtySystem Wrapper"]
        ReaderThread["PtyReader (Background Thread)"]
        Writer["PtyProcess::write_all (caller thread)"]
    end

    subgraph "Terminal Core & UI"
        VTE["vte::Parser / ScreenGrid"]
        EventLoop["winit Event Loop"]
    end

    ConPTY --- PtyWrapper
    PosixPTY --- PtyWrapper
    PtyWrapper --> ReaderThread
    ReaderThread -->|Bounded queue and wakeup| EventLoop
    EventLoop -->|poll_pty| VTE
    EventLoop -->|Synchronous input| Writer
    VTE -->|Protocol replies| Writer
    Writer --> PtyWrapper
```

---

`PtyWakeup` 和 `about_to_wait` 共用 `TerminalSession::poll_output`。每個 reader 最多排隊 256 筆事件、每次讀取最多 64 KiB；每個終端讀到約 4 MiB 後讓出，餘量會重新觸發喚醒。此門檻並非整個 UI 的時間上限。鍵盤與 IME 寫入後會試讀該窗格以縮短回顯延遲；所有入口共用輸出後的通知、剪貼簿政策、狀態更新與重繪判斷。

## 2. 視窗尺寸變更 (Resize Handling)
當 UI 視窗尺寸改變時：
1. 計算新網格尺寸：`cols = floor(width / cell_width)`, `rows = floor(height / cell_height)`。
2. 更新儲存格像素尺寸。行列改變時先執行 `grid.resize(rows, cols)` 與 Reflow。
3. 行列或像素尺寸改變時發送 `PtySize { rows, cols, pixel_width, pixel_height }` 至 PTY。Unix 使用 `TIOCSWINSZ`；Windows 更新 ConPTY 緩衝區尺寸。

---

## 3. 閒置事件迴圈調度
- `ControlFlow::WaitUntil` 使用重繪、動畫、解除遮蔽、設定檔寫入等工作中最早的期限；側邊欄開啟時另安排 Agent 掃描。
- 每秒安排一次子程序存活檢查作為後備，避免子程序已退出但其他程序仍持有 PTY 時無法清理。不保證閒置 CPU 恆為零。

---

## 4. Shell 啟動環境與工作目錄繼承 (Login Shell & CWD Inheritance)
- **macOS Login Shell 環境變數初始化**：
  - 在 macOS 從 Finder / Dock 啟動 `.app` 時，自動以 Login Shell（如 `/bin/zsh -l`）啟動並注入 `TERM=xterm-256color`、`COLORTERM=truecolor`、`LANG` 等環境變數，確保使用者於 `~/.zprofile` / `~/.zshrc` 設定之 Homebrew、Rust Cargo、NVM 等 `PATH` 完整載入。
- **工作目錄自動繼承 (CWD Inheritance)**：
  - 新增分頁（`Cmd + T`）或切分窗格（`Cmd + D` / `Cmd + Shift + D`）時，優先讀取當前焦點窗格的 `OSC 7` 工作目錄或透過系統行程表查詢子 Shell 當前 CWD，自動於該目錄下啟動新 Shell。
