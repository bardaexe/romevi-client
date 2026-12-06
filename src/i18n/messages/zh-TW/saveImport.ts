import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "存檔 ZIP…",
    folder: "Xbox 存檔資料夾…",
    backups: "備份",
  },
  pick: "選擇 Xbox 存檔資料夾",
  title: "從 Xbox 存檔資料夾匯入",
  description: "選擇要複製到這個建置版本存檔的欄位。VILauncher 只會讀取你選的資料夾，不會下載或解密任何東西。",
  reading: "正在讀取資料夾",
  empty: "這個資料夾沒有可以匯入的欄位。",
  slots: "存檔欄位",
  replaces: "會取代這個建置版本的同名欄位",
  skipped: {"other": "{count} 個欄位無法匯入"},
  reasons: {
    missing: "它的檔案不在這台電腦上，可能只存在雲端：在 Xbox app 中啟動遊戲一次即可下載。",
    damaged: "它的檔案已損壞。",
    unsupported: "它的名稱無法用在這個建置版本的存檔中。",
  },
  choose: {"other": "匯入 {count} 個欄位"},
  confirm: "VILauncher 會先把這個建置版本目前的存檔保留為備份「{backup}」。你隨時可以從「備份」還原。",
  confirmNone: "這個建置版本還沒有存檔，所以不需要備份。",
  replacing: {"other": "{count} 個同名欄位會被取代。"},
  importNow: "匯入",
  imported: {"other": "已匯入 {count} 個欄位"},
  kept: "你先前的存檔已保留為「{backup}」。",
  restore: "還原",
  backupName: {
    import: "匯入前，{time}",
    restore: "還原前，{time}",
  },
  backups: {
    title: "存檔備份",
    description: "這個建置版本的存檔在被匯入或還原取代前所保留的副本。",
    empty: "還沒有備份。在任何東西取代這個建置版本的存檔前，VILauncher 都會先備份一份。",
    confirm: "要把「{name}」還原為這個建置版本的存檔嗎？你目前的存檔會先保留為備份。",
    restored: "已還原備份",
  },
} satisfies Translation<typeof en>
