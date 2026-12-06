import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "Sürümler",
  intro: "Bu projenin daha eski ya da daha yeni bir sürümünü kurun; örneğin çalışan bir sürüme dönmek için.",
  introRelease: "Bu projenin bu bilgisayar için indirmesi olan sürümleri.",
  show: "Sürümleri göster",
  loading: "Sürümler yükleniyor…",
  empty: "Gösterilecek sürüm yok.",
  installed: "Kurulu",
  install: "Bu sürümü kur",
  commit: "Commit {commit}",
  prerelease: "Ön sürüm",
  showAll: "{count} sürümün tümünü göster",
  retry: "Tekrar dene",
  error: {
    rateLimit: "GitHub bu ağdan gelen istekleri sınırlıyor. Birkaç dakika sonra tekrar deneyin.",
    unavailable: "Bu projenin sürümleri listelenemiyor.",
    error: "Sürümler yüklenemedi.",
  },
  confirm: {
    title: "{version} kurulsun mu?",
    kept: "Şu anki derleme önceki derleme olarak saklanır; bu sekmeden geri yükleyebilirsiniz.",
    replaced: "Bu, şu anki sürümünüzün yerine geçer.",
    action: "Kur",
  },
} satisfies Translation<typeof en>
