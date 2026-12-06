# Ajouter une langue au launcher

Ce guide est pour toi si tu veux traduire le launcher dans ta langue. **Pas besoin de savoir programmer.** Il te faut seulement un éditeur de texte (le Bloc-notes suffit ; [VS Code](https://code.visualstudio.com) est plus confortable).

> Ce guide traduit **le launcher** (les menus, les boutons). Le jeu, lui, reste dans la langue de la cartouche.

## 1. Copier le fichier français

Les traductions sont dans `src/i18n/locales/`. Il y a un fichier par langue :

```
src/i18n/locales/
  fr.json   ← le français, la référence
  en.json   ← l'anglais
```

Copie `fr.json` et renomme la copie avec le **code de ta langue** (deux lettres, en minuscules) :

| Langue | Fichier |
|---|---|
| Espagnol | `es.json` |
| Allemand | `de.json` |
| Italien | `it.json` |
| Portugais (Brésil) | `pt-BR.json` |

C'est tout pour l'enregistrer : le launcher trouve le fichier tout seul, et ta langue apparaît dans le menu **Langue** avec son nom écrit dans ta langue.

## 2. Traduire

Le fichier ressemble à ça :

```json
"home": {
  "continue": "Continuer",
  "lastPlayed": "Dernière partie · {{when}}"
}
```

**Ne traduis que le texte à droite des deux-points.** À gauche, c'est la *clé* : le launcher s'en sert pour retrouver la phrase, elle ne doit jamais changer.

```json
"home": {
  "continue": "Continuar",
  "lastPlayed": "Última partida · {{when}}"
}
```

### Les mots entre `{{ }}`

`{{when}}`, `{{count}}`, `{{player}}`… sont remplacés par une valeur quand le launcher s'affiche (« il y a 2 h », « 3 », « Mark »). **Garde-les exactement comme ils sont**, sans les traduire. Tu peux les déplacer dans la phrase si ta langue le demande.

### Les pluriels : `_one` et `_other`

Certaines clés existent en deux versions :

```json
"count_one": "{{count}} sauvegarde · {{game}}",
"count_other": "{{count}} sauvegardes · {{game}}"
```

- `_one` : pour 1 (« 1 sauvegarde ») ;
- `_other` : pour les autres nombres (« 3 sauvegardes »).

Certaines langues ont d'autres formes (`_few`, `_many` en polonais ou en russe, par exemple). Tu peux les ajouter : la liste des formes de chaque langue est sur [la page des pluriels d'i18next](https://www.i18next.com/translation-function/plurals).

### Si tu ne sais pas traduire une phrase

Supprime simplement sa ligne. Le launcher affichera la phrase en français à la place, et la vérification (étape 3) te la rappellera. Une traduction incomplète peut être envoyée : elle apparaît dans le menu avec son pourcentage (« Communauté · 86 % »).

### Quelques conseils

- Garde les guillemets droits `"` autour des textes. À l'intérieur d'un texte, utilise plutôt l'apostrophe typographique `’` et les guillemets de ta langue (« », “ ”…).
- Garde les virgules en fin de ligne, comme dans le fichier français.
- Les textes sont courts parce que les boutons sont petits : essaie de rester à une longueur proche du français.

## 3. Vérifier

Si tu as installé [Node.js](https://nodejs.org), lance dans le dossier du launcher :

```bash
npm run check-i18n
```

Tu obtiens l'avancement de chaque langue et la liste des problèmes :

```
es.json     86 %  (148/172)
  ⚠ manquante : mods.examples.wide.long
  ✗ variables différentes : home.lastPlayed (français : when)
```

- **⚠ manquante** : la phrase s'affichera en français. Ce n'est pas bloquant.
- **✗ en trop** : une clé qui n'existe pas en français (souvent une faute de frappe dans la clé).
- **✗ variables différentes** : un `{{ }}` a été traduit, supprimé ou mal recopié.

Les erreurs ✗ doivent être corrigées avant l'envoi.

Pour voir ta traduction dans le launcher : `npm install`, puis `npm run dev`, puis choisis ta langue dans le menu **Langue**.

Sans Node.js, ce n'est pas grave : envoie ton fichier, la vérification sera faite pour toi.

## 4. Envoyer

- Avec GitHub : ouvre une *pull request* qui ajoute ton fichier `src/i18n/locales/xx.json`.
- Sans GitHub : envoie ton fichier aux responsables du projet.

Merci pour ta traduction !

## Pour les développeurs

- Bibliothèque : [i18next](https://www.i18next.com) avec [react-i18next](https://react.i18next.com) ; configuration dans `src/i18n/index.ts`.
- Langue de référence et de secours : le français (`fallbackLng: "fr"`).
- Les fichiers de `locales/` sont chargés automatiquement (`import.meta.glob`) : rien à déclarer dans le code.
- Une nouvelle phrase : ajoute la clé dans `fr.json` **et** `en.json`, puis utilise `t("section.key")` dans le composant. Les clés (et les noms des `{{ }}`) sont en anglais, groupées par écran (`home.*`, `saves.*`…), et ne dépendent pas du texte.
- `npm test` lance la vérification des traductions : une clé en trop ou une variable différente fait échouer les tests.
