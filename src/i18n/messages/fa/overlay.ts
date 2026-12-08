import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "نوار درون بازی",
    justStarted: "همین حالا شروع شد",
    minutes: "{minutes} دقیقه",
    hours: "{hours} ساعت و {minutes} دقیقه",
    showLauncher: "نمایش لانچر",
    stop: "توقف",
    stopping: "در حال توقف…",
    hint: "Ctrl+Shift+H این نوار را پنهان یا نمایان می‌کند.",
    hintNoKey: "برنامهٔ دیگری از Ctrl+Shift+H استفاده می‌کند، پس فعلاً نمی‌توان نوار را با آن پنهان کرد.",
  },
  settings: {
    label: "نوار درون بازی",
    hint: "نواری باریک در بالای صفحه هنگام بازی: بیلد، زمان بازی، «نمایش لانچر» و «توقف». فقط وقتی بازی در جلو است دیده می‌شود و Ctrl+Shift+H آن را پنهان می‌کند.",
  },
  quitKey: {
    label: "میان‌بر خروج",
    hint: "این کلیدها اگر در بازی فشرده شوند، بازی را مانند «توقف» می‌بندند تا شیدرهای کامپایل‌شده بمانند و اجرای بعدی سریع‌تر باشد. کلیک کنید و کلیدها را فشار دهید: Esc کلیدهای فعلی را نگه می‌دارد و Backspace آن را خاموش می‌کند.",
    press: "کلیدها را فشار دهید…",
    addModifier: "Ctrl یا Alt را اضافه کنید…",
    off: "خاموش",
    reset: "پیش‌فرض",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} satisfies Translation<typeof en>
