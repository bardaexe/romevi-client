import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "游戏内工具栏",
    justStarted: "刚开始",
    minutes: "{minutes} 分钟",
    hours: "{hours} 小时 {minutes} 分钟",
    showLauncher: "显示启动器",
    stop: "停止",
    stopping: "正在停止…",
    hint: "按 Ctrl+Shift+H 隐藏或显示这个工具栏。",
    hintNoKey: "另一个程序正在使用 Ctrl+Shift+H，所以现在无法用它隐藏工具栏。",
  },
  settings: {
    label: "游戏内工具栏",
    hint: "游戏时在屏幕顶部显示一条细工具栏：构建版本、游玩时间、“显示启动器”和“停止”。只在游戏位于最前面时显示，按 Ctrl+Shift+H 可隐藏。",
  },
} satisfies Translation<typeof en>
