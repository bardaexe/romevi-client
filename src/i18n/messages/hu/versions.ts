import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "Verziók",
  intro: "Telepítsd a projekt egy régebbi vagy újabb verzióját, például hogy visszatérj egy működőhöz.",
  introRelease: "A projekt kiadásai, amelyekhez van letöltés erre a gépre.",
  show: "Verziók megjelenítése",
  loading: "Verziók betöltése…",
  empty: "Nincs megjeleníthető verzió.",
  installed: "Telepítve",
  install: "Ennek a verziónak a telepítése",
  commit: "Commit {commit}",
  prerelease: "Előzetes kiadás",
  showAll: "Mind a(z) {count} megjelenítése",
  retry: "Újra",
  error: {
    rateLimit: "A GitHub korlátozza a kéréseket erről a hálózatról. Próbáld újra néhány perc múlva.",
    unavailable: "A projekt verziói nem listázhatók.",
    error: "A verziókat nem sikerült betölteni.",
  },
  confirm: {
    title: "Telepíted ezt: {version}?",
    kept: "A mostani build előző buildként megmarad, így ezen a lapon visszaállíthatod.",
    replaced: "Ez lecseréli a mostani verziót.",
    action: "Telepítés",
  },
} satisfies Translation<typeof en>
