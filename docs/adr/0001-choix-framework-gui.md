# ADR-0001 — Choix du framework GUI (Iced vs egui)

## Statut
Remplacé par [ADR-0007](0007-tauri2-et-reutilisation-frontend.md) à la suite de la directive de migration M0.

## Contexte
Le client natif Rust doit afficher de longues listes de messages (hauteur variable, scroll fluide), du texte riche, des surfaces voix/vidéo, et rester accessible (lecteurs d'écran) et saisissable (IME, y compris CJK). Sources : `analysis/rust-stack.md` (§ GUI), `analysis/ARCHITECTURE.md`.
Faits relevés (versions vérifiées le 16/12/2026) :
- **Iced 0.14.0** (MIT, wgpu, architecture Elm : état/message/update/view) ; accessibilité encore « en cours » ; empreinte mesurée ≈ 22 Ko/ligne (benchmark zortax, 3000 lignes).
- **egui/eframe 0.38.1** (mode immédiat) ; AccessKit sur Windows/macOS ; IME imparfait (CJK) ; ≈ 19 Ko/ligne.
- Slint 1.19 : licence (GPLv3 / royalty-free) à clarifier ; Dioxus/Tauri écartés pour le cœur (WebView).

## Decision
**Recommandation : Iced 0.14** comme cible, **egui 0.38 en repli**, la bascule étant conditionnée au résultat d'un spike chiffré (critères ci-dessous). En M0, la crate `ui` est un **stub sans dépendance GUI** : le choix n'est donc pas bloquant pour M0.

Arguments pour Iced : modèle Elm (états/messages testables sans rendu, cohérent avec un cœur événementiel WS), scroll/virtualisation prouvés en production (COSMIC), licence MIT, rendu wgpu uniforme.
Point faible : accessibilité non livrée → risque principal, à mesurer.

### Plan de spike (avant M1, ≤ 1 semaine par framework, binaire jetable hors workspace)
1. **Liste de messages** : 10 000 éléments, hauteur variable (texte multiligne, pièces jointes simulées), scroll continu + redimensionnement. Mesurer : p95 temps de frame (cible ≤ 16 ms), RSS après 10 000 lignes, CPU au repos (cible < 2 %).
2. **Saisie** : zone de texte multiligne, IME (japonais/chinois via fcitx5/ibus + Windows IME), emoji, collage ; noter les défauts bloquants.
3. **Accessibilité** : navigation lecteur d'écran (Orca/NVDA) sur une fenêtre test (liste + champ + bouton) ; présence de l'arbre AccessKit ; navigation clavier complète.
4. **Intégration vidéo** : afficher une texture/frame RGBA mise à jour à 30 ips (préfigure LiveKit).
5. **Critère de bascule vers egui** : Iced échoue sur (3) sans voie de contournement datée **ou** sur (1) (p95 > 16 ms). Critère inverse : egui échoue sur (2) pour CJK de façon bloquante.
Sortie : `analysis/spike-gui.md` + mise à jour de cet ADR (statut Accepté/Remplacé).

## Alternatives écartées
- **egui** : retenu en repli (AccessKit disponible, simple) ; mode immédiat plus difficile à tester, IME CJK imparfait.
- **Slint** : licence à clarifier avec AGPL-3.0 du projet.
- **Dioxus / Tauri** : WebView, contraire à l'objectif d'un client natif léger ; seule la réutilisation du client web serait un avantage, hors périmètre.

## Conséquences
- (+) M0 n'est pas bloqué : `ui` reste un stub, aucun couplage au framework.
- (+) Le cœur (`core`) est indépendant de la GUI : un changement de framework ne touche que `ui`/`app`.
- (−) Risque accessibilité si Iced est retenu ; à documenter dans le spike.
- Décision humaine requise (choix structurant, cf. ROADMAP autonomie).
