# Deux PC confiés à Claude : fluidité et stabilité d'une session

Ce document est la feuille de route d'une session Claude Code qui tourne dans un conteneur du réseau local et pilote deux PC Windows réels. La première partie est pour Victor, tout le reste pour elle.

## 1. Mise en place

**Les machines.** Deux PC qui ne contiennent rien de personnel, branchés par câble au même réseau, sous Windows 11, avec une GTX 1050 Ti chacun : **PC A**, un i3-14100, et **PC B**, un i5-7600 (que Microsoft ne prend pas officiellement en charge : sur lui, aucune grosse mise à jour de Windows pendant une campagne). Une adresse fixe pour chacun, réservée dans la box. Une image du disque faite avant.

1. **L'écran** : un adaptateur HDMI « écran fantôme » sur la sortie de la GTX. S'il y en a d'autres, un sur la sortie de la carte mère, avec la puce Intel activée dans le BIOS : elle s'essaie alors aussi.
2. **Le conteneur** : celui où Claude Code tourne déjà. Rien à y installer d'avance ni à y changer.
3. **ZyrDesk** sur les deux PC, depuis les [Releases](https://github.com/Victor-root/ZyrDesk/releases), et un compte ZyrDesk réservé aux essais, le même sur les deux.
4. **La session Windows ouverte toute seule** au démarrage, avec [Autologon](https://learn.microsoft.com/sysinternals/downloads/autologon), l'outil de Microsoft.
5. **Lancer Claude** dans un clone de ZyrDesk, sur `develop`, avec ce premier message : « Suis docs/testing/DEUX-PC.md. PC A : son adresse. PC B : son adresse. »
6. Claude lance `perf/two-pcs/prepare-lxc.sh`, qui n'ajoute que les outils manquants et une clé SSH à part (`~/.ssh/zyrdesk-bench`), et donne une ligne à coller sur chaque PC, dans PowerShell ouvert en administrateur. Lui rendre le nom et l'adresse que chaque PC affiche à la fin.

**Ce que ces accès permettent.** Le conteneur sert à d'autres travaux et voit tout le réseau de la maison, comme les deux PC, dont Claude devient administrateur. Rien de technique ne l'arrête donc aux deux PC : c'est la règle 1 ci-dessous qui le fait.

**Ce qui reste à la main.** Ni prise connectée ni réveil par le réseau : un PC entièrement figé attend qu'on appuie sur son bouton.

## 2. Règles

1. Rien d'autre que ces deux PC : aucun autre appareil du réseau n'est cherché, sondé ni joint, depuis le conteneur comme depuis les PC. Du conteneur, rien de ce qui existait n'est changé : ni réseau, ni pare-feu, ni services, ni autres projets.
2. **Jamais d'arrêt, de veille ni de veille prolongée** : seulement `Restart-Computer`. Rien ne rallumerait le PC.
3. Ce qui coupe le réseau d'un PC se remet tout seul : le rétablissement est programmé (tâche planifiée du compte système) **avant** la coupure. Un veilleur redémarre de toute façon le PC, une seule fois, après un quart d'heure sans réseau.
4. Ni BIOS, ni partition, ni pilote réseau. Un pilote graphique ne change que si l'essai porte sur lui, un PC à la fois.
5. Un PC qui ne répond plus vingt minutes : le dire à Victor, continuer ce qui se fait avec l'autre.
6. Rien de personnel dans le dépôt : ni noms, ni adresses, ni empreintes, ni journaux bruts.
7. Une correction suit les règles du dépôt ([CLAUDE.md](../../CLAUDE.md)) : une cause prouvée par une mesure, un essai, un commit. Jamais une série de réglages au hasard. La mesure est refaite, avant et après, dans les mêmes conditions.

## 3. Agir sur les PC

- **Se connecter** : `ssh -i ~/.ssh/zyrdesk-bench nom@adresse`. Le PC n'accepte que cette clé, depuis ce conteneur : si l'adresse du conteneur change, la ligne est à recoller.
- **SSH n'a pas d'écran.** Il ouvre une session à part, où une fenêtre ne s'affiche nulle part. Tout ce qui se voit, ZyrDesk compris, se lance par une tâche planifiée au nom de la personne (`New-ScheduledTaskPrincipal -LogonType Interactive`).
- **Une session sans fenêtre** : `zyr-cli connect` ouvre une vraie session, décode chaque image et affiche ce qu'elle coûte chaque seconde. Il ne dessine rien : il ne juge ni l'affichage ni la fluidité à l'écran, qui se mesurent avec la fenêtre.
- **Compiler** : le conteneur compile pour Windows (`--release --target x86_64-pc-windows-gnu`), ce qui suffit pour chercher et comparer. Une mesure qui fait foi se prend sur la version publiée, compilée autrement.
- **Les deux moitiés viennent du même commit**, service et fenêtre compris.
- **Les journaux** sont dans `data\logs`, à côté du programme. Les lire en entier avant de conclure, des deux côtés.

## 4. Où sont les chiffres

Seuils et définitions : [perf/GATES.md](../../perf/GATES.md). Mesures du lecteur : images par seconde, `latency_ms`, `frame_interval_p99_ms`, images perdues et remplacées. Étiquettes `pace`, `tunnel` et `flow` du journal. `zyr-cli bench` pour le tunnel seul. Compteurs de Windows pour le processeur, la carte graphique et la mémoire.

Un chiffre ne vaut que répété : trois passages au moins, la médiane et le pire, avec la version, les réglages et le sens (A vers B, ou B vers A).

## 5. Les essais

Dans cet ordre : rien ne se mesure sur une base qui ne tient pas. Chaque ligne se fait dans les deux sens.

### 5.1 La base

| Essai | Attendu |
|---|---|
| `zyr-cli doctor` sur les deux PC | Tout est vert, NVENC trouvé |
| Session de 10 min en 1080p60, écran animé | Aucune coupure, G-frame tenu |
| G-start, 10 ouvertures | Médiane <= 4 s |
| `zyr-cli bench` à 40 et 80 Mb/s | G-lat et G-cpu tenus |

### 5.2 Fluidité et latence

- **Ce qui est filmé** : bureau immobile, texte qui défile, vidéo, scène 3D légère, puis scène 3D qui charge la GTX de l'hôte à 100 %. Ce dernier cas est celui d'un vrai jeu, et le plus dur.
- **Réglages** : 1080p60, 1440p60, 1080p120 si l'écran fantôme le permet ; H.264 et HEVC ; 10, 20, 40, 80 Mb/s. L'AV1 n'est pas encodé par ces cartes : vérifier qu'il se refuse proprement.
- **Cartes** : GTX vers GTX d'abord. Puis, si la puce Intel est active, l'écran sur la carte mère, comme hôte et comme client.
- **Régularité** : une saccade se date et se rattache à une cause, en recoupant les journaux des deux PC : capture, encodage, tunnel, décodage, affichage.
- **Latence des commandes** : de l'injection d'une touche côté client au changement d'image qui lui revient. À écrire si l'outil manque.
- **Question ouverte** : la charge 3D de la carte graphique a déjà été vue vers 90 % sans explication. Trouver quel programme la produit et pourquoi.

### 5.3 Endurance

- 8 h de session animée, puis 8 h de session immobile. Relever chaque minute la mémoire, les poignées, le processeur et la latence de chaque programme. Rien ne monte sans redescendre, et l'horloge des deux PC ne fait pas dériver le son.
- 200 ouvertures et fermetures, puis 50 fermetures brutales (programme tué). Aucun moteur orphelin, aucun écran virtuel ni réglage de l'hôte laissé changé.

### 5.4 Pannes

| Panne | Attendu |
|---|---|
| Réseau coupé 2 s, 10 s, 60 s, d'un côté puis de l'autre | Reprise toute seule, ou fin dite clairement |
| Perte de 0,5, 1, 2 et 5 % ; retard de 10, 25, 50 ms ; gigue ; débit limité | G-loss tenu, la latence redescend après coup |
| Service, moteur ou lecteur tué | Reprise ou fin dite, jamais une image figée sans un mot |
| Hôte redémarré en pleine session | Reprise dès l'écran de connexion |
| Écran verrouillé, invite administrateur | Visibles et utilisables |
| Résolution, cadence ou écran changé pendant la session | L'image suit |
| Pilote graphique relancé (Ctrl+Win+Maj+B) | L'image revient |
| Processeur, disque ou carte graphique saturés | La session passe avant, la latence reste bornée |
| Serveur injoignable | Une session ouverte continue ; en local, une nouvelle s'ouvre |
| Mise à jour demandée pendant une session | Elle attend la fin, puis s'installe et rouvre la fenêtre |

Les pertes et les retards se font sans rien installer sur les PC : un petit relais UDP dans le conteneur, entre le client et le port 47000 de l'hôte, qui jette et retarde ce qu'il porte. Il se mesure d'abord à vide.

### 5.5 Le reste d'une session

Clavier (Partagé, Immersif, touches réservées, Verr. Num), souris en Bureau et en Jeu, forme du pointeur, molette, son et son coupé, presse-papiers (texte, image, fichiers) dans les deux sens, statistiques, plein écran, écran virtuel sans aucun écran branché.

## 6. Ce que ces essais ne disent pas

- Le délai de l'écran et de la souris eux-mêmes : la mesure filmée au téléphone de [perf/GATES.md](../../perf/GATES.md) reste à faire à la main.
- La sensation en main, qui revient à Victor.
- Les cartes AMD, l'AV1 à l'encodage et le vrai Wi-Fi.

## 7. Rendre compte

- Un relevé par campagne dans `perf/baselines/`, sur le modèle de ceux qui y sont : matériel, version, réglages, chiffres.
- Une entrée dans [DECISIONS.md](../DECISIONS.md) quand une mesure change un choix.
- À Victor, en français et sans jargon, à la fin de chaque partie : ce qui tient, ce qui ne tient pas, ce qui est corrigé, et ce qui n'a pas pu être essayé.
