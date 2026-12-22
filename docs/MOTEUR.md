# Le moteur ZyrDesk

Ce document décrit le moteur que ZyrDesk écrit lui-même, en Rust, à la place de Sunshine et de Moonlight ([D219](DECISIONS.md), [D222](DECISIONS.md)). Il dit ce que fait chaque morceau, dans quel ordre, et pourquoi chaque choix a été fait. La priorité absolue ne change pas : la latence d'abord, puis la fluidité, les performances et la qualité d'image. Aucune commodité d'écriture ne passe devant.

## 1. En une image

```text
PC CLIENT                                              PC HÔTE
ZyrDesk.exe (la fenêtre)                               zyrdeskd (le service)
  une fenêtre d'image dans la fenêtre du produit          reçoit la session
  le lecteur (zyr-player) : décode, affiche, joue         lance le moteur hôte pour elle
        |  tube local protégé                                  |  tube local protégé
        v                                                      v
zyrdeskd (le service)  ==== le tunnel QUIC, direct ou relais ====  zyrdeskd --serve-a-session
                                                       (zyr-host, dans la session de l'écran,
                                                        compte système) : capture, conversion,
                                                        encodage, découpe, son, clavier, souris
```

Le tunnel, les identités, le relais, le serveur, l'écran virtuel, le presse-papiers et les fichiers ne changent pas : ils étaient déjà à nous. Ce qui change, c'est ce qui passait par les deux moteurs.

## 2. Les choix, et pourquoi

**Direct3D 11, pas Vulkan.** Victor penchait pour Vulkan ; le choix se fait sur ce que Windows fournit, pas sur une préférence. La capture de l'écran par Windows (Desktop Duplication, la seule qui voit les invites d'administration et l'écran de connexion) ne parle que Direct3D 11. Le décodage matériel le plus éprouvé sur les trois marques de cartes passe par Direct3D 11, et c'est lui que Moonlight utilise. L'affichage le plus direct sur Windows passe par DXGI, la couche d'affichage de Direct3D. Vulkan obligerait à traduire l'image à chaque bout, capture et affichage, et chaque traduction coûte du temps ou une copie. Direct3D 11 est donc le chemin le plus court, et il n'ajoute rien à installer : Windows l'a déjà.

**FFmpeg 9.0.2, compilé par nous, réduit au moteur.** FFmpeg est la bibliothèque qui parle aux encodeurs matériels des trois fabricants (NVENC chez Nvidia, AMF chez AMD, Quick Sync chez Intel), avec x264 en secours logiciel, et aux décodeurs matériels. C'est ce que Sunshine et Moonlight utilisaient déjà. Nous en faisons notre propre version, la dernière stable, avec seulement ce qui sert : trois fichiers, rangés dans `vendor/ffmpeg`, chargés au démarrage du moteur. Rien à installer sur le PC de Victor, et le script qui les refait est dans `packaging/ffmpeg`.

**Des tubes locaux, plus aucun port.** Le moteur ne parle à personne sur le réseau. Chaque moitié parle au service de sa machine par un tube nommé dont Windows lui-même garde la porte : sur l'hôte, seul le compte système peut l'ouvrir ; sur le client, seul le compte système et la personne qui a demandé la session. Les sept ports des anciens moteurs, les adresses `127.77.x.y` et les règles de pare-feu qui leur étaient dédiées disparaissent.

**Plus d'appairage.** Les deux ordinateurs se sont déjà reconnus dans le tunnel, par leurs empreintes. Le code à quatre chiffres que les moteurs échangeaient en plus ne prouvait rien de plus et causait des pannes ; il n'existe plus.

**L'image dans la fenêtre du produit.** L'image se dessine dans une fenêtre qui appartient à ZyrDesk, dans le même programme que le bouton flottant. Plus de seconde fenêtre à accrocher à la nôtre, plus de clavier à se disputer entre deux programmes, plus de raccourcis simulés pour parler au lecteur : le menu appelle directement le lecteur.

## 3. Le trajet d'une image

1. **Capture.** Le moteur hôte demande à Windows la dernière image de l'écran choisi, directement dans la mémoire de la carte graphique. Il la reçoit dès que Windows l'a composée. Un écran que Windows liste mais qui ne donne ni image ni mouvement de curseur au bout d'une seconde et demie est dit au service, qui décide quoi en faire ([D245](DECISIONS.md)) : le moteur n'arrange jamais les écrans. Une duplication que Windows fait mourir avant sa première image, fois après fois, n'est pas refaite en boucle : les essais s'espacent, la liste des écrans est relue d'une fabrique neuve et le périphérique est refait tous les dix arrêts ([D259](DECISIONS.md)).
2. **Cadence.** Une image capturée part tout de suite, sauf si elle arrive plus vite que la cadence de la session (alors seule la plus récente part). Quand l'écran ne bouge plus et que « Fluide » est choisi, l'image précédente est renvoyée à la cadence exacte de la session, pour que le curseur et la qualité s'affinent ; une vraie image ne cède jamais sa place à une répétition. Répétitions et vraies images se partagent la même cadence : une vraie image part toujours tout de suite, mais elle prend la place de la répétition suivante. Un écran qui change un peu moins vite que la cadence (une vidéo à 50 images par seconde dans une session à 60) n'est donc pas envoyé deux fois par changement. Avec « Économe », rien n'est renvoyé : l'hôte dit seulement au client, dix fois par seconde, que l'écran n'a pas bougé depuis la dernière image envoyée. Sans cela, le client prendrait ce silence pour une image figée.
3. **Conversion.** La carte graphique convertit l'image du format de l'écran vers celui des encodeurs (NV12, couleurs BT.709), la met à la taille de la session et y dessine le curseur quand c'est l'hôte qui doit le montrer. Une seule passe, sans que l'image quitte la carte.
4. **Encodage.** L'encodeur matériel de la carte (ou x264 en secours) encode l'image sans image différée, sans anticipation et avec un débit qu'une image ne dépasse pas. Sur une carte NVIDIA, l'encodeur jette d'abord un coup d'oeil à l'image en quart de taille, pour que son budget tienne ([D263](DECISIONS.md)). Une image clé n'est produite qu'au début et quand le client la demande ; un changement de débit n'en coûte pas, notre FFmpeg étant corrigé pour cela sur les cartes NVIDIA ([D339](DECISIONS.md)). Sur une carte NVIDIA, le moteur demande au pilote de garder la carte à pleine vitesse pendant la session, comme Sunshine le faisait : laissé à lui-même, le pilote la ralentit au bout de deux secondes, et l'encodage passe de 2 à 8 ou 10 ms par image ([D229](DECISIONS.md)).
5. **Découpe et correction d'erreurs.** L'image encodée est découpée en paquets qui tiennent dans le tunnel, et 20 % de paquets de réparation sont ajoutés (Reed-Solomon) : n'importe quels paquets en nombre suffisant reconstruisent l'image, sans rien redemander. Une petite image part en paquets d'un peu plus de la moitié de la taille permise : le transport ne peut alors jamais en ranger deux dans le même envoi, et une perte n'emporte qu'un morceau, jamais un morceau et sa réparation ensemble ([D223](DECISIONS.md)).
6. **Tunnel.** Les paquets partent en datagrammes QUIC, chiffrés une seule fois, direct ou par le relais. Pendant toute session, le service de chaque ordinateur demande à ses cartes Wi-Fi connectées de ne plus chercher d'autres réseaux et de passer en mode streaming, comme Moonlight le faisait côté client : laissée à elle-même, une carte quitte son canal par moments et n'entend plus rien, 130 ms toutes les 1,7 s sur le portable du 25 septembre. Windows retire ces demandes tout seul quand le service les lâche, et une carte qui se reconnecte pendant la session est redemandée aussitôt ([D230](DECISIONS.md)).
7. **Réassemblage.** Le client reconstruit chaque image dès que tous ses morceaux sont là, ou dès qu'assez de morceaux permettent de réparer les manquants.
8. **Décodage.** Le décodeur matériel de la carte du client décode dans la mémoire de la carte.
9. **Affichage.** L'image est dessinée dans la fenêtre du produit, aux proportions exactes, au rythme de l'écran : une image par rafraîchissement au plus, dans l'ordre où elles arrivent ([D228](DECISIONS.md)). Chaque rafraîchissement a sa fenêtre, ouverte juste après le rafraîchissement précédent et fermée 6 ms avant le sien, plus tôt si Windows dit qu'une image a raté le sien. Une image décodée pendant la fenêtre d'un rafraîchissement encore libre est présentée tout de suite ; les autres attendent la fenêtre suivante. Une image en retard coûte un rafraîchissement qui remontre la précédente, jamais un désordre. Quand toutes les images des deux dernières secondes auraient pu passer un rafraîchissement plus tôt, une est sautée pour reprendre ce rafraîchissement. Une image que l'hôte a renvoyée, faute de changement sur son écran, ne fait jamais attendre une plus neuve : elle lui cède sa place, qu'elle attende encore ou qu'elle soit déjà présentée pour un rafraîchissement pas encore venu. Le rythme de l'écran se tire, par des médianes, des rafraîchissements que Windows date : un rafraîchissement daté de travers ne dérègle rien ([D229](DECISIONS.md)). Chaque rafraîchissement est repéré par son heure, jamais par le numéro que Windows lui donne : un écran resté sans image nouvelle peut sauter un numéro, et quand le compte de Windows et son horloge ne concordent plus, rien n'est jugé sur ce qu'il en dit jusque-là. Tant que Windows n'a pas dit quand l'écran se rafraîchit, ou quand des images se sont entassées derrière un arrêt, seule la plus récente est présentée ; et des images que le réseau lâche ensemble, décodées à moins d'un quart de rafraîchissement d'écart, ne s'attendent pas l'une l'autre : la plus récente prend la place de celle qui attend ([D230](DECISIONS.md)).

Chaque paquet porte l'heure de capture : le client connaît donc la latence de bout en bout de chaque image, pas seulement le temps du réseau.

## 4. Quand un paquet se perd

La réparation vient d'abord des paquets de réparation, sans attendre. Si une image ne peut vraiment pas être reconstruite, le client ne montre pas d'image abîmée : il garde la dernière image juste, demande une image clé une seule fois (redemandée au bout d'un quart de seconde si rien n'arrive, jamais en rafale), et reprend dès qu'elle arrive. C'est la leçon de [D136](DECISIONS.md) : une demande par image reçue avait saturé le lien au pire moment.

## 4 bis. Quand la route ne porte pas le débit

Le débit choisi est un maximum, pas une promesse de la route. Le lecteur mesure chaque image à son arrivée : le temps qu'elle a mis à venir entière, moins le temps le plus court qu'un premier paquet a mis sur les dix dernières secondes, dit combien elle a attendu dans le lien le plus étroit. Quand les images arrivent durablement plus lentement qu'elles ne partent (trois de suite et en moyenne sur un cinquième de seconde), ou que trois se perdent dans la seconde, il demande au moteur hôte de rester sous un plafond, un peu au-dessous de ce qui arrive vraiment, et l'encodeur suit dès l'image suivante. Les images qui attendent derrière une image clé ne comptent pas contre la route tant qu'elles s'écoulent. Une route qui marque une pause n'est pas une route pleine : une carte Wi-Fi qui balaie les canaux ou s'assoupit retient tout ce qui part pendant ce temps et le lâche d'un coup ; seule la première image retenue compte, celles qui arrivent avec elle ne disent rien de plus ([D320](DECISIONS.md)). Une route qui cale de temps en temps, puis rend au compte-gouttes ce qu'elle a retenu, n'est pas pleine non plus : le temps entre le premier et le dernier paquet d'une image dit à quelle vitesse la route la fait passer, et une route qui passe les images au moins trois fois plus vite que le flux n'arrive n'est pas celle qui déborde ([D321](DECISIONS.md)). Le plafond remonte quand la route reste calme : de 25 % toutes les deux secondes loin de ce qu'elle a porté, de 8 % toutes les six secondes près de ce débit, jamais au-dessus de 95 % de ce qu'elle a porté pendant trente secondes, et il disparaît en atteignant le débit choisi. Changer le débit, à la main, l'efface. Le calcul vit dans `zyr-media` (`road`), essayé contre une route simulée ([D265](DECISIONS.md)).

## 5. Le son

L'hôte enregistre ce que la carte son joue, avant son propre volume et sa propre coupure : couper les enceintes de l'ordinateur d'en face garde donc le son de la session ([D61](DECISIONS.md)). Il l'encode en Opus par tranches de 10 ms. Le client le joue avec une petite réserve de deux tranches, et une tranche perdue est remplacée plutôt qu'attendue : le son d'avant s'éteint, celui d'après remonte, sans coupure nette. Une réserve restée trop longue deux secondes d'affilée perd une tranche, fondue dans la suivante ([D346](DECISIONS.md)). Le son a sa propre file et son propre fil : il ne retarde jamais l'image. Sans carte son chez le client, rien n'est ouvert, et rien n'est attendu ([D211](DECISIONS.md) à [D214](DECISIONS.md)).

## 6. Clavier et souris

Le client envoie les touches par leur place sur le clavier (code de balayage), jamais par leur lettre : un A d'un clavier AZERTY reste la touche du A. Tout passe par un flux fiable et ordonné, pour qu'une touche relâchée ne se perde jamais. Le mode « Immersif » prend Alt+Tab, Windows, Impr. écran et Alt+F4 pour la session, sans jamais avaler Alt, Ctrl ou Maj, dont les raccourcis de ZyrDesk ont besoin ([CLAVIER.md](CLAVIER.md)). À la perte du clavier, à la fin de la session ou à la perte du lien, tout ce qui est enfoncé est relâché, des deux côtés : l'hôte relâche lui-même ce qu'il a appuyé si le lien se tait ([D198](DECISIONS.md)).

La souris « Bureau » envoie une position absolue et le client montre son propre curseur, avec la forme de celui d'en face : pas d'aller-retour derrière la main. Un curseur qu'un programme dessine lui-même (la bulle de Chrome qui simule un doigt, un pinceau, un viseur) n'est aucune des formes du système : le moteur hôte en envoie alors l'image, et le client en fait son curseur, à l'échelle où l'écran d'en face est montré ([D260](DECISIONS.md)). La souris « Jeu » envoie des déplacements relatifs lus directement sur la souris, et c'est l'hôte qui dessine son curseur dans l'image ; ceux d'une souris très rapide, à moins d'une demi-milliseconde les uns des autres, sont additionnés ([D344](DECISIONS.md)).

## 7. Ce qui passe dans le tunnel

| Canal | Contenu | Fiabilité |
|---|---|---|
| Flux « moteur » | Messages du lecteur et du moteur hôte : demande de session, changements en direct, demande d'image clé, plafond de la route, écran immobile, touches et souris, image d'un curseur sans nom, mesure de l'aller-retour | Fiable et ordonné |
| Datagrammes « vidéo » | Paquets d'images et paquets de réparation | Non fiable, réparé par la correction d'erreurs |
| Datagrammes « son » | Tranches Opus numérotées | Non fiable, tranche perdue remplacée |
| Canal ZyrDesk | Les questions du produit, inchangées : écran de l'hôte, débit, codecs, presse-papiers, fichiers, journal, Ctrl+Alt+Suppr, verrouillage | Fiable |

## 8. Changer en direct

Tout se change pendant la session, sans bouton « Appliquer » ([D117](DECISIONS.md)) : le débit est appliqué à l'encodeur en place quand il le permet ; la taille, la cadence et le codec refont l'encodeur et le décodeur dans la même fenêtre ; l'écran filmé change sans rien relancer. Le moteur ne redémarre jamais pour un réglage.

## 9. La mesure

Le lecteur tient ses mesures cinq fois par seconde, indépendamment du décodage, pour qu'elles continuent de parler quand l'image se fige : images par seconde, temps de décodage et d'affichage, temps de l'hôte, aller-retour du réseau, débit, images perdues ou remplacées, temps depuis la dernière image, et deux mesures nouvelles : la latence de bout en bout, de la capture à l'affichage, et l'intervalle entre deux images affichées (le seuil G-frame de [perf/GATES.md](../perf/GATES.md)). Le bandeau « Statistiques », le menu et les voyants les lisent directement, sans fichier. L'intervalle entre images n'y est pas encore affiché.

Ces moyennes cachent justement ce qui fait une image saccadée : une image un peu en retard et la suivante un peu en avance tombent sur le même rafraîchissement de l'écran, la première n'est jamais vue, et l'écran montre deux fois celle d'avant, sans que le compte de 60 par seconde bouge. Le journal reçoit donc aussi chaque seconde en entier, image par image, sous des étiquettes qui suivent les mêmes images d'un bout à l'autre, numérotées comme l'hôte les numérote ([D227](DECISIONS.md)), et ce que fait l'ordinateur autour :

| Étiquette | Où | Ce qu'elle dit, chaque seconde |
|---|---|---|
| `pace` | Moteur hôte | L'écart entre deux images envoyées, le temps passé chez l'hôte (attente, dessin, encodage, remise au tube), la taille, ce que l'écran a donné et quand, le retard pris sur la cadence, ce qui a été jeté ; ce que la capture et l'encodeur ont fait de la seconde (mises à jour de l'écran repliées dans une image prise en retard, attentes sans rien, débit produit contre débit demandé, encodages sans paquet, pourquoi chaque image clé est partie) ; et en fin de session, le temps passé dans le tube |
| `tunnel` | Chaque service | Ce qui est entré dans le tunnel ou en est sorti, ce qui a attendu dans le service, et ce que la connexion mesure du chemin : aller-retour, paquets envoyés et reçus, pertes |
| `flow` | Lecteur | Quand chaque image est arrivée entière, combien de temps après sa capture, l'écart entre son premier et son dernier paquet, son décodage, sa présentation, et ce que l'écran en a vraiment montré, rafraîchissement par rafraîchissement, d'après Windows ; puis le rythme de l'affichage : les images présentées aussitôt ou gardées pour leur rafraîchissement et combien de temps, celles sautées, les images renvoyées qui ont cédé leur place, celles que l'écran n'a pas permis de juger, et combien de temps avant un rafraîchissement sa fenêtre se ferme |
| `vitals` | Chaque service, pendant une session | Ce que fait l'ordinateur lui-même : la part du processeur utilisée et par quels programmes, ce que le système a compté d'UDP (datagrammes reçus, non délivrés, sans destinataire) et d'IP (paquets jetés), ce que la carte réseau qui joint l'autre ordinateur a porté et perdu (octets, paquets, rejets, erreurs, vitesse négociée), et ce que le service tient lui-même : poignées, fils, mémoire ([D342](DECISIONS.md)) |
| `measures` | Lecteur | Les chiffres du bandeau sur une ligne, et ce que les compteurs ont gagné depuis la ligne d'avant : images entières, réparées, perdues, décodées, montrées, remplacées, cédées, passées en attendant une image clé, paquets jetés entre le tube et le fil de l'image, son. Écrite chaque seconde, même quand aucune image ne vient : c'est la seconde où l'image s'arrête qu'on veut avoir |

Une image perdue dit ce qu'elle avait au moment où l'assembleur l'a abandonnée : combien de morceaux sont arrivés, combien il en fallait, combien l'hôte en avait envoyé, si c'était une image clé, combien de temps elle a été attendue, et pourquoi elle est abandonnée (une image plus récente arrive depuis le délai de tolérance, ou trop d'images plus récentes attendent derrière elle). Aucun morceau arrivé : l'image ne s'est jamais rendue jusqu'ici, à chercher chez l'hôte (`pace`) puis dans le tunnel (`tunnel`). Des morceaux arrivés en nombre insuffisant quand le délai est passé : une perte en route, ou un réseau qui livre par à-coups. Une file trop pleine : le lecteur qui ne suit plus. Chaque demande d'image clé dit pourquoi elle est faite, et l'arrivée de l'image clé dit après combien de temps, combien de demandes et combien d'images passées ([D250](DECISIONS.md)).

Au début de chaque session, le journal dit d'où l'on part. Chaque service écrit une ligne `vitals` qui dit ce qu'est son ordinateur : Windows et sa version, le processeur, la mémoire, le mode d'alimentation et le secteur ou la batterie, les cartes graphiques avec leur pilote. Le moteur hôte (`engine`) et le lecteur (`player`) disent ce qu'ils ont obtenu de Windows pour la session (écran gardé éveillé, minuteries à la milliseconde, priorités) et de combien une attente d'une milliseconde se réveille en retard dans leur processus. Un réveil en retard de plusieurs millisecondes veut dire que les minuteries n'ont pas été accordées, quoi qu'en dise la demande ([D255](DECISIONS.md)).

Sur Wi-Fi, le service (`wifi`) écrit en plus, toutes les deux secondes, où en est la connexion de chaque carte connectée : la qualité du signal sur cent, la force reçue en dBm, le canal, la norme (802.11ac, ax...), les débits négociés et si le point d'accès a changé depuis la ligne d'avant. Et chaque fois que la carte traverse quelque chose, une ligne le dit : elle se connecte, se déconnecte (avec le code de raison de Windows), passe à un autre point d'accès, signale une liaison dégradée, ou regarde les autres réseaux autour, ce qui la rend sourde un moment ([D256](DECISIONS.md)).

Chaque fichier de journal garde le détail de plus d'un quart d'heure ([D257](DECISIONS.md)), et la copie triée en rend au plus 500 lignes : pour un moment précis d'une longue session, on ajoute l'heure entre guillemets au tri ([MZ-PROTOCOLE.md](testing/MZ-PROTOCOLE.md)).

Côté hôte, la ligne de la seconde qui commence par `capture:` dit ce que l'écran et l'encodeur ont fait. Des « mises à jour repliées » nombreuses veulent dire que Windows a fait plus de mises à jour que le fil de capture n'en a prises à temps. Un débit « produit » bien au-dessus du débit « demandé » à l'encodeur pendant plusieurs secondes veut dire que l'encodeur dépasse son budget : ses grosses images partent en rafale, remplissent la file du lien et font perdre des paquets. Les images clés sont comptées par raison : ouverture du flux, demande du lecteur, trou à refermer, ou décision de l'encodeur lui-même. À l'ouverture de chaque flux, une ligne dit le débit donné à l'encodeur, celui qui est demandé sur le fil et la part de parité ([D254](DECISIONS.md)).

## 10. Sécurité

Tout ce qui sort de la machine est dans le tunnel, chiffré une fois, entre deux empreintes épinglées. Le moteur hôte tourne avec le compte système dans la session de l'écran, parce que c'est la seule façon de voir et de piloter l'écran de connexion et les invites d'administration ; c'est pourquoi son tube n'accepte que le compte système. Le moteur n'écrit jamais une touche dans le journal.

## 11. Ce qui a disparu

Sunshine, Moonlight, leurs vingt-quatre patchs, leurs sous-modules, leurs compilations, les caisses `zyr-engine-host` et `zyr-engine-client`, l'appairage par code, les fichiers échangés avec le lecteur (`session-wanted.txt`, `session-pointer.txt`, `session-stats.txt`), la lecture des journaux des moteurs, les raccourcis simulés, les redémarrages de moteur pour changer un réglage, et presque tout ce qui accrochait la fenêtre d'un autre programme à la nôtre.

## 12. Les caisses

| Caisse | Rôle |
|---|---|
| `zyr-media` | Les formats du moteur, sans rien de Windows : paquets, correction d'erreurs, touches et souris, messages, cadence, mesures |
| `zyr-codec` | FFmpeg chargé au démarrage : encodeurs, décodeurs, Opus |
| `zyr-link` | Le tube entre chaque moitié du moteur et le service de sa machine, à part du dialogue entre la fenêtre et le service ([D233](DECISIONS.md)) |
| `zyr-tunnel` | Le passage entre les tubes du moteur et le tunnel |
| `zyr-host` | Le moteur hôte : capture, conversion, encodage, son, clavier et souris injectés |
| `zyr-player` | Le lecteur : réassemblage, décodage, affichage, son |
