# M1 — Décision CSP : HTTPS seulement pour la V1

**Décision :** la CSP de `src-tauri/tauri.conf.json` n'autorise que `https:` et `wss:` pour `connect-src`, `img-src` et `media-src`. Pas d'ajout de `http:` ni `ws:` en V1. Instance de test `https://backspace-test.thelasky.fr` : couverte.

CSP courante (`app.security.csp`) :
`default-src 'self'; connect-src 'self' ipc: http://ipc.localhost https: wss:; img-src 'self' asset: http://asset.localhost https: data: blob:; media-src 'self' https: blob: data:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self' blob:; object-src 'none'; base-uri 'self'`.
(`http://ipc.localhost` et `http://asset.localhost` sont les schémas internes de Tauri sous Windows/Android, pas des accès réseau.)

## Raisons
1. **Secrets en clair.** Le client envoie `Authorization: Bearer <jeton>` à chaque requête et le mot de passe au login. En `http://`, ils transitent en clair.
2. **Contenu mixte et plateformes mobiles.** La page Tauri est un contexte sécurisé ; WebView2, WKWebView et WebKitGTK peuvent bloquer ou dégrader le contenu `http://` (comportement non vérifié ici, WebView absente). Android bloque le trafic en clair par défaut et iOS impose ATS : autoriser `http:` dans la CSP ne suffirait pas et il faudrait aussi des exceptions natives par plateforme, ce qui contredit la compatibilité mobile visée.
3. **Cohérence avec le backend Rust.** `auth_login` / `auth_register` refusent déjà les URLs non sécurisées (« URL d'instance non sécurisée »). La CSP aligne le frontend sur cette règle.
4. **Surface minimale** : toute ouverture de `connect-src` élargit ce que du contenu injecté pourrait exfiltrer.

## Conséquences
- Une instance en `http://` (ex. serveur local de développement) ne fonctionne pas dans le build Tauri.
- Le sélecteur d'instance (`InstancePicker`) accepte la saisie ; l'échec apparaît ensuite à la connexion. Le commande Rust `instance_url_set` accepte encore `http://` (`normalize_instance_url`) : cohérent avec la CSP si on la durcit en refusant `http://` ici aussi (à décider ; non modifié, hors périmètre `frontend/`).
- Développement local : `pnpm dev` proxifie `/api`, `/uploads` et `/ws` côté Vite vers `BACKSPACE_INSTANCE_URL` ; une instance locale `http://localhost:3005` reste utilisable dans ce mode. Hypothèse non vérifiée en `tauri dev` : la CSP de `tauri.conf.json` s'appliquerait aux ressources servies par Tauri et non au `devUrl`.
- Une exception `http://localhost` pourra être rouverte pour un profil de debug distinct si le besoin apparaît (décision humaine, avec revue sécurité).

## Limites
- Rien de tout cela n'a été éprouvé dans une WebView réelle (hôte sans WebKitGTK).
- `style-src 'unsafe-inline'` est conservé car l'UI upstream utilise des styles en ligne (React `style={…}`) ; à réexaminer séparément.
