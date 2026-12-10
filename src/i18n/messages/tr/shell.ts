import type en from "../en/shell"
import type { Translation } from "../../types"

export default {
  "unlocked": "Yeni bir görünüm açıldı. Onu Ayarlar’da, Görünüm altında bulabilirsin.",
  "notifications": "Bildirimler",
  "nav": {
    "builds": "Derlemeler",
    "mods": "Modlar",
    "label": "Sayfalar",
    "library": "Kütüphane",
    "settings": "Ayarlar"
  },
  "search": "Kütüphanede ara",
  "list": {
    "title": "Kütüphanem",
    "fold": "Kütüphaneyi daralt",
    "unfold": "Kütüphaneyi göster",
    "label": "Projeler",
    "loadFailed": "Proje listesi yüklenemedi.",
    "noMatch": "“{query}” ile eşleşen proje yok.",
    "noneForCard": "Bu ekran kartı için henüz proje yok.",
    "clearSearch": "Aramayı temizle",
    "showAllCards": "Tüm ekran kartlarını göster",
    "import": "Derleme ekle",
    "sections": {
      "favorites": "Favoriler",
      "watched": "İzlenenler",
      "custom": "Senin depoların",
      "installed": "Yüklü",
      "all": "Tüm projeler"
    }
  },
  "filter": {
    "button": "Filtrele ve sırala",
    "buttonOn": {
      "one": "Filtrele ve sırala, {count} etkin",
      "other": "Filtrele ve sırala, {count} etkin"
    },
    "showTakenDown": "Kaldırılan projeleri göster",
    "sort": "Sırala",
    "tier": "Kademe",
    "tiers": {
      "all": "Tümü",
      "tracked": "Takip edilen",
      "watchlist": "İzleme listesi"
    },
    "cards": "Ekran kartları",
    "allCards": "Tümü",
    "advanced": "Gelişmiş: bilgisayar özelliklerine göre",
    "reset": "Filtreleri sıfırla",
    "specHint": "Derlemeler bu değerlere göre değerlendirilir. Başlatıcının bulduğu değeri kullanmak için kutuyu boş bırak.",
    "ram": "Sistem belleği (GB)",
    "vram": "Video belleği (GB)"
  },
  "support": {
    "title": "VILauncher’ı beğendin mi?",
    "open": "Bana bir kahve ısmarla",
    "never": "Bir daha gösterme"
  },
  "row": {
    "mayNotRun": "Bu bilgisayarda iyi çalışmayabilir",
    "badgeDown": "KALDIRILDI",
    "badgeUpdate": "GÜNCELLEME",
    "takenDown": "Kaldırıldı · VIPortLive’da aç",
    "keptCopy": "Kaldırıldı · yüklü kopya korundu",
    "update": "Güncelleme var",
    "imported": "İçe aktarılan derleme",
    "installedByLink": "Yüklü · bağlantıyla eklendi",
    "byLink": "Bağlantıyla eklendi",
    "notMeasured": "Henüz ölçülmedi",
    "verified": "Doğrulandı",
    "mirror": "Yansı",
    "otherSystem": "{system} için"
  },
  "bulk": {
    "updateAll": "Tümünü güncelle ({count})",
    "toolbar": "Seçili projeler",
    "picked": {
      "one": "{count} seçili",
      "other": "{count} seçili"
    },
    "clear": "Seçimi temizle",
    "pick": "Seç",
    "unpick": "Seçimi kaldır",
    "action": {
      "install": "Yükle",
      "update": "Güncelle",
      "warm": "Shader’ları hazırla",
      "uninstall": "Kaldır"
    },
    "selected": {
      "install": "Seçilenleri yükle ({count})",
      "update": "Seçilenleri güncelle ({count})",
      "warm": "Shader’ları hazırla ({count})",
      "uninstall": "Seçilenleri kaldır ({count})"
    },
    "favoriteAll": "Tümünü favorilere ekle",
    "unfavoriteAll": "Tümünü favorilerden çıkar",
    "watchAll": "Tümünü izle",
    "unwatchAll": "Hiçbirini izleme",
    "running": {
      "install": "Yükleniyor: {at} / {total}",
      "update": "Güncelleniyor: {at} / {total}",
      "warm": "Shader’lar hazırlanıyor: {at} / {total}",
      "uninstall": "Kaldırılıyor: {at} / {total}"
    },
    "finished": "Bitti: {done} / {total}",
    "failed": "{name}: başarısız, günlüğüne bak",
    "notStarted": "{name}: {reason}",
    "stopRest": "Hâlâ bekleyenleri durdur",
    "moveUp": "Yukarı taşı",
    "moveDown": "Aşağı taşı",
    "remove": "Kuyruktan çıkar"
  },
  "job": {
    "log": "Derleme günlüğü",
    "dismiss": "Kapat"
  },
  "window": {
    "minimise": "Simge durumuna küçült",
    "maximise": "Ekranı kapla",
    "restore": "Önceki boyut"
  },
  "update": {
    "out": "VILauncher {tag} çıktı",
    "outHint": "Şimdi güncelle ya da daha sonra kenar çubuğundan güncelle.",
    "notes": "Sürüm notları",
    "downloading": "İndiriliyor: {tag}",
    "ready": "Hazır: {tag}",
    "restart": "Şimdi yeniden başlat",
    "failed": "Güncelleme başarısız: {tag}",
    "page": "İndirme sayfası",
    "limited": "GitHub şu anda ağından gelen istekleri sınırlıyor. {time} sonrasında tekrar dene ya da güncellemeyi sürümler sayfasından indir.",
    "preparing": "Güncelleme hazırlanıyor…",
    "fetching": "Güncelleme indiriliyor…",
    "installing": "Güncelleme yükleniyor…",
    "restarting": "Yeniden başlatılıyor…",
    "unfinished": "Güncelleme tamamlanmadı",
    "progress": "{got} / {total}",
    "notNow": "Şimdi değil"
  },
  "offline": {
    "title": "{drives} bağlı değil.",
    "body": "Şunlar onun üzerinde: {folders}. Bunları kullanan yüklemeler, güncellemeler, Oyna ve kayıtlar, sürücüyü yeniden takana ya da başka klasörler seçene kadar çalışmaz.",
    "change": "Klasörleri değiştir",
    "folders": {
      "install": "yükleme klasörü",
      "cache": "gölgelendirici önbelleği klasörü",
      "saves": "kayıt klasörü",
      "game": "oyun dosyaları"
    }
  }
} satisfies Translation<typeof en>
