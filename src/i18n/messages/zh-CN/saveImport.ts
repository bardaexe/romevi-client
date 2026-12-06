import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "存档 ZIP…",
    folder: "Xbox 存档文件夹…",
    backups: "备份",
  },
  pick: "选择 Xbox 存档文件夹",
  title: "从 Xbox 存档文件夹导入",
  description: "选择要复制到此构建版本存档中的存档位。VILauncher 只读取你选择的文件夹，不会下载或解密任何内容。",
  reading: "正在读取文件夹",
  empty: "此文件夹没有可以导入的存档位。",
  slots: "存档位",
  replaces: "将替换此构建版本的同名存档位",
  skipped: {"other": "{count} 个存档位无法导入"},
  reasons: {
    missing: "它的文件不在这台电脑上，可能只在云端：在 Xbox 应用中启动一次游戏即可下载。",
    damaged: "它的文件已损坏。",
    unsupported: "它的名称无法用于此构建版本的存档。",
  },
  choose: {"other": "导入 {count} 个存档位"},
  confirm: "VILauncher 会先把此构建版本当前的存档保留为备份“{backup}”。你随时可以在“备份”中还原。",
  confirmNone: "此构建版本还没有存档，因此无需备份。",
  replacing: {"other": "{count} 个同名存档位将被替换。"},
  importNow: "导入",
  imported: {"other": "已导入 {count} 个存档位"},
  kept: "你之前的存档已保留为“{backup}”。",
  restore: "还原",
  backupName: {
    import: "导入前，{time}",
    restore: "还原前，{time}",
  },
  backups: {
    title: "存档备份",
    description: "此构建版本的存档在被导入或还原替换之前保留的副本。",
    empty: "还没有备份。在任何内容替换此构建版本的存档之前，VILauncher 都会先备份一份。",
    confirm: "要把“{name}”还原为此构建版本的存档吗？你当前的存档会先保留为备份。",
    restored: "已还原备份",
  },
} satisfies Translation<typeof en>
