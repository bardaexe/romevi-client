import type en from "../en/format"
import type { Translation } from "../../types"

export default {
  stage: {
    update_failed: "Échec de la mise à jour",
    failed: "Échec",
    downloading: "Téléchargement",
    building: "Compilation",
    warming: "Préchauffage",
    installing_tools: "Installation des outils",
    uninstalling: "Désinstallation",
    moving: "Déplacement",
    importing: "Importation",
    checking: "Vérification",
    playing: "En jeu",
  },
  mode: {
    fast: { label: "Rapide", detail: "Series S à moitié d’échelle, économie de mémoire activée : pour les cartes de 8 Go ou 16 Go de RAM" },
    balanced: { label: "Équilibré", detail: "Series S aux trois quarts, adapté à votre écran" },
    best: { label: "Qualité maximale", detail: "Series X en pleine résolution, adapté à votre écran" },
  },
  output: {
    default: "Valeur par défaut du jeu",
    screen: "Adapter à l’écran (16:9)",
  },
  /** Memory saver levels (MEMORY_SAVERS in src/lib/format.ts). */
  memory: {
    Normal: "Normale",
    Light: "Légère (16 Go de RAM)",
    VeryLight: "Très légère (textures plus douces)",
  },
  theme: {
    dark: "Sombre",
    light: "Clair",
    calm: "Calme",
    paws: "Pattes",
  },
  sort: {
    personalFps: "FPS personnel",
    listing: "Ordre VIPortLive",
    name: "Nom",
    fps: "Fréquence d’images",
    stars: "Étoiles",
    commits: "Commits récents",
  },
  compat: {
    gpu: "Carte graphique",
    ram: "Mémoire système",
    vram: "Mémoire vidéo",
    commit: "Limite de commit",
    noCommitUsage: "L’auteur n’a pas indiqué le pic de commit",
    commitUnknown: "Limite de commit non lue sur ce PC",
    commitAbove: "Au-dessus du pic de commit de {amount} indiqué par l’auteur, avec de la marge",
    commitBelow: "En dessous du pic de commit de {amount} indiqué par l’auteur, marge de sécurité comprise",
    madeForYours: "Conçu pour les cartes {vendor}, comme la vôtre",
    madeFor: "Conçu pour les cartes {cards}",
    noCards: "L’auteur n’a pas précisé sur quelles cartes il fonctionne",
    noUsage: "Aucune utilisation signalée",
    reported: "L’auteur a signalé environ {amount}",
    above: "Au-dessus des {amount} signalés par l’auteur",
    close: "Proche des {amount} signalés par l’auteur",
    below: "En dessous des {amount} signalés par l’auteur",
    headline: {
      card: "Conçu pour {cards} : il peut ne pas démarrer, ou tourner lentement, sur votre carte.",
      memory: "Il peut tourner lentement sur votre PC : il a utilisé plus de mémoire chez l’auteur.",
      close: "Proche de ce que possède votre PC : il peut tourner un peu moins vite que chez l’auteur.",
      good: "Bonne adéquation avec votre PC, d’après ce que l’auteur a signalé.",
      unknown: "On n’en sait pas encore assez pour le comparer à votre PC.",
    },
    warning: {
      card: "Conçu pour les cartes {cards}, pas {vendor}",
      ram: "A utilisé {used} de mémoire sur le PC de l’auteur ; le vôtre en a {have}",
      vram: "A utilisé {used} de mémoire vidéo sur le PC de l’auteur ; le vôtre en a {have}",
      commit: "Pic de commit de {used} sur le PC de l’auteur ; la limite de commit de ce PC est de {have}",
      close: "Proche des limites de votre PC : il peut tourner un peu moins vite",
    },
  },
} satisfies Translation<typeof en>
