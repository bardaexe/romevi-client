import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "Versiones",
  intro: "Instala una versión anterior o más reciente de este proyecto, por ejemplo para volver a una que funcionaba.",
  introRelease: "Versiones publicadas de este proyecto con una descarga para este PC.",
  show: "Mostrar versiones",
  loading: "Cargando versiones…",
  empty: "No hay versiones para mostrar.",
  installed: "Instalada",
  install: "Instalar esta versión",
  commit: "Commit {commit}",
  prerelease: "Versión preliminar",
  showAll: "Mostrar las {count}",
  retry: "Reintentar",
  error: {
    rateLimit: "GitHub está limitando las solicitudes desde esta red. Inténtalo de nuevo en unos minutos.",
    unavailable: "No se pueden listar las versiones de este proyecto.",
    error: "No se pudieron cargar las versiones.",
  },
  confirm: {
    title: "¿Instalar {version}?",
    kept: "La compilación que tienes ahora se guarda como la anterior, así que puedes restaurarla desde esta pestaña.",
    replaced: "Esto reemplaza la versión que tienes ahora.",
    action: "Instalar",
  },
} satisfies Translation<typeof en>
