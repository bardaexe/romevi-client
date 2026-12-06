import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  /** What the job is doing, by progress.rs's phase. */
  phase: {
    receiving: "در حال دانلود",
    resolving: "در حال باز کردن",
    checking_out: "در حال نوشتن فایل‌ها",
    compiling: "در حال ساخت",
    translating: "آماده‌سازی شیدرها",
    pipelines: "آماده‌سازی پایپ‌لاین‌ها",
    storing: "ذخیرهٔ پایپ‌لاین‌ها",
  },
  /** "Building · 120 of 340" */
  count: "{phase} · {done} از {total}",
  /** A count with no total known: "Preparing shaders · 4,000" */
  counted: "{phase} · {done}",
  /** A download, as a share: "Downloading · 42%" ({percent} is written with its sign). */
  percent: "{phase} · {percent}",
  failed: { one: "{count} مورد ساخته نشد", other: "{count} مورد ساخته نشد" },
} satisfies Translation<typeof en>
