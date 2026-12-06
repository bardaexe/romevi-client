import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "نسخه‌ها",
  intro: "یک نسخهٔ قدیمی‌تر یا جدیدتر از این پروژه نصب کنید، مثلاً برای برگشتن به نسخه‌ای که کار می‌کرد.",
  introRelease: "انتشارهای این پروژه که برای این رایانه فایل دانلود دارند.",
  show: "نمایش نسخه‌ها",
  loading: "در حال بارگیری نسخه‌ها…",
  empty: "نسخه‌ای برای نمایش نیست.",
  installed: "نصب‌شده",
  install: "نصب این نسخه",
  commit: "کامیت {commit}",
  prerelease: "پیش‌انتشار",
  showAll: "نمایش همهٔ {count} مورد",
  retry: "تلاش دوباره",
  error: {
    rateLimit: "GitHub درخواست‌های این شبکه را محدود کرده است. چند دقیقه بعد دوباره تلاش کنید.",
    unavailable: "نسخه‌های این پروژه قابل فهرست‌کردن نیستند.",
    error: "نسخه‌ها بارگیری نشدند.",
  },
  confirm: {
    title: "{version} نصب شود؟",
    kept: "بیلدی که الان دارید به‌عنوان بیلد قبلی نگه داشته می‌شود و می‌توانید از همین زبانه آن را بازگردانید.",
    replaced: "این کار نسخه‌ای را که الان دارید جایگزین می‌کند.",
    action: "نصب",
  },
} satisfies Translation<typeof en>
