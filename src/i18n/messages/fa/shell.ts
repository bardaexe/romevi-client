import type en from "../en/shell"
import type { Translation } from "../../types"

export default {
  "unlocked": "پوستهٔ تازه‌ای باز شد. آن را در تنظیمات، زیر ظاهر پیدا کنید.",
  "notifications": "اعلان‌ها",
  "nav": {
    "builds": "بیلدها",
    "mods": "مودها",
    "label": "صفحه‌ها",
    "library": "کتابخانه",
    "settings": "تنظیمات"
  },
  "search": "جستجوی کتابخانه",
  "list": {
    "title": "کتابخانهٔ من",
    "fold": "جمع کردن کتابخانه",
    "unfold": "نمایش کتابخانه",
    "label": "پروژه‌ها",
    "loadFailed": "فهرست پروژه‌ها بارگذاری نشد.",
    "noMatch": "هیچ پروژه‌ای با «{query}» پیدا نشد.",
    "noneForCard": "هنوز پروژه‌ای برای این کارت نیست.",
    "clearSearch": "پاک کردن جستجو",
    "showAllCards": "نمایش همهٔ کارت‌ها",
    "import": "افزودن بیلد",
    "sections": {
      "favorites": "علاقه‌مندی‌ها",
      "watched": "دنبال‌شده",
      "custom": "مخزن‌های شما",
      "installed": "نصب‌شده",
      "all": "همهٔ پروژه‌ها"
    }
  },
  "filter": {
    "button": "فیلتر و مرتب‌سازی",
    "buttonOn": { "one": "فیلتر و مرتب‌سازی، {count} فعال", "other": "فیلتر و مرتب‌سازی، {count} فعال" },
    "showTakenDown": "نمایش پروژه‌های حذف‌شده",
    "sort": "مرتب‌سازی",
    "tier": "رده",
    "tiers": {
      "all": "همه",
      "tracked": "دنبال‌شده",
      "watchlist": "پایش"
    },
    "cards": "کارت‌های گرافیک",
    "allCards": "همه",
    "advanced": "پیشرفته: بر اساس مشخصات کامپیوتر",
    "reset": "بازنشانی فیلترها",
    "specHint": "بیلدها با این اعداد سنجیده می‌شوند. برای استفاده از مقدار پیدا‌شده، کادر را خالی بگذارید.",
    "ram": "حافظهٔ رم (GB)",
    "vram": "حافظهٔ گرافیکی (GB)"
  },
  "support": {
    "title": "از VILauncher راضی هستی؟",
    "open": "یک قهوه مهمانم کن",
    "never": "دیگر نشان نده"
  },
  "row": {
    "mayNotRun": "ممکن است روی این کامپیوتر خوب اجرا نشود",
    "badgeDown": "حذف",
    "badgeUpdate": "آپدیت",
    "takenDown": "حذف‌شده · در VIPortLive باز کنید",
    "keptCopy": "حذف‌شده · نسخهٔ نصب‌شده نگه داشته شد",
    "update": "به‌روزرسانی موجود است",
    "imported": "بیلد درون‌ریزی‌شده",
    "installedByLink": "نصب‌شده · افزوده‌شده با پیوند",
    "byLink": "افزوده‌شده با پیوند",
    "notMeasured": "هنوز اندازه‌گیری نشده",
    "verified": "تأییدشده",
    "mirror": "آینه",
    "otherSystem": "برای {system}"
  },
  "bulk": {
    "updateAll": "به‌روزرسانی همه ({count})",
    "toolbar": "پروژه‌های انتخاب‌شده",
    "picked": {
      "one": "{count} انتخاب‌شده",
      "other": "{count} انتخاب‌شده"
    },
    "clear": "پاک کردن انتخاب",
    "pick": "انتخاب",
    "unpick": "لغو انتخاب",
    "action": {
      "install": "نصب",
      "update": "به‌روزرسانی",
      "warm": "آماده‌سازی شیدرها",
      "uninstall": "حذف"
    },
    "selected": {
      "install": "نصب موارد انتخاب‌شده ({count})",
      "update": "به‌روزرسانی موارد انتخاب‌شده ({count})",
      "warm": "آماده‌سازی شیدرهای انتخاب‌شده ({count})",
      "uninstall": "حذف موارد انتخاب‌شده ({count})"
    },
    "favoriteAll": "افزودن همه به علاقه‌مندی‌ها",
    "unfavoriteAll": "حذف همه از علاقه‌مندی‌ها",
    "watchAll": "دنبال کردن همه",
    "unwatchAll": "توقف دنبال کردن همه",
    "running": {
      "install": "نصب {at} از {total}",
      "update": "به‌روزرسانی {at} از {total}",
      "warm": "آماده‌سازی {at} از {total}",
      "uninstall": "حذف {at} از {total}"
    },
    "finished": "پایان: {done} از {total}",
    "failed": "{name}: ناموفق، لاگ آن را ببینید",
    "notStarted": "{name}: {reason}",
    "stopRest": "توقف موارد در انتظار",
    "moveUp": "انتقال به بالا",
    "moveDown": "انتقال به پایین",
    "remove": "حذف از صف"
  },
  "job": {
    "log": "لاگ بیلد",
    "dismiss": "بستن"
  },
  "window": {
    "minimise": "کوچک کردن",
    "maximise": "بزرگ کردن",
    "restore": "بازگردانی"
  },
  "update": {
    "out": "VILauncher {tag} منتشر شد",
    "outHint": "اکنون به‌روزرسانی کنید، یا بعداً از نوار کناری.",
    "notes": "یادداشت‌ها",
    "downloading": "در حال دانلود {tag}",
    "ready": "{tag} آماده است",
    "restart": "راه‌اندازی مجدد",
    "failed": "به‌روزرسانی به {tag} ممکن نشد",
    "page": "صفحهٔ دانلود",
    "limited": "GitHub اکنون درخواست‌های شبکهٔ شما را محدود می‌کند. بعد از {time} دوباره تلاش کنید، یا به‌روزرسانی را از صفحهٔ انتشارها دانلود کنید.",
    "preparing": "آماده‌سازی به‌روزرسانی…",
    "fetching": "دانلود به‌روزرسانی…",
    "installing": "نصب به‌روزرسانی…",
    "restarting": "در حال راه‌اندازی مجدد…",
    "unfinished": "به‌روزرسانی کامل نشد",
    "progress": "{got} از {total}",
    "notNow": "الآن نه"
  },
  "offline": {
    "title": "{drives} متصل نیست.",
    "body": "{folders} شما روی آن است. نصب، به‌روزرسانی، «بازی» و سیوهایی که از آن استفاده می‌کنند تا وقتی آن را دوباره وصل نکنید یا پوشه‌های دیگری انتخاب نکنید کار نمی‌کنند.",
    "change": "تغییر پوشه‌ها",
    "folders": {
      "install": "پوشهٔ نصب",
      "cache": "پوشهٔ کش شیدر",
      "saves": "پوشهٔ سیو",
      "game": "فایل‌های بازی"
    }
  }
} satisfies Translation<typeof en>
