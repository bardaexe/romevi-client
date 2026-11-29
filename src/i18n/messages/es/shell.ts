import type en from "../en/shell"
import type { Translation } from "../../types"

export default {
  unlocked: "Se desbloqueó un nuevo aspecto. Encuéntralo en Configuración, en Apariencia.",
  notifications: "Notificaciones",
  nav: {
    label: "Páginas",
    library: "Biblioteca",
    settings: "Configuración",
  },
  search: "Buscar en la biblioteca",
  list: {
    label: "Proyectos",
    loadFailed: "No se pudo cargar la lista de proyectos.",
    noMatch: "Ningún proyecto coincide con «{query}».",
    noneForCard: "Aún no hay proyectos para esta tarjeta.",
    clearSearch: "Limpiar búsqueda",
    showAllCards: "Mostrar todas las tarjetas",
    import: "Importar un repo o compilación",
    sections: {
      custom: "Tus repos",
      installed: "Instalados",
      all: "Todos los proyectos",
    },
  },
  filter: {
    button: "Filtrar y ordenar",
    buttonOn: { one: "Filtrar y ordenar, {count} activo", other: "Filtrar y ordenar, {count} activos" },
    showTakenDown: "Mostrar proyectos retirados",
    sort: "Ordenar",
    tier: "Nivel",
    tiers: {
      all: "Todos",
      tracked: "Seguidos",
      watchlist: "Observados",
    },
    cards: "Tarjetas gráficas",
    allCards: "Todas",
    advanced: "Avanzado: según tu PC",
    reset: "Restablecer filtros",
    specHint: "Las compilaciones se evalúan según estas cifras. Deja un campo vacío para usar lo que detectó el lanzador.",
    ram: "Memoria del sistema (GB)",
    vram: "Memoria de video (GB)",
  },
  row: {
    takenDown: "Retirado · abrir en VIPortLive",
    keptCopy: "Retirado · copia instalada conservada",
    update: "Actualización disponible",
    imported: "Compilación importada",
    installedByLink: "Instalado · añadido por enlace",
    byLink: "Añadido por enlace",
    notMeasured: "Sin medir aún",
    verified: "Verificado",
  },
  job: {
    log: "Registro de compilación",
    dismiss: "Descartar",
  },
  window: {
    minimise: "Minimizar",
    maximise: "Maximizar",
    restore: "Restaurar",
  },
  update: {
    out: "VILauncher {tag} ya está disponible",
    outHint: "Actualiza ahora o más tarde desde la barra lateral.",
    notes: "Notas",
    downloading: "Descargando {tag}",
    ready: "{tag} está listo",
    restart: "Reiniciar ahora",
  },
} satisfies Translation<typeof en>
