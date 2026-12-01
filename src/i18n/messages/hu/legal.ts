import type en from "../en/legal"
import type { Translation } from "../../types"

export default {
  notice: {
    title: "Mielőtt elkezded",
    intro: "A VILauncher projektkezelő. Egy helyen gyűjti a közösségi projekteket, és elvégzi helyetted a letöltésüket, fordításukat és indításukat. A feladata erre korlátozódik.",
    points: {
      game: "<b>A játékról neked kell gondoskodnod.</b> A VILauncher semmilyen játékot, játékverziót, futtatható játékprogramot, játékfájlt vagy más, szerzői jogi védelem alatt álló játéktartalmat nem tartalmaz, nem tölt le, nem tárol és nem terjeszt. Kizárólag olyan játékpéldánnyal működik, amely a tulajdonodban van, és amelyet a saját gépeden lévő mappából te biztosítasz. Enélkül az adott játékot igénylő projektek nem futtathatók.",
      responsibility: "<b>A következményekért te felelsz.</b> A kezelt projektek mások által készített, külső szoftverek. A VILauncher a kérésedre letölti a forráskódjukat onnan, ahol a szerzőik közzéteszik, majd lefordítja és futtatja a gépeden. A projekteket nem vizsgálja felül, nem tanúsítja őket és nem vállal értük garanciát. Kizárólag te döntöd el, mit adsz hozzá, telepítesz, fordítasz le és futtatsz. Ezért és az ebből eredő következményekért egyedül te felelsz, beleértve a gépedet, az adataidat, a fiókjaidat és a mások jogait érintő következményeket is. Neked kell gondoskodnod arról is, hogy jogosult legyél a megadott játékfájlok használatára, és betartsd a rád vonatkozó jogszabályokat, licenceket és feltételeket.",
      code: "<b>Kód futtatása.</b> A projekt fordításakor lefutnak a fordítási parancsfájljai, és a forráskódból program készül. A projekt indításakor ez a program fut. Mindkét művelet során olvashatók és módosíthatók a számodra hozzáférhető fájlok, és használható a hálózat és a hardvered. A VILauncher az első tároló vagy ZIP-fájl importálása előtt, frissítés előtt és az MI-ügynökök műveleteinek engedélyezése előtt jeleníti meg ezeket a figyelmeztetéseket. A figyelmeztetés elfogadásáról te döntesz, és ezért te felelsz.",
      warranty: "<b>A garancia kizárása.</b> A VILauncher szabad szoftver, amely a GNU General Public License 3. verziójának 15. és 16. szakasza szerint „adott állapotban”, minden kifejezett vagy hallgatólagos garancia nélkül áll rendelkezésre. A szerzők és a közreműködők nem felelnek a VILauncher vagy az általa kezelt projektek használatából eredő károkért vagy veszteségekért.",
      affiliation: "<b>Független projekt.</b> A VILauncher és a VIPortLive csapata sem a Rockstar Games, sem a Take-Two Interactive, sem más játékkiadó vagy játékfejlesztő támogatását nem élvezi, és egyikükkel sem áll kapcsolatban. Ez annak a játéknak a kiadójára is vonatkozik, amelyhez ezek a közösségi projektek készültek. A játékcímek, nevek és védjegyek a jogosultjaikat illetik. A projektnevek és leírások a szerzőikhez tartoznak.",
      licence: "<b>Licenc és származékos változatok.</b> A VILauncher a GNU General Public License 3. vagy későbbi verziója alatt érhető el (lásd a LICENSE fájlt). A licenc feltételeivel saját változatot készíthetsz, módosíthatod és továbbterjesztheted. Minden általad terjesztett verziónak a GPL hatálya alatt kell maradnia, tartalmaznia kell a forráskódot, meg kell őriznie a szerzői jogi és licencközleményeket, fel kell tüntetnie a szerzőket és az általad végzett módosításokat. A VILauncher a Mandyhub származékos változata, és megőrzi annak szerzői jogi közleményeit és a közreműködők névsorát.",
      takedowns: "<b>Projektek eltávolítása.</b> Az eltávolított projekteket a VIPortLive megjelöli, a VILauncher pedig alapértelmezés szerint elrejti. Megjelenítheted őket, de ekkor a VIPortLive oldala nyílik meg, és a launcherből már nem telepíthetők vagy frissíthetők. A korábban telepített példány a gépeden és a listában marad, és továbbra is játszhatsz vele. A launcher a tárolójában már nem keres frissítést, és nem tölt le belőle. A VILauncher nem tárolja a projektek kódját, ezért az eltávolítási kérelmeket a kódot tároló szolgáltatóhoz, a listát érintő kérelmeket pedig a VIPortLive-hoz kell eljuttatni.",
      data: "<b>Az adataid.</b> A beállításaid, mentéseid és projektjeid a saját gépeden, a README-ben felsorolt mappákban találhatók. A VILauncher sehová nem küld személyes adatokat. A hibajelentés gomb a gépeden összeállítja a szöveget, majd megnyitja a GitHub hibabejelentő oldalát. A jelentést elküldés előtt elolvashatod, és te döntesz a beküldéséről. A jelentésből a nevek és a saját mappáid elérési útjai már a megjelenítés előtt kikerülnek.",
    },
    closing: "A VILauncher használatával megerősíted, hogy elolvastad és elfogadod ezt a tájékoztatót.",
    translationNote: "Ez a fordítás a megértést segíti. Eltérés esetén az angol nyelvű tájékoztató az irányadó.",
    agree: "Megértettem és elfogadom",
    quit: "Kilépés",
  },
  responsibility: {
    risks: "Lehetséges következmények",
    accept: "Megértettem, és vállalom a felelősséget a gépemen végzett műveletekért.",
    importRepo: {
      title: "A projekt importálása előtt",
      body: "A tároló importálásakor a kód letöltődik és lefut ezen a gépen. A fordítási parancsfájlok és az általuk létrehozott programok olvashatják és módosíthatják a számodra hozzáférhető fájlokat, használhatják a hálózatot és a videokártyádat. A VILauncher ellenőrzi a tároló játékfájljait és az ellenőrzött projektek listáját, de az ismeretlen kód biztonságát nem tudja garantálni. Csak megbízható tárolót importálj, és ha teheted, olvasd át a kódot.",
      risks: {
        build: "Lefutnak a fordítási parancsfájlok, és a kódból program készül.",
        download: "További kód és eszközök töltődhetnek le.",
        write: "A program írhat minden olyan mappába, amelyhez a felhasználói fiókodnak írási joga van.",
        saves: "A VILauncher külön tárolja a mentéseket. Maga az importálás nem módosítja őket, de a projekt saját kódja megteheti.",
      },
    },
    agentAccess: {
      title: "Segíthetnek MI-ügynökök a fordításban?",
      body: "Ha engedélyezed, az MI-ügynökök (például a Claude Code vagy az opencode) elolvashatják a launcher naplóit és projektjeit. Az egyes lépések jóváhagyásával javítást alkalmazhatnak egy projekt forráskódján, majd lefordíthatják a projektet. Az ügynök tévedhet, és az általa írt módosítás a gépeden fut.",
      risks: {
        read: "Az ügynökök naplókat és mappaneveket olvasnak. A megjelenített adatokból a felhasználóneved kikerül.",
        scope: "A javítások csak az adott projekt forrásmappáját érintik.",
        confirm: "Minden módosítást jóvá kell hagynod. A módosításokból nem készül commit, és nem kerülnek fel a távoli tárolóba.",
        off: "Ezt bármikor kikapcsolhatod.",
      },
    },
    devMode: {
      title: "Bekapcsolod a fejlesztői módot?",
      body: "A fejlesztői mód azoknak szól, akik projekteket fordítanak, tesztelnek és hibakeresnek. Megváltoztatja, hogyan készülnek és naplózódnak a fordítások, és lehetővé teszi fejlesztői eszközök telepítését és MI-ügynökök csatlakoztatását. A játékhoz nem kell, és amit csinál, az elronthat egy fordítást.",
      risks: {
        builds: "A diagnosztikai és részletes fordítások lassabbak, több lemezhelyet foglalnak, és másként viselkedhetnek, mint amit a játékosok kapnak.",
        logs: "A naplók sokkal hosszabbak lesznek. A nevek és mappák kikerülnek belőlük, de megosztás előtt olvasd el a naplót.",
        tools: "Az innen telepített eszközök a saját telepítőjükkel, a teljes fiókodra települnek.",
        agents: "A csatlakoztatott ügynökök ezen a gépen dolgoznak. Tévedhetnek, és amit módosítanak, azért te felelsz.",
      },
    },
    agentPatch: {
      title: "Alkalmazod ezt a javítást?",
      body: "A javítás módosítja a projekt forráskódját, majd elindítja a fordítást ezen a gépen. A mentéseket nem módosítja. A javítást egy ügynök írta, és a projekt szerzői nem vizsgálták felül.",
    },
    agentAutoApprove: {
      title: "Minden lépést automatikusan jóváhagysz?",
      body: "Az ügynökfuttató többé nem kérdez meg, mielőtt az ügynök javítást alkalmaz, újrafordít, teszteket futtat vagy elindít egy fordítást. Minden lépés lefut, amint az ügynök kéri.",
      risks: {
        unasked: "Az ügynök kérdezés nélkül módosíthatja egy projekt forráskódját, és futtathat fordításokat és teszteket.",
        wrong: "Félreértheti a feladatot, és elronthat egy fordítást.",
        logged: "Minden lépés továbbra is bekerül a logs/agent-actions.log fájlba és a futtatás átiratába.",
        off: "Ezt bármikor kikapcsolhatod, és a Leállítás azonnal befejezi a futtatást.",
      },
    },
  },
} satisfies Translation<typeof en>
