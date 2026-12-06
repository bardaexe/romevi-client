import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "Versions",
  intro: "Installez une version plus ancienne ou plus récente de ce projet, par exemple pour revenir à une version qui fonctionnait.",
  introRelease: "Les publications de ce projet avec un téléchargement pour ce PC.",
  show: "Afficher les versions",
  loading: "Chargement des versions…",
  empty: "Aucune version à afficher.",
  installed: "Installée",
  install: "Installer cette version",
  commit: "Commit {commit}",
  prerelease: "Préversion",
  showAll: "Tout afficher ({count})",
  retry: "Réessayer",
  error: {
    rateLimit: "GitHub limite les requêtes de ce réseau. Réessayez dans quelques minutes.",
    unavailable: "Les versions de ce projet ne peuvent pas être listées.",
    error: "Les versions n’ont pas pu être chargées.",
  },
  confirm: {
    title: "Installer {version} ?",
    kept: "La build actuelle est conservée comme build précédente : vous pourrez la restaurer depuis cet onglet.",
    replaced: "Cela remplace la version que vous avez actuellement.",
    action: "Installer",
  },
} satisfies Translation<typeof en>
