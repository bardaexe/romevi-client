import type en from "../en/dialogs"
import type { Translation } from "../../types"

export default {
  /** Add a build › On this PC (found-builds.tsx). */
  found: {
    tab: "Bu bilgisayarda",
    hint: "Zaten sahip olduğunuz derlemelerin olduğu bir klasör seçin, örneğin İndirilenler. VILauncher listesindeki projelerin derlemelerini iki klasör derinliğe kadar arar ve onları bulundukları yerde kullanır: hiçbir şey kopyalanmaz veya taşınmaz.",
    scanning: "Derlemeler aranıyor…",
    none: "Bu klasörde listedeki projelerin derlemesi yok.",
    inPlace: "İşaretli derlemeler bulundukları yerde kullanılır. Daha sonra birini kaldırırsanız yalnızca VILauncher'dan kalkar; klasör kalır.",
    checkout: "Git checkout, henüz derlenmedi",
    checkoutBuilt: "Derlemesiyle birlikte Git checkout",
    program: "Program klasörü",
    guess: "Klasör adından eşleşti, bu proje olduğunu kontrol edin",
    installed: "Zaten kurulu",
    duplicate: "Başka bir klasörde de bulundu",
    added: {"one": "{count} derleme eklendi", "other": "{count} derleme eklendi"},
    add: {"one": "{count} derleme ekle", "other": "{count} derleme ekle"},
    choose: "Klasör seç…",
    another: "Başka bir klasör…",
    pick: "Bir klasörde derleme bul",
  },
  "import": {
    "title": "Proje içe aktar",
    "description": "Git bağlantısı veya indirme bağlantısıyla bir proje ekle ya da bir ZIP’ten hazır bir Windows derlemesi ekle.",
    "what": "Ne içe aktarılsın",
    "link": "Bağlantı",
    "zip": "Derleme ZIP’i",
    "add": "Kütüphaneye ekle",
    "added": "Kütüphanene eklendi",
    "chooseZip": "ZIP seç…",
    "pickZip": "Derleme ZIP’i içe aktar",
    "hosts": "Bir Git deposu (GitHub, GitLab, Codeberg, Gitea veya kendi sunucun) ya da herkese açık bir indirme: bir ZIP, bir program veya kurulum dosyası, bir GitHub sürümü, Google Drive, Dropbox veya bir indirme manifesti.",
    "zipHint": "Bir Windows programı ve dosyalarını içeren bir ZIP. VIctory derlemeleri (victory.exe) senin oyun dosyalarınla başlar; diğer her şey kendi başına başlar.",
    "trust": "VILauncher bu kodu senin bilgisayarında derler ve çalıştırır. Yalnızca güvendiğin kişilerin projelerini ekle: kötü amaçlı yazılım içeren sahte depolar var.",
    "checking": "Bağlantı denetleniyor…",
    "download": "İndir ve ekle",
    "downloading": "İndiriliyor: {name}",
    "files": "Bu bağlantıdaki dosyalar",
    "from": "{host} · sürüm {version}",
    "matched": "{maker} ekran kartın için seçildi.",
    "neutral": "Bunların hiçbiri senin ekran kartın için yapılmamış, bu yüzden bir kart üreticisine bağlı olmayan seçildi.",
    "unsure": "Hangi dosyanın ekran kartına uyduğu anlaşılamadı. Birini seç.",
    "system": "Bu bilgisayarın Windows sürümü ve işlemcisi için olan derleme seçildi.",
    "offVendor": "{maker} kartları için yapılmış; bu bilgisayarın kartı: {pc}.",
    "helper": "Derlemeyle birlikte gelir (bir başlatıcı veya betikler)",
    "noMaker": "Bir kart üreticisine bağlı değil",
    "severalMakers": "Birden fazla kart üreticisinden bahsediyor",
    "size": "{mb} MB",
    "why": {
      "dll": "{maker} dosyaları içeriyor ({detail})",
      "program": "Programı {maker} dosyalarını kullanıyor ({detail})",
      "cargo": "{maker} desteğiyle derlenmiş ({detail})",
      "name": "Adı {maker} için ({detail})",
      "key": "{maker} için listelenmiş ({detail})",
      "text": "Notlarında {maker} geçiyor ({detail})"
    },
    "format": {
      "zip": "ZIP",
      "program": "Program",
      "setup": "Kurulum",
      "msi": "Yükleyici"
    },
    "makers": {
      "nvidia": "NVIDIA",
      "amd": "AMD",
      "intel": "Intel"
    }
  },
  "uninstall": {
    "title": "{name} kaldırılsın mı?",
    "titleUnknown": "Bu proje kaldırılsın mı?",
    "description": "Bu işlem indirmesini, derlemesini ve shader önbelleğini siler. Kayıtların kalır ve daha sonra yeniden yükleyebilirsin."
  },
  "bulk": {
    "title": {
      "install": "Bu projeler yüklensin mi?",
      "update": "Bu projeler güncellensin mi?",
      "warm": "Bu projelerin shader’ları hazırlansın mı?",
      "uninstall": "Bu projeler kaldırılsın mı?"
    },
    "description": {
      "install": "Her biri sırayla indirilir ve derlenir: derleme betikleri ve kodu bu bilgisayarda çalışır ve her derleme birkaç dakika sürer. Biri başarısız olursa diğerleri devam eder.",
      "update": "Her biri sırayla yeniden indirilir ve derlenir: derleme betikleri ve kodu bu bilgisayarda çalışır ve her derleme birkaç dakika sürer. Her önceki derleme saklanır, böylece bir kez geri yüklenebilir. Bir proje klasöründeki commit edilmemiş değişiklikler önce bir yama dosyası olarak kaydedilir. Kayıtlarına dokunulmaz. Biri başarısız olursa diğerleri devam eder.",
      "warm": "Her proje sırayla oyunun shader’larını kendi önbelleğine çevirir. İlk sefer proje başına dakikalar, GPU pipeline’ları açıksa saatler sürer.",
      "uninstall": "Bu işlem her projenin indirmesini, derlemesini ve shader önbelleğini siler. Kayıtların kalır ve daha sonra yeniden yükleyebilirsin."
    },
    "remove": "Listeden çıkar: {name}",
    "back": "Geri",
    "trust": {
      "body": "Bunlardan bazıları hiç yüklenmedi. Yüklemek, her birinin kaynak kodunu indirir, derler ve hesabının izinleriyle bilgisayarında çalıştırır. VILauncher hiçbir projeyi incelemez veya ona kefil olmaz.",
      "accept": "Bu projelerin yazarlarına güveniyorum ve kodlarını derleyip çalıştırmak istiyorum."
    }
  },
  "move": {
    "title": "Yüklü projelerin taşınsın mı?",
    "description": "Projelerin ve kayıtları eski klasörde. Onları başka bir sürücüye taşımak biraz zaman alabilir.",
    "move": "Taşı",
    "keep": "Taşıma",
    "from": "Nereden",
    "to": "Nereye"
  },
  "importError": "Derleme içe aktarılamadı",
  "setup": {
    "titlePlay": "Oynamaya hazırlan",
    "titleInstall": "Yüklemeye hazırlan",
    "ready": "Her şey hazır.",
    "needed": "Önce birkaç şey gerekiyor. VILauncher bunların çoğunu senin için kurabilir.",
    "notNow": "Şimdi değil",
    "tools": {
      "title": "Derleme araçları",
      "checking": "Git, Rust ve C++ derleme araçları denetleniyor…",
      "ready": "Git, Rust ve C++ derleme araçları hazır.",
      "missing": "Eksik: {tools}. winget ile yüklenir; Windows izin ister.",
      "missingMac": "Eksik: {tools}. VILauncher, Xcode Command Line Tools ve Rust’ı (rustup) yükler.",
      "missingLinux": "Eksik: {tools}. VILauncher Rust’ı rustup ile kurar; Git ve bir C derleyicisi sistemin paket yöneticisinden gelir.",
      "installing": "Yükleniyor"
    },
    "files": {
      "title": "Oyun dosyaların",
      "found": "Oyun klasöründe bulundu.",
      "unplugged": "Oyun dosyalarının bulunduğu sürücü bağlı değil. Sürücüyü tak ya da klasörü yeniden seç.",
      "missing": "Eksik: {files}",
      "hint": "Oyunun kendi kopyandaki game_scarlett_master.exe dosyasını içeren klasör.",
      "pick": "Oyun dosyalarının bulunduğu klasör"
    }
  },
  "presets": {
    "title": "Nasıl başlasın?",
    "description": "Bir kez seç: VILauncher bu proje için hatırlar.",
    "current": "Geçerli ayarlar",
    "currentDetail": "Bu projenin argümanlarını ve anahtarlarını koru."
  },
  "saves": {
    "where": {
      "continue": "Kayıt dosyan burada",
      "fresh": "Yeni kayıt profili buraya gelir",
      "copy": "Şunun bir kopyasıyla başlar",
    },
    "title": "Bir kayıt seç",
    "description": "Yeni oyunlar ve kopyalar önceki ilerlemeni korur.",
    "tabs": {
      "label": "Kayıtlar",
      "thisBuild": "Bu derleme",
      "otherBuilds": "Diğer derlemeler",
      "favorites": "Favoriler"
    },
    "looking": "Kayıtlar aranıyor",
    "emptyOther": "Diğer derlemelerinde kayıt yaptığında, o kayıtlar burada görünür.",
    "emptyFavorites": "Bir geri yükleme noktası saklamak için bir kayıt seç ve Favorilere ekle’yi seç.",
    "example": "Örnek kayıt {n}",
    "fresh": "Yeni oyun başlat",
    "copy": "Bir kopyadan oyna",
    "favorite": "Favorilere ekle",
    "favorited": "Favorilere eklendi",
    "checkpointName": "Geri yükleme noktası adı",
    "checkpointExample": "ör. Intro bitti",
    "checkpointRule": "Harf, rakam, boşluk, kısa çizgi ve alt çizgi; en fazla 60.",
    "saveCheckpoint": "Geri yükleme noktasını kaydet",
    "confirmDelete": "“{name}” silinsin mi? Dosyalar VILauncher’ın silinen kayıtlar klasörüne taşınır.",
    "deleteSave": "Kaydı sil",
    "keep": "Sakla",
    "deleted": "deleted-saves klasörüne taşındı",
    "importZip": "Kayıt ZIP’i içe aktar",
    "importType": "VIctory kayıt ZIP’i",
    "imported": "“{name}” favorilere aktarıldı",
    "exportTitle": "Bu kaydı dışa aktar",
    "exportType": "ZIP arşivi",
    "exported": "Kayıt dışa aktarıldı",
    "needFiles": "Oynamak için Ayarlar’da oyun dosyalarını seç."
  },
  "trust": {
    "title": "Bu projeye güveniyor musun?",
    "body": "Yüklemek, bu projenin kaynak kodunu şuradan indirir: {source}. Ardından derler ve hesabının izinleriyle bilgisayarında çalıştırır. VILauncher hiçbir projeyi incelemez veya ona kefil olmaz.",
    "openSource": "Kaynak kodunu oku",
    "before": "Yüklemeden önce",
    "points": {
      "check": "Kastettiğin proje olduğundan emin ol: yazarı ve bağlantıyı duyurulduğu yerle karşılaştır.",
      "changes": "Yazar kodu istediği zaman değiştirebilir ve her güncelleme bu değişiklikleri getirir. Bugün güvendiğin bir proje yarın değişebilir.",
      "fixes": "Yorumlarda veya issue’larda “düzeltme” diye paylaşılan bir programı ya da ZIP’i asla çalıştırma. VILauncher kaynaktan derler ve buna hiç ihtiyaç duymaz.",
      "unsure": "Emin değilsen kodu oku veya yüklemeden önce başkalarının bildirmesini bekle."
    },
    "accept": "Bu projenin yazarına güveniyorum ve kodunu derleyip çalıştırmak istiyorum."
  }
} satisfies Translation<typeof en>
