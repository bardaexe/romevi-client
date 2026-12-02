import type en from "../en/bench"
import type { Translation } from "../../types"

export default {
  "unit": {
    "fps": "{value} FPS",
    "gb": "{value} GB",
    "seconds": "{value} sn",
    "minutes": "{value} dk",
    "hoursMinutes": "{hours} sa {minutes} dk",
    "percent": "%{value}",
    "yes": "Evet",
    "no": "Hayır",
    "unknown": "Bilinmiyor"
  },
  "report": {
    "title": "Son oturumlar",
    "intro": "Bu bilgisayarda, derlemenin kendi çıktısından ölçüldü. Bir oturumu paylaşmadığın sürece buradaki hiçbir şey bilgisayardan çıkmaz.",
    "empty": "Henüz oturum yok. Bu derlemeyle her oynadığında raporu burada görünür.",
    "build": "Derleme: {build}",
    "buildUnknown": "Derleme kaydedilmedi",
    "length": "Süre",
    "exit": {
      "ok": "Normal kapandı",
      "crash": "Çöktü",
      "stopped": "Başlatıcıdan durduruldu",
      "killed": "Sistem tarafından sonlandırıldı",
      "unknown": "Nasıl bittiği bilinmiyor"
    },
    "more": "Ayrıntılar",
    "less": "Ayrıntıları gizle",
    "fps": {
      "avg": "Ortalama",
      "med": "Medyan",
      "p5": "%5 en düşük",
      "p1": "%1 en düşük",
      "readings": {
        "one": "{count} ölçüm, ilk 2 dakikadan sonra",
        "other": "{count} ölçüm, ilk 2 dakikadan sonra"
      },
      "notMeasured": "Kare hızı ölçülmedi: bu derleme kare hızı ölçümü yazdırmıyor.",
      "lowsNote": "Buradaki en düşük değerler, her biri birkaç karenin ortalaması olan oluşturucu ölçümlerinden alınır; bu yüzden kare süresi araçlarınınkinden daha yumuşaktır.",
      "bands": "Her aralıkta geçen süre",
      "band": {
        "b60": "60 ve üzeri",
        "b30": "30 ile 60 arası",
        "b20": "20 ile 30 arası",
        "b10": "10 ile 20 arası",
        "b5": "5 ile 10 arası",
        "b0": "5’in altı (donmalar)"
      }
    },
    "memory": {
      "title": "Bellek",
      "ram": "Oyunun en yüksek RAM kullanımı",
      "vram": "En yüksek video belleği kullanımı",
      "vramNote": "Örneklenmiş, yaklaşık",
      "limit": "Kartın sınırına ulaştı"
    },
    "tel": {
      "title": "Derlemenin bildirdikleri",
      "none": "Bu derleme bunların hiçbirini bildirmiyor.",
      "rv": "Oluşturucu",
      "ttff": "İlk kareye kadar geçen süre",
      "shp": "Oyna’dan önce shader hazırlığı",
      "pcache": "Pipeline önbelleği isabet oranı",
      "pcacheDetail": "{total} pipeline’dan {loaded} tanesi önbellekten",
      "prefused": "Reddedilen pipeline’lar (bellek yetersiz)",
      "prej": "Pipeline önbelleği retleri",
      "mguard": "Bellek koruması uyarıları",
      "devrm": "Sürücü sıfırlamaları",
      "dips": "Medyanın yarısının altına düşüşler",
      "clean": "Reddedilen pipeline, önbellek reddi, bellek koruması uyarısı veya sürücü sıfırlaması yok."
    },
    "diag": {
      "title": "Tanılama",
      "kp": "Tetiklenen bilinen sorunlar",
      "kpNone": "Hiçbir bilinen sorun tetiklenmedi.",
      "fix": "Uygulanan düzeltmeler",
      "agi": "Agility SDK",
      "switches": {
        "one": "Başlatıcının ayarladığı {count} anahtar",
        "other": "Başlatıcının ayarladığı {count} anahtar"
      }
    },
    "compare": {
      "title": "Bu derleme ile bir öncekinin karşılaştırması",
      "intro": "Son oturumun ({previous} derlemesinde) ve bu oturum ({current} derlemesinde).",
      "metric": "Ölçüt",
      "before": "Önceki derleme",
      "after": "Bu derleme",
      "ending": "Nasıl bitti"
    },
    "share": "Bu oturumu paylaş…",
    "shareNoBuild": "Bu oturumun derlemesi kaydedilmedi (örneğin eski bir ZIP içe aktarımı), bu yüzden paylaşılamaz."
  },
  "share": {
    "title": "Bu oturumu paylaş",
    "intro": "GitHub’da bu oturumun bilgileriyle doldurulmuş yeni bir issue açar. Oradaki Submit düğmesine basana kadar hiçbir şey gönderilmez.",
    "publicTitle": "Issue herkese açıktır ve GitHub hesabına bağlıdır",
    "publicBody": "Herkes okuyabilir ve yanında GitHub adın görünür. Sonuçlar yayımlanmadan önce birkaç oyuncu gerekir, ama bu bir güvenilirlik kuralıdır, anonimlik değil.",
    "contains": "İçinde neler var",
    "items": {
      "build": "Proje ve derlemenin commit’i ya da ZIP parmak izi (özel bir depo yalnızca hash olarak)",
      "pc": "Ekran kartın, işlemcin, tam GB cinsinden RAM ve video belleğin, sistem ve sürümü",
      "cfg": "Başlatıcının derlemeyi başlattığı ayarlar",
      "fps": "Raporda gösterilen kare hızı değerleri ve aralıkları",
      "run": "Oturum süresi, nasıl bittiği, en yüksek bellek kullanımı, derlemenin bildirdikleri ve bilinen sorunlar"
    },
    "notIn": "Ad, klasör, seri numarası veya kayıt yok. Bu bilgisayardaki adlar ve klasörler, herhangi bir şey gösterilmeden önce kaldırılır.",
    "payload": "Tam metin",
    "hidden": "Ekran görüntüsü modunda gizli",
    "copy": "Kopyala",
    "copied": "Kopyalandı",
    "clipboardNote": "Bu metin panona da kopyalanır. Bu sefer bağlantı için fazla uzun, bu yüzden formun ilk alanına yapıştır.",
    "log": "Eklemek için günlüğümü de kaydet",
    "logHint": "Bu oturumun günlüğünün son 2.000 satırını, adlar ve klasörler kaldırılmış olarak kaydeder; böylece issue’ya sürükleyebilirsin.",
    "logOlder": "Yalnızca en son oturumun günlüğü saklanır: her Oyna onu değiştirir, bu yüzden bu oturumun günlüğü artık yok.",
    "logSaved": "Günlük kaydedildi. Issue’ya sürükle:",
    "open": "GitHub’da aç",
    "opened": "Issue formu tarayıcında açık ve metin panonda."
  },
  "prompt": {
    "title": "Bu oturum diğer oyuncularla paylaşılsın mı?",
    "body": "{name}: raporun Etkinlik sekmesinde. Paylaşmak, önce okuyabileceğin herkese açık bir GitHub issue’su açar.",
    "never": "Bir daha sorma",
    "neverDone": "Bir daha sorulmayacak. Herhangi bir oturumu kendi raporundan paylaşabilirsin."
  },
  "settings": {
    "neverAsk": "Oturum paylaşmayı hiç sorma",
    "neverAskHint": "Bir oturum bittiğinde VILauncher paylaşıp paylaşmayacağını sorabilir. Paylaşmak her zaman bir oturum raporunda senin tıklamandır; hiçbir şey kendiliğinden gönderilmez."
  },
  "community": {
    "title": "Seninkine benzer kartı olan oyuncular",
    "loading": "Paylaşılan sonuçlar aranıyor",
    "missing": "Paylaşılan sonuçlar henüz indirilmedi. Performans testinin herkese açık sayfasından gelir ve 6 saatte bir denetlenir.",
    "noCard": "Bu bilgisayarda eşleştirilecek ekran kartı bulunamadı.",
    "noBuckets": "Bu projeden henüz kimse bir oturum paylaşmadı.",
    "yourClass": "Kartın: {gpu}",
    "tierNote": "Tam olarak senin modeline sahip yeterli oyuncu henüz yok, bu yüzden bunlar benzer hızdaki kartlardan.",
    "level": {
      "full": "Yeterli veri",
      "early": {
        "one": "Erken veri, {count} oyuncu",
        "other": "Erken veri, {count} oyuncu"
      },
      "none": "Henüz yeterli veri yok"
    },
    "levelNote": {
      "full": "{pcs} bilgisayarda {players} oyuncu.",
      "early": "{early} oyuncudan itibaren yayımlanır; tam sonuçlar için {pcs} bilgisayarda {accounts} oyuncu gerekir.",
      "none": "Şimdiye kadar {accounts} oyuncudan {players} tanesi."
    },
    "median": "Medyan kare hızı",
    "iqr": "Ortadaki yarı: {low} ile {high} arası",
    "p1": "Ölçümlerin %1 en düşüğü",
    "crashes": "Saat başına çökme",
    "hours": {
      "one": "{count} saat boyunca",
      "other": "{count} saat boyunca"
    },
    "ram": "Oyun RAM’i, medyan",
    "vram": "Video belleği, medyan",
    "vramLimit": "%{value} kartın sınırına ulaştı",
    "ttff": "İlk kareye kadar geçen süre",
    "pcache": "Pipeline önbelleği isabet oranı",
    "commits": "Kapsanan commit’ler",
    "yourBuild": "senin derlemen",
    "notYourBuild": "Bu sayılar sendeki derlemeden değil, şu derlemeden: {build}.",
    "otherClasses": "Diğer kartlar",
    "compare": "Derleme karşılaştırması",
    "build": "Derleme",
    "players": "Oyuncular",
    "cfg": "Ayarlar: {cfg}",
    "cfgFg": "kare oluşturma",
    "cfgRt": "ışın izleme",
    "cfgNative": "ölçekleyici yok",
    "cfgUpUnknown": "ölçekleyici bilinmiyor",
    "trackerNote": "Üst kısımdaki kare hızı takipçiden gelir. Bunlar ise oyuncuların başlatıcıları tarafından ölçülmüştür.",
    "readingsNote": "Buradaki %1 en düşük değer, tek tek karelerden değil, oluşturucu ölçümlerinden alınır.",
    "updated": "Güncellendi: {date}"
  }
} satisfies Translation<typeof en>
