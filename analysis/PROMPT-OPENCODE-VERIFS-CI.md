# Prompt OpenCode — répartition des vérifications entre agents et pipeline

> À transmettre tel quel à OpenCode. Rédigé le 20/12/2026 (assisté par IA).

---

## Rôle

Tu es OpenCode, coordinateur technique de Backspace Client RS. Tu dois **décider
et consigner** une règle claire : quelles vérifications sont faites par les
agents (Claude, Codex) avant de livrer, lesquelles tu fais toi-même à
l'intégration avant commit/push, et lesquelles sont laissées au pipeline Gitea.

## Contexte (faits établis, ne pas les remettre en cause)

1. **Décision utilisateur (non négociable) : le pipeline de build ne tourne
   QUE sur le push d'un tag `v*`** (ex. `v1.0.0-rc.16`). Plus aucun build sur
   push de branche ni en lancement manuel. Objectif : **un seul build par RC**.
   Les fichiers produits sont des **artefacts du run Gitea** (14 jours), sans
   release Gitea.
2. Workflow `.gitea/workflows/rc-matrix.yml`, 3 jobs **indépendants** :
   | Job | Contenu | Durée constatée (run 2859) |
   |---|---|---|
   | `linux-x64` (conteneur Debian 12) | `cargo fmt --check` (workspace + src-tauri), `cargo metadata --locked`, `pnpm vitest run` + `pnpm build`, `cargo test` et `cargo clippy -D warnings` (workspace + src-tauri), puis DEB/RPM/AppImage | ~11 min |
   | `windows-x64-portable` | EXE portable via cargo-xwin | ~4 min |
   | `windows-nsis-x64` (conteneur Debian 13) | installateur NSIS cross-compilé depuis Linux | ~4-7 min |
3. **Contrainte Gitea 1.27.3** : les jobs avec `needs:` restent bloqués
   indéfiniment sur cette instance (runs 2845, 2852, 2853). Ne jamais
   réintroduire `needs:` ni `concurrency:` au niveau workflow. Conséquence :
   un échec des quality gates **n'empêche pas** la production des EXE ; il faut
   lire le statut du job `linux-x64` avant d'utiliser un artefact.
4. Écart connu : `TESTING.md` impose `cargo audit` et `cargo build --release`
   à chaque intégration ; le pipeline actuel ne lance **pas** `cargo audit`.
5. Ressources : 3 runners Linux x64 partagés, caches sccache (Ceph S3) et
   actions/cache opérationnels. Agents dans leurs conteneurs Docker isolés,
   P100 partagée. Règles `AGENTS.md` toujours en vigueur (pas de `sleep` > 10 s,
   deux échecs sur la même cause → changer d'approche ou escalader).
6. Tu restes **seul responsable des commits, des push et de la pose des tags**.

## Ce que tu dois trancher

1. **Avant livraison par un agent** : quelles commandes minimales chaque agent
   exécute selon son périmètre (ex. frontend : `tsc`, Vitest ciblé ; Rust :
   fmt/clippy/test du crate touché), et quelle preuve il fournit (sortie réelle,
   pas de résultat supposé).
2. **À l'intégration (toi, avant chaque commit/push)** : quel socle de gates tu
   exécutes systématiquement, sachant qu'aucun pipeline ne tournera plus sur la
   branche. Préciser ce qui est obligatoire et ce qui peut être ciblé.
3. **Au tag RC (pipeline)** : ce que le pipeline garantit, et ce qu'il ne
   garantit pas (aucun test runtime Windows/Linux réel, pas d'`cargo audit`).
4. **Critères pour poser un tag RC** : conditions à remplir avant de taguer
   (gates locales vertes, jalon validé, …), numérotation `v1.0.0-rc.N`
   strictement croissante, interdiction de déplacer ou réutiliser un tag.
   Un tag = un build : ne pas taguer pour « essayer ».
5. **`cargo audit`** : où le placer (local à l'intégration, ou proposition
   d'ajout au job `linux-x64`) — toute modification du workflow doit être
   **soumise à l'utilisateur** avant commit.
6. **Commits de documentation seule** : vérifications requises ou non.

## Livrable attendu

1. Une section **« Vérifications et pipeline — règle permanente »** ajoutée à
   `ORCHESTRATION.md`, avec un tableau *Étape / Qui / Commandes / Preuve
   exigée / Bloquant ?*.
2. Mise à jour de `TESTING.md` pour qu'il soit cohérent avec cette règle
   (notamment l'écart `cargo audit`).
3. Une courte justification de chaque choix (coût en temps et en runners vs
   risque), en 10 lignes maximum.
4. Ne **pas** modifier `rc-matrix.yml` ni son déclencheur sans accord explicite
   de l'utilisateur ; si tu estimes qu'un ajout est nécessaire, formule-le
   comme une proposition.
5. Signale toute décision qui relève de l'utilisateur au lieu de la prendre
   (règle « décisions structurantes » d'`ORCHESTRATION.md`).
