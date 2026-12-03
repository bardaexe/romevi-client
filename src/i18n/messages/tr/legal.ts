import type en from "../en/legal"
import type { Translation } from "../../types"

export default {
  "notice": {
    "title": "Başlamadan önce",
    "intro": "VILauncher bir proje yöneticisidir. Topluluk projelerini tek bir yerde toplar; onları indirir, derler ve başlatır, böylece bunları elle yapmak zorunda kalmazsın. Tek yaptığı budur.",
    "points": {
      "game": "<b>Oyunu sen sağlamalısın.</b> VILauncher hiçbir oyunu, oyun derlemesini, oyunun çalıştırılabilir dosyasını, oyun dosyalarını veya telif hakkıyla korunan başka bir oyun içeriğini içermez, indirmez, barındırmaz ve dağıtmaz. Yalnızca sahibi olduğun ve kendi bilgisayarındaki bir klasörden kendin sağladığın bir oyun kopyasıyla çalışır. Böyle bir kopya olmadan o oyunu gerektiren hiçbir projeyi çalıştıramaz.",
      "responsibility": "<b>Olacaklardan sen sorumlusun.</b> Yönettiği projeler, başka kişilerin yaptığı üçüncü taraf yazılımlardır. VILauncher bunların kaynak kodunu yazarlarının yayımladığı yerden alır, derler ve senin isteğinle bilgisayarında çalıştırır. Hiçbir projeyi incelemez, onaylamaz veya garanti etmez. Neyi ekleyeceğine, yükleyeceğine, derleyeceğine ve çalıştıracağına yalnızca sen karar verirsin; bunun ve bilgisayarın, verilerin, hesapların ve başkalarının hakları dahil tüm sonuçlarının sorumluluğu yalnızca sana aittir. Buna, sağladığın oyun dosyalarını kullanma hakkına sahip olmak ve sana uygulanan yasalara, lisanslara ve koşullara uymak da dahildir.",
      "code": "<b>Kod çalıştırma.</b> Bir projeyi derlemek, onun derleme betiklerini çalıştırır ve kodunu derler. Bir projeyi çalıştırmak, onun programını çalıştırır. İkisi de erişebildiğin dosyaları okuyabilir ve değiştirebilir, ağı ve donanımını kullanabilir. VILauncher bu uyarıları ilk depo veya ZIP içe aktarımından önce, bir güncellemeden önce ve bir yapay zekâ ajanının işlem yapmasına izin verilmeden önce gösterir. Bir uyarıyı kabul etmek senin kararın ve senin sorumluluğundur.",
      "warranty": "<b>Garanti yok.</b> VILauncher özgür bir yazılımdır ve GNU General Public License sürüm 3’ün 15. ve 16. bölümlerinde belirtildiği gibi, açık veya örtük hiçbir garanti olmaksızın “olduğu gibi” sunulur. Yazarları ve katkıda bulunanlar, kullanımından veya yönettiği herhangi bir projenin kullanımından doğan hiçbir zarar veya kayıptan sorumlu değildir.",
      "affiliation": "<b>Bağlantı yok.</b> VILauncher ve VIPortLive ekibi; Rockstar Games, Take-Two Interactive veya bu topluluk projelerinin hedeflediği oyunun yayıncısı dahil başka herhangi bir oyun yayıncısı ya da geliştiricisiyle bağlantılı değildir, onlar tarafından desteklenmez ve onlarla ilişkili değildir. Oyun adları, isimler ve markalar sahiplerine aittir. Proje adları ve açıklamaları yazarlarına aittir.",
      "licence": "<b>Lisans ve fork’lar.</b> VILauncher, GNU General Public License sürüm 3 veya sonrası altında lisanslanmıştır (bkz. LICENSE). Bu lisans altında onu fork’layabilir, değiştirebilir ve yeniden dağıtabilirsin. Dağıttığın her sürüm GPL altında kalmalı, kaynak kodunu içermeli, telif hakkı ve lisans bildirimlerini korumalı, yazarları anmalı ve neyi değiştirdiğini belirtmelidir. Mandyhub’ın bir fork’udur ve Mandyhub’ın telif hakkı ile emeği geçenler bilgisi korunur.",
      "takedowns": "<b>Kaldırmalar.</b> Bir proje kaldırıldığında VIPortLive onu işaretler ve VILauncher onu varsayılan olarak gizler. Oyuncu onu gösterebilir, ancak o zaman VIPortLive sayfası açılır ve proje başlatıcıdan yüklenemez veya güncellenemez. Oyuncunun önceden yüklediği bir kopya bilgisayarında kalır: listede görünmeye devam eder ve oynanabilir; başlatıcı artık deposunda güncelleme denetlemez ve oradan bir şey indirmez. VILauncher hiçbir projenin kodunu barındırmaz; bu yüzden kaldırma talepleri kodun bulunduğu barındırıcıya, liste için ise VIPortLive’a gönderilmelidir.",
      "data": "<b>Verilerin.</b> Ayarlar, kayıtlar ve projeler bilgisayarında, README’de listelenen klasörlerde saklanır. VILauncher hiçbir yere kişisel veri göndermez. Sorun raporu düğmesi metni bilgisayarında oluşturur ve senin için bir GitHub issue sayfası açar; göndermeye sen karar verirsin ve önce okuyabilirsin. İsimler ve klasörlerin, sen görmeden önce raporlardan çıkarılır."
    },
    "closing": "VILauncher’ı kullanarak bu bildirimi okuduğunu ve kabul ettiğini onaylarsın.",
    "translationNote": "Bu çeviri yalnızca kolaylık sağlamak içindir. İngilizce bildirimden farklı olduğu durumlarda İngilizce bildirim geçerlidir.",
    "agree": "Anladım ve kabul ediyorum",
    "quit": "Çık"
  },
  "responsibility": {
    "risks": "Neler olabilir",
    "accept": "Anladım ve bunun bilgisayarımda yapacaklarının sorumluluğunu alıyorum.",
    "importRepo": {
      "title": "Bu projeyi içe aktarmadan önce",
      "body": "Bir depoyu içe aktarmak, onun kodunu indirir ve bu bilgisayarda çalıştırır. Derleme betikleri ve derlediği programlar erişebildiğin dosyaları okuyabilir ve değiştirebilir, ağı ve ekran kartını kullanabilir. VILauncher deponun oyun dosyalarını ve doğrulanmış proje listesini denetler, ancak bilinmeyen kodu güvenli hâle getiremez. Yalnızca güvendiğin depoları içe aktar ve yapabiliyorsan kodu oku.",
      "risks": {
        "build": "Derleme betiklerini çalıştırır ve kodu derler.",
        "download": "Daha fazla kod ve araç indirebilir.",
        "write": "Kullanıcı hesabının yazabildiği klasörlere yazabilir.",
        "saves": "VILauncher’ın tuttuğu kayıtlar ayrıdır ve içe aktarma onlara dokunmaz, ancak projenin kendi kodu dokunabilir."
      }
    },
    "agentAccess": {
      "title": "Yapay zekâ ajanları derlemelerde yardım etsin mi?",
      "body": "Bunu açmak, yapay zekâ ajanlarının (örneğin Claude Code veya opencode) bu başlatıcının günlüklerini ve projelerini okumasına ve her adımı onayladığında bir projenin kaynağına yama uygulayıp derlemesini çalıştırmasına izin verir. Bir ajan hata yapabilir ve yaması bu bilgisayarda çalışır.",
      "risks": {
        "read": "Ajanlar günlükleri ve klasör adlarını okur. Kullanıcı adın gösterilenlerden çıkarılır.",
        "scope": "Yamalar yalnızca projenin kendi kaynak klasörüne dokunur.",
        "confirm": "Her değişiklik senin onayını gerektirir. Hiçbir şey commit’lenmez veya push’lanmaz.",
        "off": "Bunu istediğin zaman kapatabilirsin."
      }
    },
    "devMode": {
      "title": "Geliştirici modu açılsın mı?",
      "body": "Geliştirici modu, projeleri derleyen, test eden ve hata ayıklayan kişiler içindir. Derlemelerin nasıl yapıldığını ve günlüğe yazıldığını değiştirir, geliştirici araçları yüklemene ve yapay zekâ ajanları bağlamana izin verir. Oynamak için gerekmez ve yaptıkları bir derlemeyi bozabilir.",
      "risks": {
        "builds": "Tanılama ve ayrıntılı derlemeler daha yavaştır, daha fazla disk kullanır ve oyuncuların aldığından farklı davranabilir.",
        "logs": "Günlükler çok daha uzun olur. Adlar ve klasörler onlardan çıkarılır, ama paylaşmadan önce bir günlüğü oku.",
        "tools": "Buradan yüklediğin araçlar kendi yükleyicileriyle tüm hesabın için yüklenir.",
        "agents": "Bağladığın ajanlar bu bilgisayarda iş yapar. Yanılabilirler ve değiştirdikleri senin sorumluluğundadır."
      }
    },
    "agentPatch": {
      "title": "Bu yama uygulansın mı?",
      "body": "Bu yama projenin kaynağını değiştirecek ve derlemesini bu bilgisayarda çalıştıracak. Kayıtlara dokunulmaz. Yamayı bir ajan yazdı ve projenin yazarları tarafından incelenmedi."
    },
    "agentAutoApprove": {
      "title": "Her adım otomatik onaylansın mı?",
      "body": "Ajan çalıştırıcı, ajan bir yama uygulamadan, yeniden derlemeden, test çalıştırmadan ya da bir derleme başlatmadan önce sana sormayı bırakır. Her adım ajan istediği anda çalışır.",
      "risks": {
        "unasked": "Ajan sana sormadan bir projenin kaynağını değiştirebilir, derlemeler ve testler çalıştırabilir.",
        "wrong": "Görevi yanlış anlayıp bir derlemeyi bozabilir.",
        "logged": "Her adım yine de logs/agent-actions.log dosyasına ve çalıştırmanın dökümüne kaydedilir.",
        "off": "Bunu istediğin zaman kapatabilirsin; Durdur da bir çalıştırmayı hemen bitirir."
      }
    }
  }
} satisfies Translation<typeof en>
