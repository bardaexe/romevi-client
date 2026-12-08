import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Oyun içi çubuk",
    justStarted: "Yeni başladı",
    minutes: "{minutes} dk",
    hours: "{hours} sa {minutes} dk",
    showLauncher: "Başlatıcıyı göster",
    stop: "Durdur",
    stopping: "Durduruluyor…",
    hint: "Ctrl+Shift+H bu çubuğu gizler veya gösterir.",
    hintNoKey: "Ctrl+Shift+H başka bir program tarafından kullanılıyor, bu yüzden çubuk şu an bununla gizlenemiyor.",
  },
  settings: {
    label: "Oyun içi çubuk",
    hint: "Oynarken ekranın üstünde ince bir çubuk: yapı, oynama süresi, Başlatıcıyı göster ve Durdur. Yalnızca oyun öndeyken görünür; Ctrl+Shift+H onu gizler.",
  },
  quitKey: {
    label: "Çıkış kısayolu",
    hint: "Oyunda basıldığında bu tuşlar oyunu Durdur gibi kapatır; derlenen gölgelendiriciler korunur ve sonraki açılış daha hızlı olur. Tıklayın, sonra tuşlara basın: Esc mevcut tuşları korur, Backspace kapatır.",
    press: "Tuşlara basın…",
    addModifier: "Ctrl veya Alt ekleyin…",
    off: "Kapalı",
    reset: "Varsayılan",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} satisfies Translation<typeof en>
