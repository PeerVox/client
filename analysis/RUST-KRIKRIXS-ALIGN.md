# Alignement backend Rust avec KriKrixs 1.13

Référence : KriKrixs/backspace `07afa6c83568de0460e4f9b30f4717e26bb58668` (v1.13.0). Contrôle statique des chemins Rust/Tauri ; aucun test contre une instance n’a été exécuté pour cette revue.

## Résultats

| Affirmation / contrat | Code client vérifié | Statut | Conclusion |
|---|---|---|---|
| `Ready` accepte les champs ajoutés par le serveur | `crates/protocol/src/ws.rs:164-174` (`#[serde(flatten)] extra`) et test `crates/protocol/src/ws.rs:690-712` | CONFIRMÉ | `dmPins`, `dmPinsUpdatedAt`, `unreadMentionCounts` et les futurs champs sont conservés dans `extra`; aucune modification du DTO n’est requise. |
| `dm_pins_updated` est toléré sans interrompre le flux | `crates/protocol/src/ws.rs:415-416, 618`; `src-tauri/src/state.rs:200-213` | CONFIRMÉ | Le parseur typé donne `Unknown`, mais Tauri conserve, expurge des secrets puis émet la valeur JSON originale sur `backspace://session-event`. Le frontend peut donc traiter l’événement brut. `crates/core/src/ingest.rs` ne maintient pas de store de pins : un variant typé n’est pas nécessaire au backend actuel. |
| L’API DM pins est un contrat authentifié | Upstream `packages/server/src/routes/users.ts:1057-1073` (PUT `/api/users/@me/dm-pins`, `preHandler: authenticate`, réponse `{pins, updatedAt}`, événement multi-session) ; DTO upstream `packages/shared/src/types.ts:301-305` | ABSENT CÔTÉ RUST, NON BLOQUANT | Aucune route Rust correspondante dans `crates/transport/src/http.rs`; aucun consommateur/store Rust de pins n’existe. Le chemin frontend REST et son écoute d’événement brut restent nécessaires pour la fonctionnalité UI. Ne pas porter ces routes dans le backend sans consommateur. |
| Push Web absent du transport Rust | Upstream `packages/server/src/routes/push.ts:19-49` ; payloads et DTO `packages/shared/src/types.ts:333-376` | ABSENT CÔTÉ RUST, NON BLOQUANT | Pas de client Web Push/abonnement dans `crates/transport`; le plugin Tauri Notification (`src-tauri/src/lib.rs:121-122, 182`) est une notification locale et ne remplace pas le protocole Push navigateur. Hors périmètre du backend demandé tant que le frontend Tauri ne le requiert pas. |
| Les événements LiveKit / voix serveur n’ont pas changé entre 1.12 et 1.13 | Vérification de comparaison rapportée par OpenCode (constat fourni pour cette mission) ; le contrat client actuel est dans `crates/protocol/src/ws.rs:47-83, 223-267` | CONFIRMÉ PAR CONSTAT FOURNI | Pas de changement de DTO vocal à introduire pour cette montée de version. |

## Flux vocal et déconnexion — blocage P0

- Le protocole Rust sait encoder `voice_join`, `voice_leave`, `voice_status`, `voice_disconnect` : `crates/protocol/src/ws.rs:47-83`. Les validations métier (salon vocal, `CONNECT`, droits de modération) existent dans `crates/core/src/voice.rs:230-253, 341-353`.
- Le backend Tauri ne branche pas ce chemin : le handler IPC de `src-tauri/src/lib.rs:149-183` n’enregistre aucune commande voice/LiveKit ; les permissions de `src-tauri/permissions/app.toml:1-42` et la capability `src-tauri/capabilities/default.json:5-14` n’en déclarent aucune.
- Le client applicatif `crates/app/src/chat.rs:213-216` déclare le média indisponible; le moteur `crates/media/src/session.rs:26-29` exclut explicitement la signalisation `voice_join`/`voice_leave` et la gestion d’état. Les événements serveur de présence vocale sont toutefois décodés dans `crates/protocol/src/ws.rs:223-267` et appliqués aux stores dans `crates/core/src/ingest.rs:334-395`.
- Conséquence : aucun correctif de déconnexion vocale ne peut être considéré comme livré ou validé dans ce backend Tauri. La présence/protocole seul n’établit pas une session LiveKit, et aucun cycle join → disconnect → leave/cleanup n’est exposé par IPC. Cela bloque la validation de la P0 vocale ; le code WS Rust n’explique pas à lui seul le bug d’une intégration frontend/serveur.

## Auto-update Tauri

- Le client n’a pas de consommateur updater : aucune dépendance `tauri-plugin-updater` ni configuration `plugins.updater` dans `src-tauri/Cargo.toml` et `src-tauri/tauri.conf.json` ; aucun appel updater dans `src-tauri/src/`.
- La CI prépare conditionnellement le manifeste et les signatures à `.gitea/workflows/rc-matrix.yml:847-891`, mais précise elle-même que le client ne consomme pas encore ce flux (`:891`). Sans clés de signature, elle désactive la génération de `latest.json` (`:873-885`).
- Pré-requis avant activation : intégrer et épingler le plugin Tauri updater compatible avec la version Tauri du projet ; définir endpoint de manifeste par canal/plateforme, clé publique dans la configuration, génération et publication des signatures côté CI avec secret privé hors dépôt, et tests d’installation/mise à jour/rollback sur chaque plateforme distribuée. Une URL `latest.json` sans artefact signé et clé cliente ne constitue pas un updater utilisable. Ne pas activer l’auto-update avant ces preuves.

## Écarts et suites nécessaires

1. Aucun changement de DTO REST/WS n’est requis pour rendre le client tolérant aux champs et événement DM-pin 1.13 ; le relais JSON brut Tauri préserve déjà la compatibilité.
2. Push et DM pins n’ont pas d’implémentation transport Rust. Leur absence reste visible dans la matrice backend ; l’implémentation n’est nécessaire que si le client Rust/Tauri en devient le consommateur.
3. La voix Tauri/LiveKit n’est pas intégrée. Priorité P0 : attribuer l’intégration média et le cycle de déconnexion/cleanup, puis vérifier sur instance réelle et avec tests de reconnexion. Cette revue ne marque pas la voix comme fonctionnelle.
4. L’auto-update est seulement préparé côté CI, sans consommateur, signature activable ni validation réelle.

## Verdict

Alignement protocolaire 1.13 : compatible pour `Ready` et `dm_pins_updated`; routes DM pins/Push non implémentées mais non bloquantes pour les chemins consommés actuellement. P0 voix et auto-update restent non livrés/non validés. Pas de modification de `frontend/` ni de code Rust effectuée dans cette revue.

VERDICT: PROBLEMS — intégration vocale Tauri/LiveKit et validation du cycle de déconnexion manquantes; aucun consommateur updater Tauri.
