# OpenDesktop

Application de bureau modulaire en Rust, avec interface graphique. Pour
l'instant, c'est un autoclicker : un bouton démarre ou arrête les clics
automatiques, un clic gauche toutes les 30 secondes à la position du curseur.

## Télécharger

Télécharger [**OpenDesktop.exe**](https://github.com/Stux0day/OpenDesktop/releases/latest/download/OpenDesktop.exe)
(dernière version, Windows 64 bits), puis le lancer : rien à installer. Les
versions précédentes se trouvent dans les
[Releases](https://github.com/Stux0day/OpenDesktop/releases).

Au premier lancement, Windows peut afficher « Windows a protégé votre
ordinateur », car l'exe n'est pas signé : cliquer sur « Informations
complémentaires », puis sur « Exécuter quand même ».

## Utilisation

Après **Démarrer**, le premier clic a lieu au bout de 30 s, ce qui laisse le
temps de placer le curseur sur la cible. Le compte à rebours et le nombre de
clics s'affichent sous le bouton.

La croix ferme l'application. Le bouton **Réduire** range la fenêtre dans la
zone de notification (à côté de l'horloge) : elle disparaît de la barre des
tâches et les clics continuent. Un clic gauche sur l'icône rouvre la fenêtre ;
clic droit pour **Afficher** ou **Quitter**. Si l'icône n'apparaît pas, elle se
trouve parmi les icônes cachées (flèche **^**).

> Windows bloque les clics simulés vers une fenêtre lancée en administrateur,
> sauf si OpenDesktop est lui aussi lancé en administrateur.

## Compiler depuis les sources

Prérequis : Rust (toolchain MSVC) et Visual Studio Build Tools (C++).

```powershell
cargo run --release
```

L'exécutable se trouve ensuite dans `target\release\opendesktop.exe`. Il intègre
le runtime C de Microsoft (réglage dans `.cargo/config.toml`), donc il
fonctionne sur un autre PC sans rien installer.

## Tests

```powershell
cargo test
```

Les tests du moteur utilisent un faux backend : ils ne touchent pas à la souris.

## Publier une nouvelle version

GitHub Actions compile et publie les releases (`.github/workflows/release.yml`) :

1. Changer `version` dans `Cargo.toml` (par exemple `0.2.0`), lancer
   `cargo build` pour mettre `Cargo.lock` à jour, puis commiter les deux
   fichiers.
2. Créer le tag de la version et l'envoyer avec le commit :

   ```powershell
   git tag -a v0.2.0 -m "OpenDesktop 0.2.0"
   git push origin main v0.2.0
   ```

GitHub lance alors les tests, compile `OpenDesktop.exe` et publie la release.
L'onglet **Actions** du dépôt montre l'avancement. Si le tag ne correspond pas à
la version de `Cargo.toml`, rien n'est publié. Le texte affiché en tête de
chaque release se trouve dans `.github/release-notes.md`.

## Architecture

```text
src/
├── main.rs                 point d'entrée : ouvre la fenêtre
├── lib.rs                  liste des modules
├── config.rs               ClickerConfig : intervalle, bouton de la souris
├── input/
│   ├── mod.rs              trait ClickBackend, MouseButton, BackendError
│   └── enigo_backend.rs    vrais clics via la bibliothèque enigo
├── clicker/
│   ├── mod.rs              Clicker : start, stop, toggle, set_config, status
│   └── worker.rs           thread qui cadence les clics
└── gui/
    ├── mod.rs              options de la fenêtre
    ├── app.rs              contenu de la fenêtre, réduction vers la zone de notification
    ├── icon.rs             icône de l'application, dessinée par le code
    └── tray.rs             icône de la zone de notification et son menu (Windows)
```

Le moteur (`clicker`) tourne dans son propre thread et ne connaît ni
l'interface ni la façon dont les clics sont produits. L'interface (`gui`) se
contente d'envoyer des ordres au moteur et d'afficher l'état qu'il publie.

## Faire évoluer

| Évolution | Où intervenir |
|---|---|
| Choisir l'intervalle ou le bouton dans l'interface | `gui/app.rs` : modifier `self.config`, puis appeler `Clicker::set_config` (déjà prêt) |
| Nouveau réglage (position fixe, nombre de clics…) | Ajouter un champ à `ClickerConfig` et l'utiliser dans `clicker/worker.rs` |
| Nouvelle action du moteur (pause, raccourci clavier…) | Ajouter une variante à `Command` (`clicker/mod.rs`) et la traiter dans la boucle de `worker.rs` |
| Autre façon de cliquer | Implémenter `ClickBackend` et le passer à `Clicker::spawn` |
| Nouvelle entrée dans le menu de l'icône de notification | Ajouter un `MenuItem` et une variante de `TrayAction` (`gui/tray.rs`), puis la traiter dans `gui/app.rs` |
