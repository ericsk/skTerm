# 08. 相容性測試與效能驗證規格 (Testing & Compatibility)

## 1. 自動化測試體系 (`cargo test --workspace --all-targets --locked`)
- 各平台測試數與通過狀態以當次 CI 的 `Run Tests` 為準。
  - **`skterm-core`**：
    - `ScreenGrid` 雙緩衝切換、歷史滾動、字元寫入、動態 Reflow（保留 Hard Prompt 行與窗格分割保護）。
    - **零配置行回收池 (`row_recycling`)**：驗證 `scroll_up`、`DECSTBM` 區域滾動、`IL`/`DL` 插入刪除行及無 scrollback 模式下的 `Row` 緩衝區循環重用與背景色填充。
    - `vte` 解析器各跳脫序列（CSI, OSC, SGR, DECSTBM, DEC Private Modes）與 zsh `PROMPT_SP` 清空畫面相容性 (`test_vt_zsh_prompt_sp_clear`)。
    - 全緩衝區搜尋 (`search_scrollback_and_screen`)、`Cmd+K` 清空 (`clear_scrollback_and_screen`)、OSC 8 與純文字 URL 自動偵測、前景行程與 OSC 7 CWD 查詢 (`foreground_process`)。
  - **`skterm-gui`**：
    - BSP 窗格切分、最大化縮放 (`Pane Zoom`)、分隔線拖曳調整 (`Splitter Drag`)、分頁拖曳排序與直達索引 (`Cmd/Ctrl + 1~9`)。
    - **智慧分頁標題 (`tab_title`)**：驗證前景程式顯示、路徑縮寫、隱藏目錄首字元保留與家目錄 `~` 邊界處理。
    - **原子化設定檔並發寫入 (`config_persistence`)**：多執行緒高頻並發寫入與讀取驗證，確保絕不出現半成品檔案或損毀 TOML。
    - 跨平台視窗圖示與 Linux Wayland/X11 `app_id`/`WM_CLASS` 設定、捲軸拖曳互動。
  - **`skterm-render`**：
    - **全域 AI 面板幾何與點擊判定 (`agent_panel`)**：針對 `AgentPanelLayout` 單一來源座標、頂部與分頁列齊高、拖曳把手、按鈕與卡片點擊區域的嚴密測試。
    - **智慧字體與字重選擇 (`atlas`)**：驗證多樣式字型家族中的 Bold/Italic/Regular 精準匹配與寬度變體過濾。
    - 程序化無縫框線與半高方塊 (`box_drawing`)、捲軸幾何 (`ScrollbarMetrics`) 與 CJK 字型光柵化測試 (`test_cjk_font`)。
- **跨平台 CI 自動化驗證 (GitHub Actions)**：
  - Matrix 矩陣涵蓋 **macOS (`macos-latest`)**、**Ubuntu Linux (`ubuntu-latest`)** 與 **Windows (`windows-latest`)**。

---

## 2. 迴歸與硬體驗證

- 無視窗測試涵蓋放大切換、失效 Agent 卡片、切割失敗不寫入、保留選取的分頁、設定重載、圖片快取鍵與 placeholder 合併。
- CI 使用 `-- --show-output`。`GPU readback verified` 表示像素已實際讀回；沒有可用 adapter 或裝置時測試會提早返回，顯示 `Skipping ... GPU check`。只看通過總數無法辨識硬體覆蓋。
- 在有 GPU 的機器可個別執行 `cargo test -p skterm-render --lib renderer::images::tests -- --nocapture`。另以兩個窗格各顯示不同首張圖片，驗證切換分頁、單邊動畫更新與終端重設後不會取錯圖片。

## 3. 效能基準與輸入延遲

Release 使用 `lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = "debuginfo"`。`cargo run --release --example benchmark -p skterm-app` 測量無視窗的 `feed_bytes` 吞吐量，不含 PTY、事件迴圈或 GPU。

在 macOS / Linux 執行 `SKTERM_PERF=120 RUST_LOG=info cargo run --release -p skterm-app`，可同時查看 renderer 的幀時間平均值與下列每視窗、每批樣本的 p50 / p95 / p99（微秒）。不設定 `SKTERM_PERF` 即停用。PTY 指標的樣本數預設為 120，最多 4096。

| 指標 | 範圍 |
| --- | --- |
| `pty_poll` | 有新資料的輪詢時間，含取出資料、VT 解析和同步協定回覆。一般喚醒輪詢整個工作區，按鍵後的快速路徑只輪詢目標窗格。 |
| `pty_write` | 使用者按鍵、IME 提交或貼上的同步 PTY 寫入時間。 |
| `input_to_output_frame` | 從寫入開始到同一窗格觀測到新輸出且畫面成功提交。多筆輸入共用一幀時以最早的輸入起算，超過兩秒的等待不採計。這是近似值：無法排除同窗格的非回顯輸出，也不代表螢幕實際發光的時間。 |

比較時固定視窗大小、字型、螢幕更新率與樣本數，分別測單窗格、四個窗格持續輸出、背景分頁輸出及大量貼上。一起檢查吞吐量、尾端延遲和停止輸出後的最後一幀，再決定是否改變讀寫排程。計時器只記錄數量、時間和待處理的窗格 ID，不保留終端文字或剪貼簿內容。
