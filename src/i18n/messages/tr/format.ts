import type en from "../en/format"
import type { Translation } from "../../types"

export default {
  "stage": {
    "update_failed": "Güncelleme başarısız",
    "failed": "Başarısız",
    "downloading": "İndiriliyor",
    "building": "Derleniyor",
    "warming": "Shader’lar hazırlanıyor",
    "installing_tools": "Araçlar yükleniyor",
    "uninstalling": "Kaldırılıyor",
    "moving": "Taşınıyor",
    "importing": "İçe aktarılıyor",
    "checking": "Denetleniyor",
    "queued": "Sırada",
    "playing": "Oyunda"
  },
  "mode": {
    "fast": {
      "label": "Hızlı",
      "detail": "Yarım ölçekte Series S, bellek tasarrufu açık: 8 GB kartlar ya da 16 GB RAM için"
    },
    "balanced": {
      "label": "Dengeli",
      "detail": "Dörtte üç ölçekte Series S, ekranına sığdırılır"
    },
    "best": {
      "label": "En iyi kalite",
      "detail": "Tam çözünürlükte Series X, ekranına sığdırılır"
    }
  },
  "output": {
    "default": "Oyun varsayılanı",
    "screen": "Ekrana sığdır (16:9)"
  },
  "memory": {
    "Normal": "Olağan",
    "Light": "Hafif (16 GB RAM)",
    "VeryLight": "Çok hafif (daha yumuşak dokular)"
  },
  "theme": {
    "dark": "Koyu",
    "light": "Açık",
    "calm": "Sakin",
    "paws": "Patiler"
  },
  "sort": {
    "personalFps": "Kişisel FPS",
    "listing": "VIPortLive sırası",
    "name": "Ad",
    "fps": "Kare hızı",
    "stars": "Yıldızlar",
    "commits": "Son commit’ler"
  },
  "compat": {
    "gpu": "Ekran kartı",
    "ram": "Sistem belleği",
    "vram": "Video belleği",
    "commit": "Commit sınırı",
    "noCommitUsage": "Yazar en yüksek commit değerini bildirmedi",
    "commitUnknown": "Bu bilgisayarın commit sınırı okunamadı",
    "commitAbove": "Yazarın bildirdiği {amount} en yüksek commit değerinin üstünde, bol pay ile",
    "commitBelow": "Yazarın bildirdiği {amount} en yüksek commit değeri ve güvenlik payının altında",
    "madeForYours": "Seninki gibi {vendor} kartları için yapıldı",
    "madeFor": "{cards} kartları için yapıldı",
    "noCards": "Yazar hangi kartlarda çalıştığını belirtmedi",
    "noUsage": "Kullanım bildirilmedi",
    "reported": "Yazarın bildirdiği: yaklaşık {amount}",
    "above": "Yazarın bildirdiği {amount} değerinin üstünde",
    "close": "Yazarın bildirdiği {amount} değerine yakın",
    "below": "Yazarın bildirdiği {amount} değerinin altında",
    "headline": {
      "card": "{cards} için yapıldı: senin kartında başlamayabilir ya da yavaş çalışabilir.",
      "memory": "Bilgisayarında yavaş çalışabilir: yazarın bilgisayarında daha çok bellek kullandı.",
      "close": "Bilgisayarının sahip olduklarına yakın: yazarınkinden biraz daha yavaş çalışabilir.",
      "good": "Yazarının bildirdiklerine göre bilgisayarına iyi uyuyor.",
      "unknown": "Bilgisayarınla karşılaştırmak için henüz yeterli bilgi yok."
    },
    "warning": {
      "card": "{vendor} için değil, {cards} kartları için yapıldı",
      "ram": "Yazarın bilgisayarında {used} bellek kullandı; seninkinde {have} var",
      "vram": "Yazarın bilgisayarında {used} video belleği kullandı; seninkinde {have} var",
      "commit": "Yazarın bilgisayarında en yüksek commit: {used}; bu bilgisayarın commit sınırı: {have}",
      "close": "Bilgisayarının sınırlarına yakın: biraz daha yavaş çalışabilir"
    }
  }
} satisfies Translation<typeof en>
