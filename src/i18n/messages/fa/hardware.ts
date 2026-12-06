import type en from "../en/hardware"
import type { Translation } from "../../types"

export default {
  "label": "قابلیت‌های گرافیکی",
  "value": {
    "ready": "آماده",
    "missing": "ناموجود",
  },
  "ready": "قابلیت‌های گرافیکی لازم این نسخه را دارد",
  "unknown": "روی این رایانه خوانده نشد",
  "headline": "این رایانه یکی از قابلیت‌های گرافیکی لازم این نسخه را ندارد",
  "need": {
    "mesh": "به کارت گرافیک جدیدتری نیاز دارد: GeForce GTX 16 یا RTX، Radeon RX 6000، Intel Arc یا جدیدتر",
    "driver": "به درایور گرافیک جدیدتری نیاز دارد",
    "rebarCard": "برای Resizable BAR به GeForce RTX 30 یا جدیدتر نیاز دارد",
    "windows": "به Windows 11 24H2 و Resizable BAR نیاز دارد",
    "rebar": "به Resizable BAR نیاز دارد که باید در BIOS رایانه روشن شود",
  },
} satisfies Translation<typeof en>
