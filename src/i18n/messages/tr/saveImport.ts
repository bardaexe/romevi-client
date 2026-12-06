import type en from "../en/saveImport"
import type { Translation } from "../../types"

export default {
  menu: {
    zip: "Kayıt ZIP’i…",
    folder: "Xbox kayıt klasörü…",
    backups: "Yedekler",
  },
  pick: "Bir Xbox kayıt klasörü seç",
  title: "Bir Xbox kayıt klasöründen içe aktar",
  description: "Bu derlemenin kaydına kopyalanacak yuvaları seç. VILauncher yalnızca seçtiğin klasörü okur. Hiçbir şey indirmez ve hiçbir şeyin şifresini çözmez.",
  reading: "Klasör okunuyor",
  empty: "Bu klasörde içe aktarılabilecek yuva yok.",
  slots: "Yuvalar",
  replaces: "Bu derlemenin yuvasının yerine geçer",
  skipped: {"one": "{count} yuva içe aktarılamıyor", "other": "{count} yuva içe aktarılamıyor"},
  reasons: {
    missing: "Dosyaları bu bilgisayarda değil. Yalnızca bulutta olabilir: indirmek için oyunu Xbox uygulamasında bir kez başlat.",
    damaged: "Dosyaları hasarlı.",
    unsupported: "Adı bu derlemenin kaydında kullanılamaz.",
  },
  choose: {"one": "{count} yuvayı içe aktar", "other": "{count} yuvayı içe aktar"},
  confirm: "VILauncher önce bu derlemenin şu anki kaydını “{backup}” yedeği olarak saklar. Onu istediğin zaman Yedekler’den geri getirebilirsin.",
  confirmNone: "Bu derlemenin henüz kaydı yok, yani yedeklenecek bir şey yok.",
  replacing: {"one": "Aynı adlı {count} yuvanın yerine yenisi gelecek.", "other": "Aynı adlı {count} yuvanın yerine yenisi gelecek."},
  importNow: "İçe aktar",
  imported: {"one": "{count} yuva içe aktarıldı", "other": "{count} yuva içe aktarıldı"},
  kept: "Önceki kaydın “{backup}” olarak saklandı.",
  restore: "Geri yükle",
  backupName: {
    import: "İçe aktarmadan önce, {time}",
    restore: "Geri yüklemeden önce, {time}",
  },
  backups: {
    title: "Kayıt yedekleri",
    description: "Bu derlemenin kaydının, bir içe aktarma ya da geri yükleme onun yerine geçmeden önce alınan kopyaları.",
    empty: "Henüz yedek yok. VILauncher, bu derlemenin kaydının yerine bir şey geçmeden önce bir yedek alır.",
    confirm: "“{name}” bu derlemenin kaydı olarak geri getirilsin mi? Şu anki kaydın önce yedek olarak saklanır.",
    restored: "Yedek geri yüklendi",
  },
} satisfies Translation<typeof en>
