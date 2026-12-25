# Packaging

## Ce qui est en place

- `dist-workspace.toml` : configuration **cargo-dist 0.34.0**, validée par `dist plan`.
  Cibles : `x86_64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`,
  `x86_64-pc-windows-msvc`. Artefacts : `.tar.xz` (Linux, macOS), `.zip` (Windows), un
  `.sha256` par archive, `sha256.sum` et `source.tar.gz`. Contenu : binaire `backspace`,
  `README.md`, `LICENSE`, `CHANGELOG.md`.
- `Cargo.toml` : profil `[profile.dist]` (hérite de `release`, LTO « thin »).
- `bs_core::update` : comparaison de versions semver, lecture d'une release Gitea/GitHub
  (`tag_name`, `html_url`, `draft`, `prerelease`), report par version, capacité
  `Auto`/`Manual` (tout cas incertain = `Manual`). Pur, sans réseau.

Construire en local (installer l'outil : `cargo install cargo-dist --version 0.34.0 --locked`,
binaire `dist`) :

    dist plan
    dist build --artifacts=local --target x86_64-unknown-linux-gnu

Vérifié sur Linux x86_64 uniquement (archive produite, somme SHA-256 correcte, le binaire
démarre). Les trois autres cibles ne sont **pas** construites ici : dist les construit sur
des exécuteurs de leur OS.

## Ce qui n'est pas en place, et pourquoi

- **CI de release de dist** : `ci = []` et `installers = []`. Les paquets publiés sont ceux de
  l'application Tauri, construits par `.github/workflows/release.yml` ; dist ne sert qu'aux archives
  locales du client `peervox-app`.
- **Signature** : aucune. dist ne signe pas avec une clé maison : il sait faire des attestations
  GitHub (hébergement GitHub), la signature macOS (certificat Apple Developer) et Windows (service
  SSL.com), toutes avec des secrets de CI. Seules les sommes SHA-256 sont publiées. Les clés et
  certificats sont des secrets de classe C3 : ils ne passent jamais par Claude.
- **Mise à jour automatique** : non branchée. L'outil officiel de dist (`axoupdater`) lit un
  reçu laissé par les installeurs dist, donc demande ces installeurs. Sans eux :
  récupérer `GET https://api.github.com/repos/{owner}/{repo}/releases/latest` (format supposé, non vérifié
  contre un serveur réel), passer le JSON à `Release::from_json`, comparer avec `check_update`,
  puis proposer le lien de téléchargement (mode `Manual`). Installer automatiquement impose de
  vérifier la somme SHA-256 de l'archive avant de remplacer le binaire.
- Aucun paquet système (deb, rpm, msi, dmg).
