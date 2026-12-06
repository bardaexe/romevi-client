import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "遊戲內工具列",
    justStarted: "剛開始",
    minutes: "{minutes} 分鐘",
    hours: "{hours} 小時 {minutes} 分鐘",
    showLauncher: "顯示啟動器",
    stop: "停止",
    stopping: "正在停止…",
    hint: "按 Ctrl+Shift+H 隱藏或顯示這個工具列。",
    hintNoKey: "另一個程式正在使用 Ctrl+Shift+H，所以現在無法用它隱藏工具列。",
  },
  settings: {
    label: "遊戲內工具列",
    hint: "遊戲時在螢幕頂端顯示一條細工具列：建置版本、遊玩時間、「顯示啟動器」和「停止」。只在遊戲位於最前面時顯示，按 Ctrl+Shift+H 可隱藏。",
  },
} satisfies Translation<typeof en>
