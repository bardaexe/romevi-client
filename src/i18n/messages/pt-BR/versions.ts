import type en from "../en/versions"
import type { Translation } from "../../types"

export default {
  title: "Versões",
  intro: "Instale uma versão mais antiga ou mais nova deste projeto, por exemplo para voltar a uma que funcionava.",
  introRelease: "Lançamentos deste projeto com um download para este PC.",
  show: "Mostrar versões",
  loading: "Carregando versões…",
  empty: "Nenhuma versão para mostrar.",
  installed: "Instalada",
  install: "Instalar esta versão",
  commit: "Commit {commit}",
  prerelease: "Pré-lançamento",
  showAll: "Mostrar todas as {count}",
  retry: "Tentar de novo",
  error: {
    rateLimit: "O GitHub está limitando pedidos desta rede. Tente de novo em alguns minutos.",
    unavailable: "As versões deste projeto não podem ser listadas.",
    error: "Não foi possível carregar as versões.",
  },
  confirm: {
    title: "Instalar {version}?",
    kept: "A build que você tem agora fica guardada como a anterior, então você pode restaurá-la nesta aba.",
    replaced: "Isso substitui a versão que você tem agora.",
    action: "Instalar",
  },
} satisfies Translation<typeof en>
