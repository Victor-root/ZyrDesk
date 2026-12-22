# Registre des décisions

Ce registre trace les décisions structurantes : ce qui est acté, pourquoi, et ce qui reste ouvert. Toute remise en cause d'une décision actée passe par une mise à jour de ce fichier avec la raison du changement.

## Contraintes posées par Victor (non négociables)

- C1. Performance d'abord : jamais sacrifiée pour simplifier l'architecture.
- C2. Moteurs officiels Sunshine et Moonlight uniquement, invisibles dans l'expérience utilisateur.
- C3. Mise à niveau upstream réalisable des mois plus tard sans fusion monstrueuse.
- C4. Un seul produit visible ; Windows 11 d'abord ; NVIDIA vers NVIDIA en premier.
- C5. Le flux vidéo ne transite pas par le serveur en fonctionnement normal ; direct prioritaire, relais chiffré en secours.
- C6. Interface premium, priorité très élevée.
- C7. ZyrDesk reste open source.
- C8. AUCUN coût récurrent ni compte payant ni entité légale : pas de certificat de signature payant, pas de compte développeur Microsoft. Les solutions retenues doivent être gratuites (décision du 2026-08-07, à l'origine du choix « pilote tiers déjà signé » pour l'écran virtuel).

## Décisions actées (2026-08-07, étude d'architecture)

- D1. Modèle multi-processus (interface, service, moteur hôte, lecteur de session) ; l'idée « un seul exécutable réel » est abandonnée. Un seul produit installé et visible.
- D2. Le service `zyrdeskd` possède l'identité, le lien broker et TOUTES les extrémités de tunnel (côté client aussi) ; l'interface est sans état ; le lecteur est lancé détaché. Conséquence assumée : installation avec droits administrateur même pour un usage client.
- D3. Tunnel systématique, y compris en LAN ; moteurs strictement en loopback ; mode direct sans tunnel conservé uniquement en diagnostic. Condition attachée : seuils G-lat/G-loss/G-cpu tenus au jalon M2, sinon révision.
- D4. Transport : QUIC ; contrôleur de congestion média sur mesure OBLIGATOIRE. Le choix de bibliothèque est tranché par D13 à l'issue de M2.
- D5. Sunshine intégré en processus enfant piloté par config/CLI/REST, objectif zéro patch (révisé en D15 : plafond de deux) ; Moonlight en processus enfant piloté par CLI + état portable, six micro-patchs maximum ; règle absolue : aucune fonctionnalité ZyrDesk dans les moteurs.
- D6. Dépôt : monorepo + deux forks légers en submodules, pile de commits rebasée sur tags épinglés, miroirs de patchs exportés, suite contrat moteur, répétition mensuelle de mise à niveau. Version plancher Sunshine : v2026.516.143833 (sécurité).
- D7. Interface : dessinée par le produit lui-même, en Direct2D et DirectWrite, dans une fenêtre Win32 à lui ; la vidéo ne traverse jamais l'interface (fenêtre native du lecteur). Le choix d'origine était Tauri v2 (web + cœur Rust), retenu par défaut après examen de Slint, Flutter, Qt, egui/iced ; révisé en D96, D110 et D111, où la dernière vue web puis la dernière boîte à outils sont sorties du produit (détails dans TECH-CHOICES.md).
- D8. Licences : application et forks en GPLv3 ; broker et relais en AGPLv3. Retenu par défaut ; alternatives documentées (tout GPLv3, serveur Apache) si Victor préfère.
- D9. Écran virtuel sans coût : pilote tiers open source déjà signé (Virtual-Display-Driver, MIT) en installation optionnelle consentie, testé dès M1 ; repli = fonction désactivée (écran branché requis ; adaptateur du commerce facultatif à la charge de l'utilisateur final qui veut un PC sans écran). Aucun certificat ni compte payant, conformément à C8.
- D10. Périmètre v1 : clavier, souris, audio, 1080p60/1440p60, direct + relais + reprise, accès non supervisé, presse-papiers texte, mode LAN sans compte, un spectateur actif. Hors v1 : manettes, transfert de fichiers, coupure audio côté hôte, HDR, 120 FPS, partage entre comptes, Wake-on-LAN.
- D11. Pas de bitrate adaptatif en v1 (limite du protocole) : sonde de débit pré-session + préréglages + bascule de qualité rapide + plafond en relais ; assumé et documenté.
- D12. Apollo (fork Sunshine avec écran virtuel intégré) rejeté comme base : divergence et retard sur upstream incompatibles avec C3.

## D13. Transport : quinn maintenant, iroh reconsidéré à M6 (2026-08-07, clôture de O5)

**Décision.** Le transport est bâti sur quinn. Le choix est réexaminé au jalon M6, quand le relais entre en scène.

**Ce qui a été vérifié.** La contrainte dure du projet est le contrôleur de congestion média : sans lui, la vidéo s'étrangle à la première perte, et tout l'édifice « tunnel systématique » tombe. Elle est satisfaite des deux côtés. Chez quinn, le contrôleur est écrit, branché et mesuré (voir plus bas). Chez iroh, l'API expose le même point d'accroche (`QuicTransportConfigBuilder`, traits `Controller` et `ControllerFactory`), ainsi que les datagrammes non fiables : le portage du contrôleur serait mécanique. Le GO/NO-GO technique d'iroh est donc **GO**.

**Pourquoi quinn quand même, et maintenant.** Ce qu'iroh apporte au-delà de quinn (relais traité comme chemin QUIC de première classe, traversée NAT de production, migration relais vers direct sans coupure) ne sert à rien avant M5. L'adopter aujourd'hui reviendrait à suivre l'évolution d'une bibliothèque jeune et en pleine restructuration pendant trois jalons qui n'en utiliseraient aucune fonction. Le fork de quinn qu'iroh maintenait a d'ailleurs été détaché dans un projet à part (noq) en 2026, et son API de transports personnalisés est annoncée comme instable même après la version 1.0.

**Ce qui rend le report peu coûteux.** Le trait d'abstraction `ZyrTransport` prévu par l'étude initiale a été remplacé par quelque chose de plus simple et d'aussi efficace : un seul fichier du produit nomme la bibliothèque de transport (`crates/zyr-transport/src/point.rs`). Tout le reste ne connaît que `Connexion`, `FluxEnvoi`, `FluxReception` et `Bytes`. Un trait n'aurait rien apporté de plus tant qu'il n'existe qu'une implémentation à la fois, et aurait ajouté de l'indirection sur un chemin où chaque paquet compte. Vérifié mécaniquement : aucun autre crate ne mentionne quinn.

**Mesures qui appuient la décision** (boucle locale, version release, taille de paquet 1353 octets ; relevés complets dans [perf/baselines/M2-boucle-locale.md](../perf/baselines/M2-boucle-locale.md)) :

| Condition | Débit tenu | Perte constatée | Aller-retour médian ajouté |
|---|---|---|---|
| 50 Mb/s, sans perte provoquée | 49,5 Mb/s | 0,00 % | +1,19 ms |
| 40 Mb/s, 1 % de perte provoquée | 39,7 Mb/s | 0,98 % | sans effet mesurable |
| 40 Mb/s, 2 % de perte provoquée | 39,7 Mb/s | 1,95 % | sans effet mesurable |

Aucune amplification de perte, aucun effondrement de débit. Un test compare en outre le contrôleur média au contrôleur ordinaire du transport : après une trentaine de pertes, ce dernier tombe sous la fenêtre nécessaire à 40 Mb/s et 25 ms d'aller-retour, le nôtre non.

**Ce que ces mesures ne prouvent pas.** La boucle locale a un aller-retour d'environ 0,15 ms. Or c'est le produit perte x aller-retour qui fait s'effondrer un contrôleur ordinaire : la condition exacte de G-loss (25 ms d'aller-retour simulé, 10 minutes) reste à mesurer sur un vrai chemin. Le banc sait provoquer la perte, pas encore le délai. À faire au jalon M5, où les conditions sont réelles.

**À réexaminer à M6, sur ces critères.** Coût réel de la traversée NAT et du relais écrits à la main contre repris d'iroh ; gain mesuré de la migration relais vers direct sans coupure contre une reconnexion d'environ deux secondes masquée par la reprise ; maturité de noq à cette date ; coût du portage, qui doit rester borné au seul fichier ci-dessus.

## D14. Moteur client épinglé sur une version publiée (2026-08-08, avant M4)

**Décision.** Moonlight est épinglé sur le tag `v6.1.0` et non sur sa branche principale. La montée vers une version plus récente attend qu'upstream en publie une, et suit alors la procédure de [engines/UPGRADING.md](engines/UPGRADING.md).

**Ce qui a motivé le réexamen.** Le jalon M4 est le premier à compiler les moteurs nous-mêmes et à leur appliquer des patchs. Épingler la branche principale n'engageait à rien tant que des binaires officiels préconstruits servaient à prototyper ; à partir d'ici, l'épinglage détermine ce que nous compilons et ce sur quoi notre pile de patchs se rebase.

**Ce qui a été vérifié, et qui corrige l'analyse initiale.** La justification retenue jusqu'ici (« la branche principale apporte l'AV1 et le YUV 4:4:4 ») est fausse : les notes de version de `v6.1.0` annoncent les deux, le 4:4:4 au titre expérimental et explicitement pour l'usage bureau à distance. Ce que la branche principale apporte réellement au-delà, c'est le passage à SDL3 et à Qt 6.11, la refonte du rendu qui l'accompagne, et deux ans de corrections. Aucune version n'a été publiée depuis, y compris après la fin de ce chantier : upstream ne l'a pas encore jugé bon pour une release.

**Ce qui appuie la décision.** Les jalons M1 à M3 ont été validés sur deux machines réelles avec le binaire officiel `v6.1.0` : c'est la seule version dont le comportement soit constaté chez nous. Écrire nos patchs sur une base non publiée reviendrait à ne plus pouvoir distinguer un défaut venant de nous d'un défaut venant d'un chantier upstream en cours.

**Ce que ça coûte, et qui est assumé.** Deux ans de corrections restent dehors, dont plusieurs nous concernent : gestion des plages de couleurs, décodage 8 bits en accélération matérielle sous Windows, robustesse du protocole RTSP, et surtout une correction de juin 2026 sur l'adresse passée en ligne de commande qui se faisait écraser. Ce dernier point touche directement notre montage, puisque nous passons au moteur client une adresse loopback qui remplace l'hôte. Le comportement observé en M3 est le bon (le moteur découvre l'hôte par mDNS à sa vraie adresse, échoue faute d'écoute réseau, et garde le tunnel), mais il tient au fait que l'hôte est injoignable autrement. À réexaminer à la première montée de version.

## D15. Un patch au moteur hôte, contre l'objectif zéro de D5 (2026-08-08, pendant M4)

**Décision.** Le moteur hôte porte un patch, P-S2, et le plafond reste à deux. L'objectif « zéro patch » de D5 devient un plafond de deux, comme pour l'autre moteur, avec la même règle : un patch ne peut qu'exposer un interrupteur ou retirer de l'habillage.

**Ce qui a motivé le réexamen.** Le jalon M4 demande qu'aucun processus au nom d'un autre projet n'apparaisse. Renommer le fichier ne suffit pas : le gestionnaire des tâches et la fenêtre de propriétés lisent le nom de produit compilé dans le binaire, qui n'est posé qu'à la compilation.

**Ce qui a été vérifié.** Le moteur laisse déjà choisir son icône et son éditeur à la configuration, et demande même aux produits tiers de poser les leurs. Le nom de produit était le seul champ de cette série qu'il n'exposait pas. Aucune autre voie n'existe : le champ est écrit dans la ressource de version, avant l'édition de liens.

**Ce que le patch fait, et ce qu'il ne fait pas.** Huit lignes dans un fichier de compilation, aucune ne nommant ZyrDesk. Notre nom est passé par notre script de compilation, donc la marque ne vit pas dans le moteur. Le patch est contribuable en amont tel quel, ce qui est la meilleure fin possible pour un patch : celle où il disparaît.

**Ce que ça coûte.** Une ligne de plus à rebaser à chaque montée de version, dans un fichier qui bouge peu. Et une contingence, P-S1, qui n'aurait plus qu'une place libre après elle : si elle devenait nécessaire, le plafond serait atteint et l'architecture serait à réexaminer, ce qui est exactement le signal que ce plafond existe pour donner.

## D16. Le bouton flottant est une fenêtre à nous, et les sessions s'ouvrent sans bordure (2026-08-08, pendant M4)

> Révisée par [D21](#d21-limage-du-bureau-distant-saffiche-dans-la-fenêtre-de-zyrdesk-2026-08-19-pendant-m4) sur un point : l'image ne s'affiche plus dans une fenêtre du moteur posée à part, mais dans la fenêtre de ZyrDesk. Le plein écran exclusif a disparu avec, et l'entrée « plein écran » du menu bascule notre fenêtre au lieu d'envoyer une combinaison au moteur.
>
> Et par [D23](#d23-la-croix-de-la-fenêtre-termine-la-session-2026-08-19-pendant-m4) sur le paragraphe « ce qui en découle pour la fenêtre d'accueil » : la croix termine désormais la session au lieu d'effacer la fenêtre. Puis par [D24](#d24-une-session-est-en-cours-ou-terminée-jamais-entre-les-deux-2026-08-19-pendant-m4) : partir et fermer ne font plus deux entrées, mais une. Le reste tient.

**Décision.** Pendant une session, la seule chose de ZyrDesk visible par-dessus l'image est une petite fenêtre à nous, toujours au-dessus, qui ne prend jamais le premier plan. Ce qu'elle propose, elle le demande au moteur client par les raccourcis clavier que celui-ci expose déjà, envoyés à la fenêtre de la session et vérifiés avant l'envoi. En conséquence, une session s'ouvre par défaut en fenêtre sans bordure et non en plein écran exclusif.

**Ce qui a été écarté.** Dessiner le bouton dans l'image elle-même. Le moteur client sait afficher des surimpressions, mais il faudrait lui apprendre ce qu'est ZyrDesk, gérer le pointage de la souris et un menu à l'intérieur : très au-delà de ce qu'un patch a le droit d'être (D5), et deux fois plus de code à rebaser à chaque montée de version.

**Ce qui a été vérifié dans le moteur, et non supposé.** Le pointeur n'est enfermé dans la fenêtre qu'en plein écran exclusif ; en fenêtre sans bordure il circule librement. Le curseur local n'est masqué que par la fenêtre du moteur : il réapparaît dès qu'il passe sur une fenêtre d'un autre programme, donc sur la nôtre. Le moteur ne confisque la souris que le temps d'un bouton maintenu hors de sa fenêtre. Et ses raccourcis Ctrl+Alt+Maj existent pour le plein écran, les statistiques, le mode de la souris et l'arrêt, et sont interceptés sans être transmis à l'ordinateur distant.

**Ce qui rend l'envoi de touches acceptable.** Une combinaison part vers la fenêtre au premier plan, quelle qu'elle soit. Avant d'envoyer quoi que ce soit, on vérifie que cette fenêtre appartient bien au processus du lecteur de cette session ; sinon on refuse et on le dit. Un « Ctrl+Alt+Maj+Q » parti dans la mauvaise fenêtre n'est pas un risque à prendre.

**Ce qui en découle pour la fenêtre d'accueil.** Fermer l'accueil pendant une session ne ferme plus le programme : la fenêtre s'efface et le bouton reste, puisque c'est lui qui donne encore prise sur la session. Le programme s'arrête quand la session finit. Et un deuxième lancement ne fait pas un deuxième ZyrDesk : il ramène la fenêtre effacée, sans quoi deux boutons flottants se poseraient sur la même session.

**Ce que ça coûte.** Le plein écran exclusif reste choisissable mais le bouton n'y apparaît pas : rien ne peut être dessiné au-dessus d'une fenêtre qui possède l'écran. Sous Windows 10 et suivants la fenêtre sans bordure ne coûte rien en latence, la chaîne d'échange du moteur étant de celles que le compositeur laisse aller directement à l'écran. Et en mode souris de jeu, le pointeur appartient entièrement à l'ordinateur distant : le bouton n'est alors pas cliquable, et les raccourcis clavier affichés dans le menu sont la façon de faire la même chose.

## D17. Sur un réseau local, plus rien à recopier ni à taper (2026-08-18, pendant M4)

**Décision.** Deux ZyrDesk allumés sur le même réseau local se joignent sans qu'on leur donne quoi que ce soit. Le service admet les empreintes qui s'annoncent en mDNS, en plus de celles écrites dans `data/authorized-devices.conf`, sous un interrupteur activé par défaut. Et le code d'appairage que les moteurs réclament ne s'affiche plus : le client le tire au sort, l'envoie par le canal ZyrDesk du tunnel, et le service hôte le remet à son moteur.

**Ce que ça remplace.** Quatre gestes en ligne de commande avant la première session : lire une empreinte sur une machine, l'autoriser sur l'autre, lire un code à quatre chiffres, le taper sur la première. Rien de tout cela n'apportait de garantie que le réseau local ne donnait pas déjà, et l'ensemble se refaisait à chaque installation.

**Pourquoi le code peut voyager.** Le tunnel reconnaît les deux ordinateurs à leur empreinte, mutuellement, avant qu'un octet ne passe. Le code d'appairage des moteurs prouve donc strictement moins que ce qui vient d'être prouvé : il n'existe que parce que le protocole des moteurs le réclame, et le porter à leur place ne retire rien.

**L'ordre est le mécanisme, pas un détail.** Le moteur hôte refuse un code tant que personne ne lui en demande un. Le moteur client est donc lancé et laissé en attente d'abord, le code part ensuite, et le résultat n'est attendu qu'après. Le service hôte réessaie quelques secondes, les deux moitiés arrivant à un cheveu l'une de l'autre et dans un ordre que rien ne garantit. Côté client, l'attente est bornée : le moteur, lui, n'y met aucune limite, et une session qui s'ouvre indéfiniment sur rien n'est pas une session.

**Ce que ça suppose, et ce que ça n'ouvre pas.** Que le réseau local soit celui de son propriétaire, ce que suppose déjà toute découverte mDNS. Rien venu d'ailleurs que du réseau local n'entre par là. Le jour où les sessions passent par Internet (M5), l'enregistrement auprès du broker prend le relais et cette confiance cesse de couvrir quoi que ce soit au-delà.

**Ce qui reste.** L'ajout par empreinte, pour un réseau où l'annonce ne passe pas, et le code à taper sur le chemin de diagnostic sans tunnel. Ni l'un ni l'autre n'apparaît dans le déroulement normal.

L'ajout par empreinte écrit l'ordinateur dans les deux sens : il le laisse entrer, et il sert de repère pour aller vers lui si une adresse est donnée. Un seul des deux ne suffisait pas, et n'ouvrait rien : sur un réseau muet, la machine d'en face était refusée à l'arrivée après un ajout qui semblait pourtant fait. Le geste est donc le même sur les deux machines, chacune écrivant l'autre.

**Un ordinateur écrit à la main reste à l'écran.** L'écrire une fois doit suffire. Sans cela, le copier-coller que ce chemin remplace ne disparaissait pas : il se répétait à chaque session, ce qui est pire que de le faire une fois. L'adresse, le nom et l'empreinte sont donc gardés dans `data/known-computers.conf`, à part de la liste des appareils admis : l'une décide qui entre, l'autre épargne seulement une recopie, et les confondre ferait d'une commodité une question de sécurité. La carte porte alors une pastille grise et la mention « ajouté à la main », parce qu'aucune annonce ne la confirme sur ce réseau. L'oubli retire des deux listes à la fois, faute de quoi un ordinateur disparu de l'écran continuerait d'entrer.

**L'appairage se refait tout seul quand l'autre l'a oublié.** Ce que le client retient d'un appairage n'est qu'une note qu'il s'est écrite à lui-même, et l'hôte est le seul à décider : réinstallé, remis à zéro ou simplement vidé de son état, il ne reconnaît plus personne. Le moteur client repart alors en moins d'une seconde, dans un journal que personne ne lit, et la fenêtre n'a qu'une session terminée à montrer. La session est donc surveillée le temps qu'elle prenne : un moteur qui abandonne aussitôt déclenche une nouvelle présentation, et la session s'ouvre. Cette surveillance ne coûte rien à la première session, où les présentations viennent d'être faites, et se confond avec le démarrage du moteur pour les suivantes.

## D18. Le moteur hôte n'est plus une condition d'existence du service (2026-08-18, pendant M4)

**Décision.** Le service tourne, ouvre les voies sortantes, s'annonce sur le réseau et répond à l'interface, que le moteur hôte soit là ou non. Un moteur absent ou qui ne tient pas rend cet ordinateur injoignable, et rien de plus. Ce qui empêche d'être joignable voyage jusqu'à la fenêtre, qui le dit en clair.

**Ce que ça corrige.** Le service s'arrêtait net quand le moteur hôte manquait. Un ordinateur qui ne sert que de client perdait donc le tunnel, la découverte du réseau et son interface, pour une moitié du produit dont il n'a pas l'usage. Et la fenêtre n'ayant que « joignable ou non » à afficher, un moteur absent s'y lisait « démarrage en cours » indéfiniment.

**Ce que ça coûte.** Un service qui ne s'arrête plus de lui-même. Il se relit toutes les cinq secondes plutôt que d'insister, et le retour en arrière après un moteur qui ne tient pas est l'interrupteur d'accès distant, coupé puis rallumé.

## D19. La découverte appelle, au lieu d'attendre d'être entendue (2026-08-19, pendant M4)

**Décision.** En plus de l'annonce mDNS, le service pose un petit port à lui, UDP 47001, sur lequel il répond à qui l'appelle, et il appelle : toutes les trois secondes, un datagramme vers l'adresse de diffusion de chaque carte **et un vers chacun des ordinateurs déjà connus, à son adresse**. Tant que personne n'a répondu, il passe en plus le réseau adresse par adresse, au plus toutes les trente secondes. Ce qui répond entre dans la même liste que ce qui s'annonce, et un ordinateur trouvé deux fois reste un seul ordinateur.

**Une pastille verte veut dire joignable maintenant.** C'est pour cela que les ordinateurs déjà listés sont réinterrogés directement : une diffusion que la box laisse tomber laisserait une machine affichée en vert jusqu'à ce qu'elle expire, et proposerait de s'y connecter. Un ordinateur qu'on quitte proprement dit au revoir et disparaît en une seconde ; un qu'on débranche cesse simplement de répondre et sort de la liste au bout d'une douzaine de secondes. Cet au revoir n'est cru que s'il vient de l'adresse où cet ordinateur est connu, faute de quoi n'importe qui sur le réseau ferait disparaître n'importe qui de l'écran de n'importe qui d'autre.

**Ce que ça corrige.** Deux machines du même sous-réseau, l'une en Ethernet et l'autre en Wi-Fi, ne se sont jamais vues : les journaux montrent les deux qui annoncent correctement par la bonne carte, les deux qui reçoivent bien du trafic sur cette même carte, et rien qui traverse. Le pare-feu est ouvert des deux côtés, le classement Windows est privé des deux côtés, aucun VPN ne tourne, et une session manuelle entre les deux fonctionne parfaitement à 0 % de perte. Le multicast, lui, ne passe pas : beaucoup de box et de points d'accès le jettent entre le filaire et le sans-fil, et rien dans les deux machines ne peut y changer quoi que ce soit.

**Pourquoi ça marche là où l'autre échoue.** Une diffusion dirigée et un datagramme adressé sont du trafic ordinaire, routé comme le reste : un réseau qui porte une session porte cela. Le multicast, lui, dépend d'un relayage que l'équipement décide seul.

**Ce que ça coûte, et ce qui le borne.** Un port de plus à ouvrir, posé par le service comme les deux autres. Un datagramme par carte toutes les dix secondes, ce qui n'est rien. Le passage adresse par adresse est le seul geste bruyant : il ne se fait que tant que la liste est vide, jamais plus d'une fois toutes les trente secondes, et seulement sur un réseau d'au plus 256 adresses. Un réseau plus large n'est jamais parcouru ainsi ; un tel réseau relaie de toute façon presque toujours le multicast.

**Ce que ça n'ouvre pas.** Ce port ne dit que ce que l'annonce disait déjà : un nom, une empreinte, un numéro de port. Rien n'y entre, rien ne s'y décide, et une empreinte connue n'ouvre toujours rien à elle seule. Ce qui arrive sans le mot de passe du format est jeté sans être lu.

## D20. Rien ne tourne quand personne ne s'en sert (2026-08-19, pendant M4)

> Complétée par [D231](#d231-cet-ordinateur-ne-se-prend-en-main-que-si-zyrdesk-est-visible-à-son-écran-2026-09-28-pendant-mz) : l'icône n'était qu'un témoin, le service ne vérifiait pas qu'elle était là. Il le vérifie désormais avant d'accepter qui que ce soit.

**Décision.** Le service n'est plus enregistré pour démarrer avec Windows. C'est la fenêtre qui le lance en s'ouvrant et qui l'arrête en étant quittée, et une icône dans la zone de notification dit, tant que le produit tourne, si cet ordinateur peut être pris en main. Fermer la fenêtre la range sans rien arrêter ; « Quitter », dans le menu de cette icône, arrête tout. Un réglage, décoché par défaut, rétablit l'ancien comportement : le service démarre alors avec la machine, l'ordinateur répond avant même qu'on ouvre une session dessus, et ZyrDesk revient tout seul avec son icône.

**Ce que ça corrige.** Un service qui rend la machine joignable tournait en permanence sans que rien à l'écran ne le dise, et l'arrêter demandait une ligne de commande. Ce n'est pas une question de goût : un produit de prise en main à distance qui tourne invisiblement est un produit dont personne ne peut dire s'il est actif.

**Pourquoi l'icône n'est pas un ornement.** Elle est la réponse à la seule question qu'un tel produit ne doit jamais laisser sans réponse. Elle est nette quand la machine est joignable, atténuée quand elle ne l'est pas, et son infobulle le dit en toutes lettres, parce qu'un état ne se lit jamais à la couleur seule.

**Ce que ça suppose.** Que démarrer et arrêter le service ne demande pas les droits administrateur à chaque fois, sans quoi le produit serait inutilisable. L'enregistrement du service, qui est le seul moment où ces droits sont déjà en main, accorde donc à la personne connectée le droit de le démarrer et de l'arrêter, et rien d'autre. Changer où le service pointe reste réservé aux administrateurs : c'est le droit qui ouvrirait une élévation de privilèges, et il n'est pas donné. L'arrêt passe d'ailleurs par le canal de commande plutôt que par Windows, le service se coupant lui-même.

**Ce que ça coûte.** Un ordinateur qui redémarre pendant une absence n'est plus joignable, réglage décoché, tant que personne ne va ouvrir ZyrDesk dessus. C'est exactement ce que ce réglage sert à choisir, et le mot en dessous le dit sans détour.

## D21. L'image du bureau distant s'affiche dans la fenêtre de ZyrDesk (2026-08-19, pendant M4)

> Révisée par [D22](#d22-plus-une-seule-bande-noire-2026-08-19-pendant-m4) sur son dernier paragraphe : les bandes noires n'étaient pas le prix à payer, et il n'y en a plus. Le reste tient.

**Décision.** Une session n'ouvre plus de deuxième fenêtre. Le moteur client continue de dessiner dans une fenêtre à lui, ce qui est indispensable, mais cette fenêtre est dépouillée de son cadre, posée exactement sur l'intérieur de la nôtre et contrainte à la suivre. Ce qui se voit à l'écran est une seule fenêtre : la nôtre, avec sa barre de titre, et l'image dedans. Le moteur est donc toujours lancé en mode fenêtré, et le réglage d'affichage ne parle plus que de notre fenêtre : plein écran ou fenêtre.

**Ce qui a été écarté.** Faire de la fenêtre du moteur un enfant de la nôtre, ce que Windows appelle une fenêtre fille. C'est la façon évidente et c'était la mauvaise : une fenêtre fille n'est jamais au premier plan, et ce que le moteur obtient du système pour prendre le clavier et la souris dépend précisément du fait que sa fenêtre soit celle de devant. Ç'aurait coûté la chose même pour laquelle un bureau à distance existe. La fenêtre est donc « possédée » et non « fille » : elle reste une fenêtre de plein droit, qui ne quitte jamais le devant de la nôtre, se minimise avec elle, et disparaît de la barre des tâches et d'alt-tab où elle passait pour un second ZyrDesk.

**Ce qui a aussi été écarté.** Faire passer l'image par la vue web. Ce serait la seule façon d'avoir vraiment une seule fenêtre au sens du système, et ce serait payer en latence exactement ce que ce produit existe pour économiser. Rien de ZyrDesk n'est sur le chemin d'une image, et cette décision ne change pas cela d'un pixel.

**Ce que ça emporte.** Le plein écran exclusif du moteur disparaît, avec le réglage à trois valeurs qui le proposait. C'est notre fenêtre qui prend l'écran maintenant, et l'entrée « plein écran » du menu flottant, comme le raccourci clavier qui lui correspond, bascule cette fenêtre-là au lieu d'envoyer une combinaison au moteur. Le bouton flottant, lui, ne change pas : il reste une fenêtre à nous, toujours au-dessus, y compris au-dessus de l'image.

**Ce que ça coûte, et ce qu'il a fallu rendre au système.** Une fenêtre redimensionnée pendant une session redimensionne l'image, sans changer la définition du flux, qui reste celle de la qualité choisie. Et deux fenêtres posées l'une sur l'autre ne font une seule fenêtre que si le système les traite comme telle, ce qui ne va pas de soi et se paie en trois endroits, tous décrits par [D23](#d23-la-croix-de-la-fenêtre-termine-la-session-2026-08-19-pendant-m4) : la barre de titre, le bouton flottant et la croix.

## D22. Plus une seule bande noire (2026-08-19, pendant M4)

**Décision.** Une session ne montre jamais de bande noire, ni en haut, ni en bas, ni sur les côtés. Cela se joue aux deux bouts et il faut les deux : l'ordinateur d'en face met son bureau à la forme demandée pendant la session et le remet après, et notre fenêtre prend la forme de l'image qu'elle contient au lieu de la lui imposer.

**Ce qui les fabriquait.** Le moteur hôte filmait le bureau tel quel et le faisait entrer dans le flux en gardant ses proportions, donc en remplissant le reste de noir. Un écran seize-dixièmes regardé en seize-neuvièmes perdait quatre-vingt-seize pixels d'image de chaque côté, gravés dans chaque trame, avant même le moindre encodage : plus rien à notre bout ne pouvait les enlever. Et de notre côté, le moteur client fait la même chose dans l'autre sens, avec le même raisonnement, dès que la fenêtre n'a pas la forme de l'image.

**Ce qu'il a fallu comprendre pour le bout distant.** Quatre lignes de configuration, pas une, et chacune fait une moitié différente : la première autorise le moteur à toucher aux écrans, sans quoi les trois autres ne sont même pas lues ; les deux suivantes disent ce qui peut changer, taille et fréquence ; la dernière dit quand remettre en place, et ce n'est pas la réponse évidente. Le moteur attend sinon l'arrêt de l'application qu'il diffuse, et celle que nous diffusons est le bureau lui-même, qui ne s'arrête jamais : quitter une session sans la fermer aurait rendu un ordinateur resté à la taille qu'on lui avait donnée.

**Et une cinquième, du côté client.** Le moteur hôte ne touche à rien tant que le client ne l'a pas autorisé, par un drapeau dont le nom vient des jeux vidéo et qui ne veut plus rien dire d'autre que ça face à ce moteur-là. Il est donc envoyé explicitement à chaque session, plutôt que laissé au réglage que le moteur garde dans un fichier à lui.

**Ce qui a été écarté.** Demander la définition de notre écran plutôt qu'une définition choisie. Ce serait juste sur un écran seize-neuvièmes et faux ailleurs, et cela retirerait à la personne le seul réglage qui décide vraiment de ce que le réseau doit porter.

**Où la forme de l'image est lue.** Dans la fenêtre du moteur, à l'instant où nous la prenons et avant d'y toucher : il la crée à la forme de l'image qui va y arriver. Pas dans ce que la session a demandé, qui n'est qu'un souhait : l'ordinateur d'en face répond avec ce que son écran s'est révélé capable de faire.

**Ce que ça coûte.** En fenêtre, tirer un coin change la hauteur en même temps que la largeur. C'est ce que font les lecteurs vidéo, et c'est le seul moyen de ne pas redemander une bande noire à chaque geste.

## D23. La croix de la fenêtre termine la session (2026-08-19, pendant M4)

**Décision.** La croix veut dire deux choses selon ce que la fenêtre montre. Sur une session, elle quitte la session et rend l'accueil : l'image est dans cette fenêtre, et une croix qui se contenterait de ranger la fenêtre laisserait l'ordinateur d'en face tenu par quelque chose que plus rien à l'écran ne permet de lâcher. Sur l'accueil, elle range la fenêtre sans rien arrêter : cet ordinateur peut être joignable sans que personne ne regarde une fenêtre, l'icône à côté de l'horloge le dit, et « Quitter » dans son menu reste le seul geste qui arrête le produit.

**Ce que ça remplace.** [D16](#d16-le-bouton-flottant-est-une-fenêtre-à-nous-et-les-sessions-souvrent-sans-bordure-2026-08-08-pendant-m4) posait qu'une croix ne devait jamais couper une session, et c'était juste tant que la session avait sa propre fenêtre : fermer l'accueil ne touchait pas à l'image. Depuis [D21](#d21-limage-du-bureau-distant-saffiche-dans-la-fenêtre-de-zyrdesk-2026-08-19-pendant-m4), l'image est dans cette fenêtre-là, et le geste ne veut plus dire la même chose.

**Le même geste que le menu, et pas un second.** La croix reprend le chemin de l'entrée « terminer la session », qui rend son bureau à l'ordinateur d'en face ([D24](#d24-une-session-est-en-cours-ou-terminée-jamais-entre-les-deux-2026-08-19-pendant-m4)).

**Deux fenêtres, une seule aux yeux du système.** Trois choses restaient à rendre, et aucune n'est cosmétique.

La barre de titre. Le système donne le premier plan à la fenêtre de l'image, parce que c'est là que le moteur doit être pour tenir le clavier et la souris, et il dessine en atténué toute fenêtre qui perd le premier plan. Ce qui le lui prenait étant notre propre image dans notre propre fenêtre, cet atténuement disait quelque chose de faux, à chaque session fenêtrée. Le message par lequel le système pose la question est intercepté et répondu « active ». C'est à cela que sert ce message : le système demande au lieu de décider, précisément pour qu'une fenêtre dont la compagne tient l'activation puisse dire qu'elle reste celle qu'on utilise. La question n'est retournée que tant que le premier plan appartient à l'image, donc passer sur un autre programme atténue la barre comme il se doit.

Et une question ne se pose qu'une fois. Le premier plan part au moment même où la session s'ouvre, c'est-à-dire avant qu'il y ait une image à connaître et donc avant qu'il y ait quelqu'un pour répondre : la barre naissait atténuée et le restait jusqu'à ce qu'autre chose fasse reposer la question, un clic dessus par exemple. Elle est donc dite active à voix haute juste après, chaque fois que le premier plan est remis à l'image.

Les coins. Le système arrondit les coins de toutes les fenêtres, et l'image en est une, à part, qui reste un rectangle : un cadre arrondi montrait une image à angles droits, et les deux coins du bas vendaient la mèche. C'est l'image qui est découpée pour suivre, et seulement en bas, le haut étant sous la barre de titre là où le cadre est droit. Le rayon est celui de Windows 11, mis à l'échelle de l'écran.

Le redimensionnement, et c'est là que le plus de choses étaient à reprendre. Tenir la forme en corrigeant après coup redimensionnait la fenêtre deux fois par cran du geste, et chaque redimensionnement est un message au programme du moteur et une chaîne d'échange reconstruite là-bas ; la forme est maintenant tenue pendant le geste, sur le rectangle que le système propose avant de le prendre. Poser l'image passait par la file d'événements de la boîte à outils, qui arrive une file après la fenêtre elle-même, et une image une file derrière le cadre qui la porte est une image qui traîne visiblement ; c'est fait maintenant dans le gestionnaire de messages de la fenêtre, dans le même souffle que son déplacement. Et le bouton flottant était déplacé en demandant deux fois à la boîte à outils, cent fois par seconde ; il est déplacé directement, comme l'image.

Rien de tout cela ne passe plus par la boîte à outils. La place des fenêtres d'une session est une affaire du système, pas de l'interface, et elle avait fini par emprunter le chemin le plus long possible.

Le bouton flottant. C'était une fenêtre sans attache : réduire ZyrDesk le laissait seul dans un coin de bureau vide, par-dessus le travail des autres, et il était placé une fois pour toutes, donc une session repassée en fenêtre le laissait suspendu au milieu de l'écran, sur rien. Il est maintenant possédé par la fenêtre d'accueil, comme l'image, donc il descend et remonte avec elle sans qu'on ait à s'en occuper ; et il est reposé à chaque fois que l'image l'est, sur le même rectangle qu'elle, calculé une fois pour les deux.

L'ordre entre les deux tient à un seul fait : le bouton est marqué toujours au-dessus et l'image ne l'est pas.

**Ce que ça a coûté ailleurs.** Ces deux fenêtres possédées s'en vont avec la fenêtre réduite, ce qui est voulu, mais un bureau à distance ne se pose pas sur une fenêtre qui n'est pas là : poser l'image sur une fenêtre réduite reviendrait à la réduire à rien et à demander au moteur de dessiner pour une surface sans taille, une fois par seconde. Rien n'est posé tant que la fenêtre n'est pas debout, et tout revient de soi-même quand elle revient.

## D24. Une session est en cours ou terminée, jamais entre les deux (2026-08-19, pendant M4)

**Décision.** Le produit n'offre qu'une façon de finir une session, et elle rend son bureau à l'ordinateur distant. Il n'y a plus d'entrée « quitter » à côté d'une entrée « fermer », ni dans le menu flottant, ni dans les raccourcis clavier, ni sur la croix de la fenêtre.

**Ce que ça remplace.** Les moteurs distinguent partir et fermer : partir arrête le flux et laisse l'ordinateur d'en face tenir son bureau, prêt pour un retour immédiat ; fermer le lui rend. Cette distinction a été portée telle quelle jusqu'à la personne, et c'était une erreur : elle laissait une session ni en cours ni terminée, un état qu'il fallait connaître pour savoir dans lequel des deux on se trouvait, et que rien à l'écran ne montrait.

**Pourquoi c'est celle-là qui reste.** Entre les deux, une seule répond à la question que la personne se pose en cliquant. « J'ai fini » veut dire que la machine d'en face est libre, pas qu'elle attend. Garder l'autre aurait voulu dire l'expliquer, et une explication est le prix d'un mauvais modèle.

**Ce que ça coûte.** Terminer une session demande maintenant un aller-retour à l'ordinateur d'en face, là où partir se faisait sur place. Quelques dixièmes de seconde, et une réponse qui peut ne pas revenir : demander à un ordinateur de lâcher son bureau emporte le chemin par lequel la question a été posée. Ce coût a été payé par la personne pendant un temps, et il ne l'est plus : voir [D26](#d26-finir-une-session-ne-dépend-plus-de-lordinateur-den-face-2026-08-21-pendant-m4).

**Ce qui reste ouvert.** Le moteur client garde son propre raccourci de départ, celui qui laisse le bureau distant ouvert : il l'intercepte lui-même et rien de ce côté ne peut le lui retirer sans un patch. Il ne figure plus nulle part dans le produit.

## D25. Un septième patch au moteur client, contre le plafond de D5 (2026-08-19, pendant M4)

**Décision.** Le plafond de six micro-patchs pour Moonlight, posé par [D5](#décisions-actées-2026-08-07-étude-darchitecture), passe à sept. Le septième, P-M9, apprend au moteur de rendu D3D11 à encaisser un changement de taille de fenêtre au lieu de tout reconstruire.

**Ce qui l'a rendu nécessaire.** Redimensionner la fenêtre d'une session saccadait, au point d'être inutilisable. La cause a été cherchée deux fois de travers avant d'être mesurée : l'interface chronomètre maintenant chaque partie d'un redimensionnement et écrit une ligne dans le journal quand la main lâche. Le verdict est sans appel : onze crans en cinq secondes, 2394 ms sur 2399 passés à déplacer la fenêtre du moteur, jusqu'à 351 ms pour un seul cran ; le système et la vue web, 12 ms en tout.

**Ce que fait le moteur.** À chaque changement de taille, il détruit et reconstruit son décodeur : appareil D3D11, chaîne d'échange, sept nuanceurs, et une image clé redemandée à l'ordinateur d'en face. Non par accident, mais parce que l'appelant n'a aucun moyen de savoir ce qu'un moteur de rendu sait encaisser et suppose donc qu'il n'encaisse rien. Le moteur de rendu SDL, lui, renonce explicitement aux changements de taille sur Windows, avec un commentaire qui dit ne pas savoir pourquoi cela casse ; la réponse est le fil de dessin, et c'est ce que P-M9 traite en prenant le verrou du dessin.

**Pourquoi le plafond cède plutôt que la fonctionnalité.** Le plafond existe pour protéger la remontée de version ([C3](#contraintes-posées-par-victor-non-négociables)), et la règle attachée dit d'aller chercher le mécanisme officiel manquant plutôt que d'empiler. Il a été cherché : il n'y en a pas. Le moteur ne propose aucun réglage, aucun interrupteur, aucune façon depuis l'extérieur d'éviter la reconstruction, et rien de ce qui peut être fait à notre bout n'atteint la fenêtre avant que le moteur ne la reconstruise. Renoncer aurait voulu dire une fenêtre de session qui ne se redimensionne pas en temps réel, ce que la contrainte [C1](#contraintes-posées-par-victor-non-négociables) ne permet pas de laisser passer.

**Ce qui limite le risque.** Le patch tient dans un fichier, ne touche qu'un moteur de rendu sur six, et n'ajoute aucune notion de ZyrDesk : c'est un défaut de performance de Moonlight, mesurable sans ZyrDesk, et un candidat direct à une contribution en amont. Le chemin d'échec est celui qui existait : tout ce qui n'est pas un simple changement de taille, et toute erreur en route, repart par la reconstruction complète.

**Ce qu'il faut surveiller.** Sept patchs sur sept. Le prochain besoin d'un patch client n'a plus de marge : il faudra soit remonter le correctif en amont et attendre une version qui le porte, soit rouvrir D5 pour de bon.

## D26. Finir une session ne dépend plus de l'ordinateur d'en face (2026-08-21, pendant M4)

**Décision.** Terminer une session, par la croix comme par le menu, fait deux choses qui ne s'attendent pas l'une l'autre. L'ordinateur d'en face est prié de reprendre son bureau, sur un fil à part, et ce qu'il répond ne va que dans le journal. De ce côté-ci, l'image a trois secondes pour s'en aller toute seule, ce qu'elle fait quand la réponse arrive ; passé ce délai le lecteur est arrêté ici. La croix ramène à l'accueil dans tous les cas.

**Ce qui l'a rendue nécessaire.** L'aller-retour de [D24](#d24-une-session-est-en-cours-ou-terminée-jamais-entre-les-deux-2026-08-19-pendant-m4) était attendu par la fenêtre. Quand la session avait lâché, c'est-à-dire précisément quand on veut la fermer, la question partait vers une machine qui ne répondait plus et mettait quinze secondes à être déclarée injoignable, pendant lesquelles la croix ne faisait rien du tout. Dit par Victor : « quand une session se coupe je ne peux pas fermer la fenêtre avec la croix ça fait rien du tout ».

**Pourquoi ne pas simplement raccourcir l'attente.** Parce que les deux moitiés du geste n'ont pas le même destinataire. Rendre le bureau distant est une politesse envers l'autre machine et peut échouer sans conséquence ici ; rendre l'accueil est ce que la personne a demandé et ne peut pas échouer. Les lier, c'était faire dépendre le certain de l'incertain.

**Ce qui est arrêté, et comment.** Le lecteur, par son numéro, avec le code de sortie d'une fin normale : c'en est une, puisque c'est ce qui a été demandé. Rien n'est perdu, le lecteur ne garde rien ; le service rend le chemin dès que le processus s'en va, et le fil qui attendait ce processus se réveille au même instant.

**Ce que ça coûte.** Un bureau distant qui n'a pas eu le temps d'être rendu reste tenu par son moteur jusqu'à ce qu'il constate le départ du client. C'est le cas où la machine ne répondait déjà plus, donc le cas où il n'y avait rien à faire de mieux.

## D27. La taille, le débit et le codec s'appliquent en relançant l'image (2026-08-21, pendant M4)

**Décision.** Ces trois réglages-là se changent dans le menu de la session, et une ligne « Appliquer les changements » apparaît dès que ce qui est choisi n'est plus ce qui est à l'écran. La cliquer arrête le lecteur et le rouvre avec les nouvelles valeurs, sans fermer la session ni revenir à l'accueil : la fenêtre garde sa taille, son plein écran, et le tunnel n'est refait que le temps de l'ouverture.

**Pourquoi une ligne et pas un effet immédiat.** Le moteur client reçoit la taille, le débit et le codec en arguments de démarrage et n'a aucune façon de les apprendre en marche. Les appliquer à chaque clic relancerait l'image à chaque clic, ce qu'aucune ligne de menu ne devrait faire sans qu'on le lui demande. Le bouton existe pour qu'on puisse en changer trois et ne payer qu'une relance, ce que Victor a demandé mot pour mot.

**Ce que ça remplace.** La note « s'applique à la prochaine session », qui était vraie et inutilisable : chercher où est le mur de cadence demande d'essayer une valeur, de la regarder, et d'en essayer une autre, et fermer la session entre chaque essai fait perdre la comparaison.

**Ce qui distingue ces trois-là du reste.** Tout le reste du menu se demande au moteur en marche, par les raccourcis auxquels il répond, ou ne le regarde pas du tout : le plein écran est notre fenêtre, les statistiques et le mode de la souris sont des frappes envoyées au moteur. Seuls ces trois nombres se règlent au démarrage, et seuls eux ont un bouton.

**Ce que ça coûte.** Les quelques secondes d'une ouverture, celles que le journal montre déjà, et le fait que l'ordinateur d'en face voit un client partir et revenir. La fenêtre montre l'écran d'ouverture pendant ce temps, avec ses étapes ordinaires, pour que ce ne soit pas confondu avec une session qui a lâché.

## D28. Alt+Tab et la touche Windows agissent sur l'ordinateur distant (2026-08-23, pendant M4)

**Décision.** Une session demande maintenant au moteur client de capturer ces combinaisons, par sa propre option officielle (`--capture-system-keys always`) et non par un correctif : dès que l'image tient le clavier, Alt+Tab et la touche Windows partent vers l'ordinateur distant plutôt que d'agir sur celui qui les tape.

**Ce qui l'a rendu nécessaire.** Dit par Victor : « quand je alt tab dans la session ça alt tab sur le client au lieu de l'host ». C'est le défaut inverse du réglage par défaut du moteur, pensé pour une fenêtre parmi d'autres sur un bureau : dans ZyrDesk, l'image tient toute la fenêtre pendant qu'elle a le clavier, et il n'y a rien d'autre vers quoi basculer ici.

**Pourquoi `always` et non `fullscreen`.** Le moteur offre les deux, et le second ne s'applique que quand sa propre fenêtre couvre l'écran au sens où lui l'entend. La sienne ne le fait jamais : elle est toujours lancée fenêtrée, posée dans la nôtre, qui est seule à décider de couvrir l'écran ou non ([D21](#d21-limage-du-bureau-distant-saffiche-dans-la-fenêtre-de-zyrdesk-2026-08-19-pendant-m4)). `fullscreen` ne se serait donc jamais déclenché.

**Ce que ça coûte.** Le clavier seul ne ramène plus le premier plan à ce PC-là pendant qu'il appartient à l'image ; il faut la souris, un clic sur une autre fenêtre. Deux essais qui s'appuyaient sur Alt+Tab pour ça, S9bis et la seconde moitié de S9ter, sont réécrits pour cliquer à la place : ce qu'ils vérifient (le bouton flottant et la barre de titre suivent le premier plan) ne dépend pas de la façon dont ce premier plan a été perdu.

**~~Ce qui reste ouvert~~ corrigé le 2026-08-23 par [D32](#d32-les-touches-que-windows-garde-pour-lui-sont-reprises-par-zyrdesk-pas-par-le-moteur-2026-08-23-pendant-m4).** Il était écrit ici que nos propres raccourcis restaient joignables au clavier, sur la foi qu'un raccourci global du système est à un niveau que la capture du moteur ne touche pas. C'est faux : le moteur se met devant chaque frappe de tout l'ordinateur et avale Alt et Ctrl en entier, donc au-dessus de ce niveau-là. Tous nos raccourcis sont des combinaisons Alt, et aucun ne fonctionnait tant que le moteur tenait ces touches. L'intention de cette décision tient ; le moyen est remplacé.

## D29. Une combinaison déjà prise par un autre programme se dit, plutôt que de se taire (2026-08-23, pendant M4)

**Décision.** Avant d'envoyer Ctrl+Alt+Shift+S ou +M au lecteur, ZyrDesk essaie de la réclamer lui-même pour un instant, par un raccourci système ordinaire, puis la rend aussitôt. Un refus dit qu'un autre programme la tient déjà, et la fenêtre le dit à son tour au lieu de prétendre que la frappe est bien partie.

**Ce qui l'a rendu nécessaire.** Dit par Victor : « le bouton statistiques du FAB ne fonctionne pas ». Ces deux combinaisons sont celles que le moteur écoute et ZyrDesk ne peut pas en choisir d'autres à sa place ; il les tape en simulant une frappe (`SendInput`), et Windows répond toujours que l'envoi a réussi, qu'un programme l'ait vraiment reçue ou non. Un programme tiers qui aurait pris la même combinaison pour lui-même l'intercepte avant qu'elle n'atteigne la session, sans que rien dans ZyrDesk ne puisse jusqu'ici le savoir.

**Pourquoi ça ne prouve pas que c'était la cause.** Ce n'est pas la seule explication possible à une entrée du menu qui ne montre rien, seulement la seule que ZyrDesk peut vérifier lui-même. Si la combinaison n'est prise par personne, le journal le dit aussi (« envoyé au lecteur »), et la cause est alors ailleurs, du côté du moteur.

**Ce que ça coûte.** Rien d'observable : la réclamation et l'abandon prennent un instant avant chaque envoi, et ZyrDesk ne garde jamais la combinaison pour lui, ce qui la laisserait indisponible pour qui la tenait avant.

## D30. Redonner le clavier au bouton flottant redonne aussi le premier plan (2026-08-23, pendant M4)

**Décision.** Après avoir refermé le menu du bouton flottant, le premier plan est rendu à l'image par la même voie que le raccourci de plein écran (une demande explicite au système), et non plus seulement par l'entrée partagée entre les deux programmes. La seconde ne suffit qu'à ce que ce qui est tapé arrive ; la première est ce dont le moteur a besoin pour croire que son propre premier plan a changé, ce qui commande à son tour s'il capture Alt+Tab ([D28](#d28-alt-tab-et-la-touche-windows-agissent-sur-lordinateur-distant-2026-08-23-pendant-m4)).

**Ce qui l'a rendu nécessaire.** [D16](#d16-le-bouton-flottant-est-une-fenêtre-à-nous-et-les-sessions-souvrent-sans-bordure-2026-08-08-pendant-m4) avait déjà résolu la moitié visible de ce défaut : ce qui est tapé arrive de nouveau après le menu. Dit par Victor après coup : « si j'ouvre le fab et le referme bah le alt tab retourne sur le client ». La fenêtre du bouton est marquée pour qu'un clic dessus ne la rende jamais active elle-même, ce qui était pensé comme suffisant pour que le premier plan ne bouge pas du tout ; en réalité une telle fenêtre répond à un clic en donnant le premier plan à celle qui la possède, la fenêtre d'accueil, donc il bougeait quand même, d'un cran, sans que rien ne s'en aperçoive.

**Pourquoi la demande n'est pas faite à chaque fois.** Prendre le premier plan à un autre programme est le geste qui n'appartient pas à ce bouton, et la demande n'est donc faite que lorsque le premier plan n'a pas quitté ZyrDesk. Ailleurs, seule l'entrée reste partagée, ce qui reste la bonne réponse : le clavier continue d'être reçu sans rien arracher à qui a réellement le premier plan.

**Le diagnostic qui va avec.** Quand le premier plan n'appartient ni à ZyrDesk ni à l'image, le journal nomme maintenant la fenêtre qui le tient (processus, programme, titre) au lieu de dire seulement « ailleurs ». Une fenêtre tierce s'y est vue une fois, brièvement, à l'instant même du clic sur le bouton ; d'où elle vient n'est pas établi, et cette ligne est ce qui permettra de le savoir si ça revient.

**~~Décision~~ corrigée le 2026-08-23 par [D31](#d31-le-clavier-de-la-session-se-rend-par-le-focus-et-jamais-par-le-premier-plan-2026-08-23-pendant-m4).** Le raisonnement ci-dessus est faux sur son point central : l'image est portée comme une fenêtre fille de la nôtre pendant toute une session, et une fenêtre fille ne peut jamais être celle du premier plan. La demande décrite ici ne pouvait donc rien faire d'autre que réactiver notre propre fenêtre. Seul le diagnostic ajouté (nommer la fenêtre tierce) est conservé.

## D31. Le clavier de la session se rend par le focus, et jamais par le premier plan (2026-08-23, pendant M4)

**Décision.** Tout ce qui rend le clavier à l'image passe par une seule voie : l'entrée que ZyrDesk a jointe à celle du moteur, dans laquelle le focus est confié à l'image. Le premier plan n'est plus jamais demandé pour ça. Et rien n'est tapé vers la session sans avoir d'abord rendu ce focus et vérifié qu'il a bien atterri sur l'image.

**Ce qui l'a rendu nécessaire.** Dit par Victor : « Non ça a rien changé et le bouton statistiques dans le fab ne fait rien fréro j'ai l'impression que tu fais du bricolage là ». C'était juste. [D30](#d30-redonner-le-clavier-au-bouton-flottant-redonne-aussi-le-premier-plan-2026-08-23-pendant-m4) demandait le premier plan pour une fenêtre qui ne peut pas l'avoir : l'image est portée comme fille de la fenêtre d'accueil ([D21](#d21-limage-du-bureau-distant-saffiche-dans-la-fenêtre-de-zyrdesk-2026-08-19-pendant-m4)), et le système donne le premier plan au chef de famille, jamais à un membre. La demande réussissait donc à réactiver notre propre fenêtre, où le premier plan était déjà, et le journal le disait sans que ce soit lu : « le premier plan est à ZyrDesk », jamais « à l'image », de la première image d'une session à la dernière.

**Ce que ça répare vraiment.** Le bouton Statistiques. Cliquer sur le bouton flottant donne le clavier à la page de ce bouton ; la frappe envoyée ensuite était lue par notre propre vue web et jetée, pendant que Windows répondait que l'envoi avait réussi, comme il le fait toujours. Le journal disait « statistiques envoyé au lecteur », et c'était vrai : envoyé chez nous. Le clavier est maintenant rendu à l'image et vu y atterrir avant chaque frappe, sinon la fenêtre le dit et n'envoie rien.

**Ce que ça ne répare pas.** Alt+Tab après un passage par le bouton flottant. La cause en est établie et elle est ailleurs : le moteur client décide qu'il tient le clavier en comparant sa propre fenêtre à celle du premier plan du système. Portée dans la nôtre, la sienne ne peut plus jamais être celle-là, donc au premier message de focus qui lui parvient il conclut qu'il l'a perdu et relâche sa capture des touches du système, définitivement pour la session. Traité à part par [D32](#d32-les-touches-que-windows-garde-pour-lui-sont-reprises-par-zyrdesk-pas-par-le-moteur-2026-08-23-pendant-m4).

**Ce que ça coûte.** Le journal dit une ligne de plus par ouverture et par fermeture du menu flottant, et nomme désormais le premier plan à chaque fois qu'il parle du clavier.

## D32. Les touches que Windows garde pour lui sont reprises par ZyrDesk, pas par le moteur (2026-08-23, pendant M4)

**Décision.** Tant qu'une session est à l'écran **et au premier plan**, ZyrDesk se met devant chaque frappe de l'ordinateur, intercepte Alt+Tab, Alt+Échap et Ctrl+Échap avant que Windows n'agisse dessus, et les porte telles quelles à la fenêtre de l'image. Partout ailleurs, sur toutes les autres touches, et pour les frappes que ZyrDesk envoie lui-même, rien n'est touché. L'option du moteur client qui faisait ça, demandée par [D28](#d28-alt-tab-et-la-touche-windows-agissent-sur-lordinateur-distant-2026-08-23-pendant-m4), est retirée : l'intention de D28 tient, le moyen change.

**Pourquoi pas en les réclamant, ce qui serait plus propre.** Parce que Windows refuse. Réclamer une combinaison, comme ZyrDesk réclame ses propres raccourcis, est le moyen sans concurrence et il a été essayé : le système en a rendu **trois sur quatre**, écrit tel quel dans le journal (`1 combinaison tenue, 3 refusées`). Alt+Tab, Alt+Maj+Tab et Alt+Échap sont à lui et il ne les cède pas, quoi qu'on demande. Seul Ctrl+Échap se réclame, ce qui ne sert à rien tout seul. Se mettre devant les frappes n'est donc pas un choix parmi plusieurs : c'est le seul moyen, et c'est celui que tous les bureaux à distance emploient.

**Ce qui l'a rendu nécessaire.** Deux choses dites par Victor, à deux tours d'écart. D'abord « Non ça a rien changé » : le moteur ne peut pas se servir de son option ici. Il décide qu'il tient le clavier en comparant sa propre fenêtre à celle que le système appelle celle du premier plan ; la sienne est portée dans la nôtre pendant toute la session, donc c'est une fenêtre fille, et une fenêtre fille n'est jamais celle-là ([D31](#d31-le-clavier-de-la-session-se-rend-par-le-focus-et-jamais-par-le-premier-plan-2026-08-23-pendant-m4)). Au premier message de focus qui lui parvient, quelques secondes après le début, il conclut qu'il a perdu le clavier et relâche ces touches pour le reste de la session.

Ensuite : « je perdais mes raccourcis clavier de zyrdesk comme par exemple alt + & pour switcher plein ecran/fenetré ». C'est la seconde moitié, et elle condamne l'option pour de bon. La façon dont le moteur reprend ces touches est de se mettre devant chaque frappe de tout l'ordinateur et d'avaler **Alt et Ctrl en entier**, avant que quiconque les voie. Tous les raccourcis du produit sont des combinaisons Alt : tant que le moteur tenait ces touches, aucun ne fonctionnait, et on ne pouvait plus sortir du plein écran au clavier.

**Ce qui a fait durer ça six tours : la reprise posait des questions.** Le système appelle ce genre de reprise sur le fil qui l'a demandée, **chaque frappe de tout l'ordinateur attend cet appel**, et une réponse qui tarde plus d'un tiers de seconde fait remettre la touche au système comme s'il n'y avait eu aucune reprise. Or la reprise demandait, à chaque touche, où était le premier plan et si l'image existait encore. Ces questions-là vont au gestionnaire de fenêtres, et **un autre fil du même programme peut le tenir occupé une demi-seconde** pendant qu'il déplace des fenêtres.

Le journal l'a fini par le montrer à la seconde près : `retour en fenêtre rendu au système : en fenêtre en 489 ms`, et à cette même seconde le premier plan qui part au sélecteur de Windows et un relâchement de Tab arrivant sans l'appui qui allait avec. Basculer plein écran, redimensionner, poser le bouton flottant : chacun de ces gestes prend environ une demi-seconde de gestionnaire de fenêtres, et le bouton flottant en déclenche. D'où « ça marche, je touche au fab, ça ne marche plus », dit six fois et vrai six fois.

**Plus aucune question n'est posée depuis là.** Où est le premier plan est calculé ailleurs, sur des fils qui peuvent attendre, et laissé sous forme de nombre. La fenêtre de l'image est lue comme un nombre elle aussi, sans demander si c'est encore une fenêtre : un nombre périmé coûte un message envoyé dans le vide, que le système refuse et qui ne coûte rien. Et la reprise a un fil à elle, qui ne fait rien d'autre que lire ses messages. *La manière dont ce nombre est tenu à jour a changé le même jour : voir [D33](#d33-le-premier-plan-est-suivi-et-non-plus-sondé-2026-08-23-pendant-m4).*

**Une condition de trop est tombée avec.** Il était demandé, en plus, que le clavier soit **à l'image**. C'est hors sujet : ce qui est repris est déposé à la fenêtre de l'image par son nom, ce qu'aucun focus ne décide. Restent deux conditions, et elles se lisent sans rien demander à personne.

**Pourquoi ce n'est pas une fonctionnalité mise dans un moteur.** Elle n'y est pas mise : rien n'est ajouté au moteur, et rien de nouveau ne lui est demandé. Ce qu'il reçoit est une frappe ordinaire à sa propre fenêtre, qu'il transmet comme il transmet tout le reste. La fenêtre que le système appelle celle du premier plan est la nôtre, donc le programme qui peut reprendre ces touches est le nôtre, et il se contente de les passer.

**Ce qui garde ça sûr.** Deux conditions, toutes les deux exigées, et lues à chaque touche : une image est à l'écran, et le premier plan appartient à cette session. Faute d'une seule, la touche part au système comme d'habitude. Tab et Échap seules ne sont jamais reprises : ce sont des touches ordinaires, et seule la compagnie qu'elles gardent en fait des touches du système. Une touche reprise à l'appui l'est aussi au relâchement, quoi qu'il arrive entre les deux.

**Ce que ça coûte.** Chaque touche de cet ordinateur passe par un test de ZyrDesk tant qu'une session est à l'écran. Le test est court par construction, et rien ne s'écrit dans le journal depuis là : le journal est un verrou et un fichier vidé sur le disque, et un système qui trouve cette route lente décroche le tout sans prévenir. Ce qui est repris est compté, et la surveillance de session l'écrit une seconde plus tard.

**Ce qui reste imparfait.** Menu du bouton flottant ouvert, le clavier est à ce menu, donc l'ordinateur distant ne sait pas qu'Alt est enfoncée et reçoit un Tab seul plutôt qu'un Alt+Tab. C'est une seconde ou deux par ouverture de menu, et c'est préférable au défaut qu'on vient de fermer.

**Ce qui va avec : plus aucune touche coincée.** Si une modificatrice est enfoncée et que le premier plan part ailleurs avant qu'elle ne remonte, l'ordinateur distant ne voit jamais le relâchement et croit la touche tenue pour toujours ; tout ce qui est tapé ensuite y arrive en Alt et une lettre, ce qui ne fait rien et ressemble trait pour trait à un clavier mort. Dit par Victor : « j'ai même carrément perdu le clavier dans la session », puis, un tour plus tard, « ce bug tu me le ramène toujours ». ZyrDesk relâche donc là-bas, à chaque tour de la surveillance de session, toutes les modificatrices qu'aucun doigt ne tient, lues sur le clavier physique et nulle part ailleurs.

**Sans condition, et c'est là que le premier essai a échoué.** Ce relâchement n'était demandé que lorsque le clavier revenait à l'image après en être parti, et il n'a jamais eu lieu une seule fois : ce qui abandonne une modificatrice, c'est le premier plan qui s'en va, et le clavier n'est pas obligé de le suivre. ZyrDesk gardait donc le clavier et répondait « oui, toujours là » pendant qu'Alt restait coincée au loin. Rien n'est envoyé pour une touche qu'un doigt tient réellement, donc demander à chaque tour ne coûte rien, et une seule modificatrice touchée depuis le dernier passage suffit à déclencher le suivant.

**Et l'état d'Alt et Ctrl est compté sur le flux lui-même**, plus demandé au système au moment où une touche arrive. Cette question-là, posée de l'intérieur du traitement d'une autre touche par le système, sur une touche qu'il n'a pas fini de traiter, n'est pas une chose sur laquelle asseoir une fonctionnalité : une Alt+Tab sur quatre était lue comme un Tab tout seul et laissée passer, et Windows changeait de fenêtre sur cet ordinateur-ci. Le flux est seul juge de ce que le flux transporte. Il est amorcé au démarrage de la session par une lecture du clavier physique, pour le cas d'une session ouverte un doigt déjà sur Alt.

**Ce qui reste ouvert : la touche Windows.** Elle n'est pas reprise, et c'est la seule que ce chemin ne peut pas servir. Le moteur refuse de la transmettre à l'ordinateur distant tant que sa propre capture des touches du système ne tourne pas, ce qui dans ce produit n'arrive jamais. La reprendre ici n'ouvrirait donc de menu nulle part, ni là-bas ni ici, ce qui est pire que de la laisser tranquille : laissée tranquille, elle fait ce qu'elle a toujours fait sur cet ordinateur. Ctrl+Maj+Échap, le gestionnaire des tâches, part au loin comme les autres ; si ça gêne à l'usage, c'est une ligne à retirer de la liste.

## D33. Le premier plan est suivi, et non plus sondé (2026-08-23, pendant M4)

**Décision.** Windows dit à ZyrDesk où passe le premier plan, à l'instant où il le déplace, et ZyrDesk n'a plus à le lui demander. Le nombre que lit la reprise des touches système est écrit là, sur un fil qui ne fait que ça, pour toute la durée d'une session. Et refermer le menu du bouton flottant rend à la session le premier plan en plus du clavier.

**Ce qui l'a rendu nécessaire.** Dit par Victor : « Y'a rien à faire dès que j'ouvre ce putain de fab je perd le alt tab il repasse sur client only ». Son journal, cette fois, donne les deux moitiés de la réponse.

**Première moitié : un nombre vieux d'une seconde.** [D32](#d32-les-touches-que-windows-garde-pour-lui-sont-reprises-par-zyrdesk-pas-par-le-moteur-2026-08-23-pendant-m4) a sorti la question du chemin d'une frappe, ce qui était nécessaire ; mais la réponse n'était alors recalculée qu'à chaque redessin de la barre de titre et à chaque tour de la surveillance de session, donc au plus une fois par seconde. Or le sélecteur de fenêtres de Windows prend le premier plan et le rend en bien moins que ça. Le journal montre les deux à la suite : `barre de titre active : le premier plan est à ZyrDesk` à 18:23:40, puis la touche suivante refusée pour `premier plan ailleurs` à 18:23:41. Un seul refus suffit à entretenir le suivant, puisque la touche laissée passer rouvre ce sélecteur. D'où « ça ne marche plus **du tout** » à partir de la première fois.

À quoi s'ajoute que la question posée pouvait répondre « aucune fenêtre » : le système n'a pas de premier plan pendant l'instant où il le passe d'une fenêtre à l'autre, et une session lue exactement là était lue comme ayant perdu un premier plan qu'elle n'avait jamais quitté. Suivi plutôt que demandé, le premier plan est toujours nommé : c'est le système qui donne la fenêtre.

**Seconde moitié : le bouton flottant faisait vraiment partir le premier plan.** Cliquer sur ce bouton donne le focus à sa page ; donner le focus à une fenêtre active celle-ci ou celle dont elle dépend, et cette fenêtre-là est marquée pour ne jamais être activée. Ce qui sort de la demande est donc notre propre fenêtre qui perd le premier plan sans que rien ne l'ait pris, et il tombe sur ce qu'il y a derrière : le bureau de Windows quand la session est en fenêtre. Le journal le montre une seconde après la fermeture du menu, `le premier plan est ailleurs : processus 34640 (explorer.exe)`, avant le moindre Alt+Tab. Refermer le menu redemande donc le premier plan pour la fenêtre d'accueil, et le journal dit ce que Windows en a fait.

**Ce qui garde ça sûr.** Cette demande n'est faite que là, que pendant une session, et que si le premier plan a réellement quitté ZyrDesk et l'image. Elle défait ce que ce programme s'est fait à lui-même ; elle n'arrache rien à personne. Qui est parti vers un autre programme pendant que le menu était ouvert reste où il est allé.

**Ce que ça coûte.** Un second fil pendant une session, qui ne fait que lire ses messages, et une ligne de journal par déplacement du premier plan, laquelle nomme la fenêtre. Ce suivi n'est pas posé sur la route d'une frappe : il est raconté après coup, donc y répondre lentement ne retarde rien de l'ordinateur. Si Windows refuse de le poser, le journal le dit, et le premier plan cesse d'être suivi sans que rien d'autre ne change.

**Ce qui a été retiré avec.** Le calcul du premier plan à chaque redessin de barre de titre et à chaque tour de la surveillance de session. Une seule source, et la lecture unique faite au démarrage d'une session pour savoir d'où l'on part.

## D34. La touche perdue ne l'est pas par ZyrDesk : le crochet est mesuré (2026-08-23, pendant M4)

**Ce que le journal a prouvé, et ça change la nature du défaut.** Après [D33](#d33-le-premier-plan-est-suivi-et-non-plus-sondé-2026-08-23-pendant-m4), une session a été relue frappe par frappe. Entre deux lectures : `11 frappe(s) vues` contre `8` avant, donc **trois** touches, et **une seule** candidate, un relâchement de Tab. Un Alt+Tab en fait quatre : Alt enfoncée, Tab enfoncée, Tab relâchée, Alt relâchée. Les trois vues sont Alt enfoncée, Alt relâchée et Tab relâchée : **l'appui de Tab n'est jamais arrivé jusqu'à ZyrDesk**. Le compteur du programme monte au premier geste du crochet, donc un crochet appelé et lent compterait quand même ; celui-ci n'a pas été appelé du tout.

Toutes les causes des tours précédents étaient des conditions que ZyrDesk évaluait mal. Celle-ci n'en est pas une : ZyrDesk a répondu juste à tout ce qu'on lui a donné, et une touche ne lui a pas été donnée. Tout ce qui suit dans ce journal en découle et est correct : le sélecteur de Windows ouvert, le premier plan parti, donc les touches suivantes rendues au système, ce qui est exactement ce qu'on veut quand la session n'est plus devant.

**Trois raisons possibles, et rien dans le code ne permet de trancher entre elles.** Le système a pu passer outre le crochet parce qu'il a jugé ce programme trop lent à répondre (il tient chaque frappe de tout l'ordinateur et la rend telle quelle passé un tiers de seconde) ; ou un autre crochet posé après le nôtre, donc appelé avant, a mangé la touche ; ou l'appel a eu lieu sous une forme que rien ne comptait. Deviner laquelle serait recommencer les six tours précédents.

**Donc le crochet se mesure lui-même, sur la route même des frappes, et sans rien y ajouter qui attende.** Quatre nombres, tous des lectures de mémoire ou d'horloge, aucun appel au gestionnaire de fenêtres :

- **Le flux contre lui-même** : combien de Tab enfoncées et combien de relâchées, combien d'Alt de chaque côté. Une session ne peut pas tenir deux relâchements de Tab pour un appui, et c'est la seule façon de voir une frappe qui n'est jamais venue.
- **L'âge d'une frappe en arrivant.** Windows horodate chaque frappe ; comparé à l'heure d'arrivée, l'écart est ce que le système et tout crochet posé devant nous ont consommé avant nous.
- **Le temps passé chez nous**, en microsecondes, mesuré sur toutes les sorties de la fonction. C'est le nombre qui doit rester petit, et le seul dont ce programme réponde.
- **Les appels qui ne parlaient pas d'une touche**, que rien ne comptait jusqu'ici et qui seraient donc restés invisibles.

Grand devant, petit chez nous : l'attente n'est pas la nôtre. Grand chez nous : elle l'est. Les deux petits avec un appui manquant : personne n'a attendu et la touche a été prise ailleurs.

**Une réponse de plus, distincte, et elles se ressemblaient.** Un relâchement dont l'appui n'a pas été repris était compté d'une seule façon. Il y en a deux, de sens opposé : la session n'était pas devant et l'appui a été laissé passer exprès, ce qui est normal ; ou elle l'était, donc l'appui aurait été porté au loin s'il était venu, donc il n'est pas venu. La seconde est le défaut ci-dessus, et elle a maintenant son propre compte.

**Et le premier plan est noté pour chaque candidate**, relâchements compris. Il n'était noté qu'aux appuis, donc le journal collait à un relâchement la réponse d'un appui parfois vieux de plusieurs minutes.

**Une seule chose a changé de comportement : le fil du crochet passe au-dessus des fils ordinaires.** C'est le seul fil du produit qui ait une échéance réelle, il ne tourne jamais et ne fait que se réveiller pour répondre, donc rien sur la machine ne perd quoi que ce soit à ce qu'il passe en premier. Ce n'est pas un correctif à l'aveugle : c'est retirer un risque connu d'un fil qui n'a pas le droit de répondre en retard, sur une machine, un portable qui décode de la vidéo sur tous ses coeurs, où un fil ordinaire peut attendre bien plus longtemps qu'une frappe n'a le droit d'attendre.

## D35. Le crochet des touches est reposé en refermant le menu flottant (2026-08-23, pendant M4)

**Ce que les mesures de [D34](#d34-la-touche-perdue-ne-lest-pas-par-zyrdesk--le-crochet-est-mesuré-2026-08-23-pendant-m4) ont répondu, et elles ne laissent qu'une possibilité.** La session mesurée dit, à la ligne près : `au plus 0 ms d'attente avant nous et 53 µs chez nous, 0 appel(s) hors sujet`. Personne n'a attendu avant nous, ZyrDesk répond en cinquante microsecondes contre une limite de trois cent mille, et aucun appel n'est venu sous une forme non comptée. Les trois causes envisagées, il en reste une.

**Le flux contre lui-même dit le reste.** Dix Alt+Tab portées d'affilée, tout équilibré : `Tab 10 enfoncée(s) et 10 relâchée(s), Alt 4 et 4`. Le menu du bouton flottant est ouvert et refermé, une fois. Alt+Tab suivant : **une** frappe arrive sur les quatre, `Tab 10 enfoncée(s) et 11 relâchée(s), Alt 4 et 4`. L'appui d'Alt, l'appui de Tab et le relâchement d'Alt n'ont jamais été apportés. Tout le reste de la session s'ensuit et est correct.

**Donc quelque chose s'est posé devant nous sur cette route.** Windows appelle ces crochets du plus récent au plus ancien : un crochet posé après le nôtre voit chaque frappe avant nous et peut la garder, auquel cas nous ne sommes pas appelés du tout. Ce qui se pose là entre les deux moments, c'est une vue web à nous qui devient la fenêtre active pour la première fois de la session, ce qui est la seule chose qui s'y produise et exactement ce qu'est la première utilisation de ce menu. Le journal montre le premier plan rebondir quatre fois entre nos propres fenêtres à cette seconde-là.

**Windows n'offre aucun moyen de rester le premier.** Reposer le crochet est la façon dont ça se fait, et c'est ce que font les outils de clavier depuis toujours.

**Et ça marche : le journal le montre.** Sur la première version, juste après `1 reprise(s) du crochet`, treize Alt+Tab portées en cinq secondes sur une session qui n'en portait plus aucune. Puis ça se défait de nouveau quelques secondes plus tard, **sans que rien de chez nous ne soit touché entre-temps**. C'est ce qui fait que c'est une chose à refaire et pas une chose à faire une fois : ce qui se pose devant nous n'est pas lié au menu du bouton flottant, qui n'est qu'une des occasions.

**Donc c'est redemandé à chaque moment où quelque chose a pu se poser devant nous** : en refermant le menu du bouton flottant, et quand le premier plan revient à la session après être parti chez un autre programme. Pas à chaque tour de surveillance, pas sur minuterie, pas à chaque frappe.

**La première version a été reprise le jour même, et c'est important.** Elle démontait le fil du crochet et en construisait un autre, depuis le fil qui dessine, lequel attendait alors que l'ancien ait fini ; et pendant ce temps chaque frappe de tout l'ordinateur attendait ce fil-là. Dit par Victor : « ça m'a carrément bloqué le alt tab sur mon propre pc a un moment c'est encore pire ». C'était vrai et c'était pire. Un crochet appartient à son fil et ne peut être retiré que là : le fil est donc **prévenu** par un message posé, qui n'attend rien, et il repose son propre crochet entre deux de ses messages. Rien ne démonte rien, et rien n'attend nulle part.

**Ce que ça ne touche pas.** Ce qui est tenu enfoncé pour le compte de l'ordinateur distant reste tenu : c'est le même crochet, sur le même fil, pour la même session.

**Ce que le journal en dit.** `crochet posé N fois` compte les poses réelles, faites sur le fil, la première comprise. À lire à côté de `Tab X enfoncée(s) et Y relâchée(s)` : égaux, les frappes arrivent ; dépareillés, quelque chose les prend avant nous.

**~~Décision~~ reprise le 2026-08-23 par [D37](#d37-alt-se-lit-dans-le-nom-que-windows-donne-à-la-frappe-2026-08-23-pendant-m4) : la reposée est retirée en entier.** Elle reposait sur une hypothèse jamais prouvée, et elle perd elle-même des frappes : entre le retrait et la pose il n'y a aucun crochet, et plus largement le fil n'est plus dans l'attente de ses messages, donc la frappe qui tombe là est perdue sans trace, tous les compteurs vivant à l'intérieur de la fonction qui n'est pas appelée. Fermer le menu la déclenchait **deux fois** (une fois directement, une fois parce que reprendre le premier plan déclenche la seconde demande), d'où `crochet posé 3 fois` et exactement les deux appuis manquants de cette session-là. Ce que la reposée prétendait corriger l'est autrement et à la source.

## D36. Un premier plan perdu moins d'une demi-seconde n'est pas perdu (2026-08-23, pendant M4)

**Ce que les mesures de [D34](#d34-la-touche-perdue-ne-lest-pas-par-zyrdesk--le-crochet-est-mesuré-2026-08-23-pendant-m4) et la reprise de [D35](#d35-le-crochet-des-touches-est-reposé-en-refermant-le-menu-flottant-2026-08-23-pendant-m4) ont réglé, et ce qu'il restait.** Après la reprise du crochet, les frappes arrivent : le journal montre `Tab 7 enfoncée(s) et 7 relâchée(s)`, équilibré, ce qui n'était jamais le cas avant. Le problème « la frappe n'arrive pas » est clos. Restait un dernier défaut, d'une nature encore différente.

**Ce que le journal montre.** En refermant le menu du bouton flottant, le premier plan fait un aller-retour de quelques dixièmes de seconde : `le premier plan passe à ZyrDesk`, puis `passe ailleurs : explorer.exe`, puis revient. Le bouton est une fenêtre à nous, et l'utiliser fait rebondir le premier plan sur le shell de Windows un instant avant qu'il ne revienne. Un Alt+Tab qui tombe pile dans cet instant était jugé « premier plan ailleurs », donc laissé passer au système, où il ouvrait le sélecteur de tâches de cet ordinateur ; la fenêtre du sélecteur tenait alors le premier plan pour de vrai, et tenait dehors tous les Alt+Tab suivants. Un seul dixième de seconde mal tombé lançait toute la cascade. Le journal la nomme à la lettre : `Changement de tâche`, le titre de ce sélecteur.

**Le correctif.** Un premier plan parti depuis moins d'une demi-seconde n'est pas un premier plan perdu. Tant que ce court délai n'est pas écoulé, la session est tenue « au premier plan », l'Alt+Tab est porté, le sélecteur ne s'ouvre pas, et la cascade ne démarre jamais. Un vrai départ, en cliquant une fenêtre de cet ordinateur, reste dehors au-delà du délai et rouvre la porte comme il se doit. Le délai part de l'instant du premier départ, pas du dernier saut entre deux fenêtres tierces.

**Ce que ça coûte.** Après avoir cliqué une fenêtre locale, l'Alt+Tab part encore vers l'ordinateur distant pendant une demi-seconde. C'est court, et c'est le prix pour que le bouton flottant cesse de tout casser.

**Ce que le journal en dit.** `N portée(s) sauvée(s) par le délai de grâce` compte les frappes portées à la session alors que le premier plan brut était ailleurs. Non nul après un passage par le bouton, avec les Alt+Tab qui continuent d'être portés, la cause est bien celle-ci et le correctif tient.

## D37. Alt se lit dans le nom que Windows donne à la frappe (2026-08-23, pendant M4)

**Le défaut, prouvé par le journal et par une relecture complète du code.** `1 que le système n'aurait pas mangées`, à côté de `Alt 2 enfoncée(s) et 3 relâchée(s)`. Un appui d'Alt n'est jamais arrivé jusqu'à ZyrDesk. Or ZyrDesk ne connaissait l'état d'Alt qu'en le comptant sur les frappes qu'il reçoit lui-même : un appui manquant, et il croit qu'aucun doigt n'est sur Alt. Le Tab suivant est alors jugé un Tab ordinaire et laissé au système, qui ouvre le sélecteur de cet ordinateur, lequel prend le premier plan, et plus rien ne repart. **Un état mémorisé qui ne peut jamais se corriger : tant que le doigt reste sur Alt, les seules frappes qui pourraient le remettre d'aplomb sont justement celles qui sont mal jugées.**

**Le correctif : ne plus mémoriser ce que le système dit déjà.** Une touche frappée avec Alt tenue n'est pas une frappe ordinaire pour Windows, c'en est une « système », et il le dit dans le nom du message qu'il nous tend, pour cette frappe et aucune autre. C'est gratuit, ça ne peut pas vieillir, et surtout **ça ne peut pas se perdre** : ça vient avec la frappe au lieu d'être retenu d'une frappe précédente. Le flux reste à côté, pour Control, dont aucun nom de message ne parle.

**Ce qui a été écarté, et pourquoi.** Lire Alt sur le clavier physique au moment où le Tab arrive, ce qui semblait l'évidence : ça remet un appel au gestionnaire de fenêtres sur la route à échéance, exactement l'invariant payé par cinq rondes (voir [D32](#d32-les-touches-que-windows-garde-pour-lui-sont-reprises-par-zyrdesk-pas-par-le-moteur-2026-08-23-pendant-m4)), et un appel qui dépasse le délai fait **retirer le crochet en silence et définitivement** sur Windows 7 et suivants. Le remède aurait pu causer le mal, en permanent. Microsoft documente d'ailleurs que l'état asynchrone d'une touche n'est pas à jour pendant qu'on traite cette touche.

**Trois autres défauts trouvés au passage, tous de la même famille : un état mémorisé qui dérive.**

- **Les frappes envoyées par un programme ne mènent plus l'état d'Alt.** Chaque raccourci que le menu flottant envoie est Ctrl, Alt, Maj, la lettre, puis les trois relâchés ; ces relâchements revenaient par notre propre crochet et posaient Alt à zéro **pendant qu'un doigt la tenait**. Seules les frappes d'un doigt comptent maintenant, et le décompte du journal ne compte plus qu'elles non plus, ce qui rend l'équilibre `Tab X et Y` réellement lisible.
- **L'état est semé sur le fil du crochet et non des millisecondes avant qu'il existe.** Il était lu sur le fil appelant, avant même que le fil du crochet soit démarré : un Alt enfoncé dans cet intervalle était invisible tant que le doigt restait dessus.
- **« L'appui n'est jamais arrivé » veut enfin dire ça.** Cette réponse confondait deux choses opposées : l'appui est venu et a été laissé passer exprès, ce qui est normal, et l'appui n'est jamais venu, ce qui est le vrai défaut. C'est ce qui a rendu un journal ambigu. Les deux sont désormais comptées à part.

**Ce que le moteur n'est pas.** Vérifié en remontant jusqu'au commit exact du SDL livré : ni le moteur client ni SDL ne posent de crochet clavier quand la capture des touches système est désactivée, ce qui est notre cas. La piste « le moteur passe devant nous » est close.

## D38. L'analyse statique suit la dernière version de Rust, et c'est elle qui allume le rouge (2026-08-23, pendant M4)

**Constat.** L'intégration continue était rouge sur chaque commit alors que le produit se compilait partout sans une erreur. Sur les quatre travaux de la CI, trois passaient : tests Windows, tests Linux, et construction de l'installateur Windows. Seul « Format et analyse statique » échouait, et seulement à l'étape clippy, sur **une** règle : `chunks_exact_mut` appelé avec une taille constante, à `crates/zyr-ui/src/tray.rs`.

**La cause n'est pas dans le code, elle est dans l'écart de versions.** La CI installe la dernière version stable de Rust à chaque exécution. Cette règle-là est apparue dans une version postérieure à celle des machines de développement : localement elle n'existe pas, donc rien ne pouvait la voir avant de pousser. Écart mesuré ce jour-là : 1.94.1 en local contre 1.98.0 sur la CI.

**Corrigé à la source**, en disant quatre comme une taille et non comme un nombre : pris comme un nombre, les tranches reviennent une par une et rien ne promet qu'elles font quatre octets, donc chaque lecture doit répondre d'une longueur qui ne peut pas se produire. Vérifié en installant la version exacte de la CI : plus une seule remarque sur tout l'espace de travail.

**Ce que ça coûte de laisser la CI suivre la dernière version.** Chaque sortie de Rust peut allumer le rouge sur un commit qui n'y est pour rien. C'est le prix d'apprendre les nouvelles règles tôt, et il est payable tant que quelqu'un regarde la lampe. Ce qui a manqué ici n'est pas la politique de version : c'est que personne ne regardait. Figer la version dans `rust-toolchain.toml` supprimerait la surprise et supprimerait aussi les règles nouvelles jusqu'à une montée décidée ; à trancher si le rouge fortuit revient.

## D39. Le premier plan tombé est repris quand il tombe, et non un instant avant (2026-08-24, pendant M4)

**Constat.** Alt+Tab part vers l'ordinateur d'en face tant que la fenêtre est petite, et cesse d'y aller dès qu'on l'agrandit ou qu'on ouvre le menu du bouton flottant. À partir de là, c'est le sélecteur de fenêtres de cet ordinateur-ci qui s'ouvre, et la session reste sourde.

**Ce que le journal établit.** Le crochet clavier compte chaque frappe que Windows lui présente. Entre deux relevés encadrant un Alt+Tab, il en a vu une seule, un Tab relâché, sans l'appui du Tab ni celui du Alt. Les appuis ne sont donc pas refusés par ce programme : ils ne lui sont pas présentés. Le crochet répond en microsecondes quand il est appelé, n'attend derrière personne, et aucune frappe injectée n'est en cause ; il est appelé de nouveau la seconde suivante, donc il n'a pas été retiré.

**Le défaut qui est corrigé.** À chacun des deux moments, le premier plan tombe sur le bureau, personne ne l'ayant pris. Le code connaissait déjà cette chute et avait une réparation pour elle, mais celle-ci s'exécutait à la fermeture du menu, c'est-à-dire avant la chute : elle lisait un premier plan encore à nous et rentrait chez elle. Sa ligne est absente du journal de chaque session fautive, et la chute y arrive une ligne plus loin. La réparation est désormais armée à la fermeture du menu et dépensée par la veille qui apprend le déplacement du premier plan à l'instant où il a lieu ; elle rencontre la chute au lieu de lui courir après. Ce que ce programme s'est fait à lui-même est défait ; un premier plan que quelqu'un est réellement allé chercher ailleurs n'est pas repris, rien n'ayant été annoncé avant lui.

**Ce que l'essai suivant a montré, et la reprise a été retirée.** La réparation s'est déclenchée, et sa ligne a dit « Windows a refusé », sur chaque essai. Windows n'accorde le premier plan qu'au programme qui le tient déjà ou qui a reçu la dernière frappe, et quand la chute est suivie d'un Alt+Tab, c'est le shell qui a eu les deux. Cette route est fermée, et tout ce qui avait été ajouté pour elle a été retiré. Ce que la chute coûtait est traité à sa racine en D42 : le shell au premier plan n'est plus quelqu'un d'autre, donc une chute ne coûte plus rien aux touches.

**Ce qui reste ouvert.** Pourquoi certains appuis ne sont pas présentés au crochet n'est pas établi. Deux pistes tiennent devant les faits, sans qu'aucune soit prouvée : une fenêtre élevée au premier plan, à qui Windows interdit à un programme ordinaire de voir les touches destinées, et le sélecteur de fenêtres de Windows lui-même, qui prend le clavier entre l'appui et le relâchement de la touche qui l'ouvre. Le journal de l'essai fautif montre un « Administrator: PowerShell » au premier plan aux deux secondes exactes où des appuis manquent, ce qui suffit à contaminer l'essai sans suffire à conclure. Le prochain essai se fait sans aucune fenêtre administrateur ouverte.

## D40. Alt se lit de trois côtés, et un appui jamais reçu ne coûte plus la session (2026-08-24, pendant M4)

**Le défaut, pris sur le fait.** Une ligne du journal le montre entière :

```
Tab 1 enfoncée(s) et 0 relâchée(s), Alt 0 et 0 ; 1 que le système n'aurait pas mangées ;
la dernière était Tab enfoncée, Alt non, premier plan à l'image
```

Un Tab arrive, le premier plan est bon, et il est pourtant laissé passer parce que ce programme croit qu'aucun doigt n'est sur Alt. Le sélecteur de fenêtres de cet ordinateur s'ouvre dessus, ce qui prouve que le système, lui, avait bien vu l'Alt. À partir de là tout s'enchaîne : le sélecteur prend le premier plan, et chaque Alt+Tab suivant est refusé faute de session devant.

**Pourquoi les deux sources d'alors ne pouvaient pas le voir.** Alt était lu du nom que le système donne à la frappe, et du flux de touches que ce programme suit. Le nom ne vaut que pour Alt et n'est donné qu'aux frappes que le système appelle siennes ; le flux, lui, ne peut compter que ce qui lui est présenté, et le même relevé montre des relâchements d'Alt sans les appuis correspondants, donc des appuis qui ne sont jamais arrivés jusqu'ici. Un appui manquant laisse le flux persuadé que rien n'est tenu, et le Tab d'après est jugé ordinaire.

**Corrigé en demandant au clavier.** Une troisième source est jointe aux deux autres : l'état réel des doigts, lu de la table que le système tient en mémoire. Ce n'est pas une question posée au gestionnaire de fenêtres, donc elle peut être posée depuis la route que chaque frappe emprunte, et c'est la lecture sur laquelle le rattrapage des modificateurs restés en l'air repose déjà. Les trois ne peuvent que manquer un modificateur, jamais en inventer un, donc les joindre ne peut que réparer. Le compte des touches portées grâce aux doigts seuls est écrit dans le journal, à côté de celui du délai de grâce, pour que cette décision se juge sur un nombre.

**Conséquence tenue.** Ce qui est annoncé au moteur suit la même règle : un Tab porté pour un Alt+Tab et remis comme un Tab nu ne bougerait rien au loin, ce qui de la main se voit comme une session qui avale la touche.

## D41. Le moteur client ne refuse pas Alt+Tab, et la remise elle-même n'était vérifiée nulle part (2026-08-24, pendant M4)

**Ce que la lecture des moteurs a écarté.** Le soupçon portait sur le moteur client, qui a sa propre capture des touches du système et la croit inactive tant que sa fenêtre n'est pas celle du premier plan, ce qu'elle ne peut pas être puisqu'elle est portée dans la nôtre. Le soupçon est levé : dans `app/streaming/input/keyboard.cpp`, cette condition ne garde que la touche Windows et le modificateur Meta. Tab n'est gardé par rien, et une fois la frappe reçue elle est envoyée à l'ordinateur d'en face sans autre condition. La bibliothèque d'affichage, lue à la version que le moteur embarque, transforme un message posté en frappe exactement comme une frappe réelle, sans regarder qui a le focus. Le moteur n'avale donc pas Alt+Tab.

**Ce que cette lecture a mis au jour.** Il restait un maillon sans preuve, et c'est le nôtre. La touche est prise à cet ordinateur, donc le système n'agira jamais dessus ; elle est ensuite postée à la fenêtre du moteur, et **la réponse du système à cette remise était jetée**. Une remise refusée, ou une fenêtre disparue, fait une frappe évanouie des deux ordinateurs à la fois sans que rien nulle part ne le dise. Le journal comptait la touche comme « portée » et s'arrêtait là, ce qui se lit à tort comme un travail fait.

**Corrigé.** La réponse est lue, et deux nombres sont écrits dans le journal : les remises refusées par le moteur, et celles qui n'avaient aucune fenêtre où aller. Zéro est la réponse attendue pour les deux ; toute autre valeur raconte à elle seule ce qui manquait.

## D42. Le shell de Windows n'est pas quelqu'un d'autre (2026-08-24, pendant M4)

**La boucle, et pourquoi aucune des corrections précédentes ne pouvait en sortir.** Un relevé d'essai la montre entière :

```
10 premier plan ailleurs, 10 relâchements de touches laissées passer, 6 portées à la session
```

Dix Alt+Tab laissés passer à Windows parce que la session n'était pas au premier plan, contre six touches portées en tout sur toute la session. Chacun de ces dix ouvre le sélecteur de fenêtres de cet ordinateur ; ce sélecteur prend le premier plan ; le premier plan tenu par un tiers fait laisser passer le suivant, qui le rouvre. La boucle s'entretient et rien n'en sort, sauf un clic dans l'image.

**Ce que le garde-fou disait, et où il se trompait.** La règle était : les touches du système appartiennent à l'ordinateur d'en face tant que la session est au premier plan. Elle est juste. Ce qui était faux est la liste des façons de ne pas y être. Le premier plan quitte la session pour trois sortes de fenêtres, et deux d'entre elles appartiennent au shell de Windows : son bureau, où le premier plan tombe quand plus rien ne le tient, et son sélecteur de fenêtres, qui n'existe que parce qu'on a laissé passer la touche dont il est question. Personne ne bascule vers le shell. Le compter comme un tiers, c'est traiter la conséquence du défaut comme sa justification.

**Corrigé en nommant le shell.** Le premier plan tenu par le processus du shell, reconnu par la fenêtre où il garde le bureau, n'est plus « ailleurs » : la session garde ses touches à travers tout le battement. Quelqu'un qui part vraiment part vers un programme qui a un nom, un navigateur ou un terminal, et ceux-là restent « ailleurs » et rendent les touches comme ils doivent. Le journal les nomme séparément, sans quoi cette décision ne se vérifierait pas.

**Ce que la lecture de la référence a confirmé.** La bibliothèque d'affichage du moteur client fait la même capture pour son propre compte, et son crochet avale Alt, Control, la touche Windows, Tab et Échap d'un bloc, sans jamais demander où est le premier plan. C'est la même idée dite autrement : tant que la session tient le clavier, ces touches ne sont pas à cet ordinateur, et un premier plan qui bat n'y change rien. Ce produit ne peut pas avaler Alt, ses propres raccourcis passant par l'enregistrement de combinaisons du système, qui ne voit jamais une touche avalée ([D32](DECISIONS.md)) ; nommer le shell obtient le même résultat sans y toucher.

## D43. Les touches du système ont un seul propriétaire, et ce peut être le moteur (2026-08-24, pendant M4)

**Le fait qui commande tout.** Le journal établit que certains appuis n'arrivent jamais au crochet clavier de ZyrDesk. Ce n'est pas un refus : la fonction qui décide n'est pas appelée. Le compteur de toutes les frappes vues ne bouge pas, aucune remise n'est refusée par le moteur, aucune fenêtre ne manque, et le crochet répond en dizaines de microsecondes quand il est appelé. Windows ouvre donc son sélecteur avant que ce programme puisse dire quoi que ce soit. Aucune correction portant sur le premier plan, le focus ou un délai ne peut agir sur un événement qui n'arrive pas, et les précédentes traitaient la conséquence. La classification spéciale de l'explorateur ajoutée en D42 est retirée pour cette raison, et pour une seconde : le processus de l'explorateur porte aussi les vraies fenêtres de l'Explorateur et la barre des tâches, donc l'exception rendait à distance des Alt+Tab tapés dans un travail local.

**Ce qu'il fallait changer.** Un crochet bas niveau du clavier est une chaîne partagée, servie du plus récent au plus ancien. Celui de ZyrDesk est posé une fois à l'ouverture d'une session et jamais reposé, par choix ancien et pour de bonnes raisons ; tout ce qui s'installe après lui passe devant. Les moments où la panne apparaît sont exactement ceux où un autre programme en pose un : une fenêtre agrandie, un plein écran, un menu ouvert. La bibliothèque d'affichage du moteur, elle, repose le sien à chaque prise du clavier, et c'est la différence qui compte.

**La voie choisie.** Un seul propriétaire, et dans le programme qui reçoit réellement le clavier. Le moteur client reçoit un mode nouveau, `--capture-system-keys zyrdesk`, qui n'est aucun des trois existants :

- il décide du **focus** de sa propre fenêtre, jamais du premier plan, que cette fenêtre ne peut pas tenir puisqu'elle est portée dans la nôtre. Et il le lit des deux messages que le système envoie à cette fenêtre quand le clavier lui vient et la quitte, pas de ce que la bibliothèque d'affichage en dit : celle-ci répond à la question en comparant sa fenêtre avec celle du premier plan, donc pour une fenêtre portée dans une autre elle signale la première perte et ne peut plus jamais signaler un retour. Le premier essai l'a montré en une ligne, cinq touches portées puis « the session has lost the keyboard » à l'ouverture du menu flottant, et plus rien pendant les vingt secondes suivantes ;
- il ne prend une touche que si **le clavier vient réellement à cette fenêtre**, ce qui demande le focus **et** le premier plan. Les deux sont différents : le produit joint son entrée à celle du moteur et rend le focus à l'image à chaque tour de sa veille, ce qui réussit quel que soit le premier plan, donc le focus seul répond oui pendant que quelqu'un travaille dans un autre programme de cet ordinateur. Un essai l'a montré, dix-sept Alt+Tab tapés dans une autre fenêtre partis à l'ordinateur d'en face. La question est posée d'un coup au système, qui répond quelle fenêtre tient le clavier dans l'entrée à laquelle le premier plan appartient ;
- il **repose son crochet à chaque fois que le clavier lui revient**, donc il redevient le plus récent de la chaîne aux moments précis où la panne se produisait ;
- il n'avale **que Tab et Échap**. Alt, Control, Majuscule et la touche Windows passent intacts, ce qui est la condition pour que les raccourcis de ZyrDesk, tenus par l'enregistrement de combinaisons du système, continuent de fonctionner ; c'est ce qu'avale le mode `always` du moteur qui les avait cassés ([D32](DECISIONS.md)).

La capture propre à la bibliothèque d'affichage reste éteinte dans ce mode, pour la même raison. Ce que le moteur récupère est poussé dans sa file d'événements comme n'importe quelle frappe, donc le chemin qui l'envoie à l'ordinateur d'en face est celui de toutes les autres touches, sans exception à maintenir.

**Les deux voies ne peuvent pas tourner ensemble**, étant le même crochet du système : le choix est un réglage, `system_keys_in_the_engine`, écrit dans le fichier de réglages et porté jusqu'à la ligne de commande du moteur. **Il est à « oui » par défaut.** L'ancienne voie est celle que le journal a prise en défaut, donc la garder par défaut aurait demandé une manipulation à chaque essai pour obtenir le comportement attendu ; c'est la neuve qu'une session ouvre, et le réglage sert à revenir en arrière, pas à avancer. L'ancienne reste entière le temps de juger. Une fois la neuve validée, `crates/zyr-ui/src/keys.rs`, le délai de grâce et le suivi du premier plan qui ne sert qu'à eux s'en vont ensemble. **C'est fait, voir [D47](DECISIONS.md).**

**Conséquence à connaître.** Ce réglage voyage avec le produit, et le moteur qui comprend le mode voyage avec la compilation des moteurs. Un produit reconstruit sans que les moteurs le soient demande donc au moteur un mode qu'il ne connaît pas, et la session ne s'ouvre pas. La routine de mise à jour fait les deux à la suite, et le déplacement du sous-module déclenche la compilation des moteurs, donc les deux avancent ensemble ; il faut seulement attendre qu'elle ait abouti avant de récupérer les moteurs.

**Deux fautes trouvées en chemin et corrigées.** La lecture de l'état des touches depuis l'intérieur du crochet, ajoutée la veille, est retirée : le système n'a pas fini avec la frappe dont il parle à ce moment-là, et le journal l'a confirmé sur une session entière, ce compteur restant à zéro pendant que des appuis manquaient. Et la réponse de la demande de focus était lue comme un échec quand elle valait « personne ne l'avait avant », ce qui est une réponse ordinaire ; ce qui tranche est la lecture prise juste après, comme ailleurs dans le même fichier.

## D44. Le moteur hôte est prié de partir avant d'être pris (2026-08-25, pendant M4)

**Le défaut.** Un ordinateur éteint depuis la session qui le regardait rallume avec l'écran physique resté à la taille et à l'agrandissement du client. ZyrDesk est pourtant bien fermé dessus.

**Ce qui se passait.** Le moteur hôte met le bureau distant à la taille demandée par la session, et le remet comme il l'a trouvé en s'en allant. C'est un travail qu'il fait **en partant**, et seulement là. Le service, lui, l'arrêtait d'un `TerminateProcess`, à l'arrêt du service comme à l'extinction de Windows : le moteur n'exécute alors rien du tout, et l'écran reste à la taille de la personne qui regardait. Le service demandait par ailleurs à Windows l'avis d'extinction ordinaire, qui laisse quelques secondes, au lieu du préavis, qui en laisse cent quatre-vingts.

**Corrigé de la façon dont le moteur attend qu'on le lui demande.** Le service ne le prend plus qu'en dernier recours :

- il lui envoie d'abord l'interruption que porte une console, ce qui est la manière de demander à un programme de s'arrêter sous Windows, et que le moteur écoute déjà : sa réponse est précisément de remettre l'écran puis de s'arrêter ;
- une console appartient à la session où elle a été ouverte, et un service vit dans une session à part, donc il ne peut pas l'atteindre lui-même. Il se relance donc **lui-même dans la session du moteur**, avec un argument réservé, pour porter la demande. C'est exactement ce que fait le service du moteur amont, pour la même raison ;
- il lui laisse vingt secondes, ce que ce même service amont lui laisse, puis le prend s'il n'est pas parti ;
- et il annonce à Windows le préavis d'extinction, avec le temps que l'arrêt demande, afin que ce temps lui soit laissé.

**Vérifiable.** Le journal du service dit désormais lequel des deux s'est produit : parti de lui-même après avoir remis l'écran, ou pris. C'est la première question à poser d'un ordinateur revenu de travers, et rien ne pouvait y répondre avant.

## D45. Un bouton flottant qui n'a jamais rien dessiné n'est pas un bouton (2026-08-25, pendant M4)

**Le défaut.** À une reconnexion, le bouton flottant a entièrement disparu, et le raccourci censé le rappeler n'a rien fait non plus. Le journal de la session, complet du début à la fin, ne dit pas un mot à ce sujet.

**Ce que le relevé établit.** Le premier plan est à l'image pendant toute la session, donc rien n'a caché le bouton pour cette raison. Aucune ligne « menu du bouton flottant ouvert » et aucune ligne « raccourci du menu sans effet » : le raccourci a donc trouvé la fenêtre, l'a montrée et lui a parlé sans que la page réponde. La seule lecture qui tient les deux ensemble est **une fenêtre debout dont la page ne tournait pas** : jamais chargée, ou emportée par les dix-huit heures de veille de l'ordinateur entre les deux sessions.

**Pourquoi rien n'était visible.** La fenêtre n'est montrée que lorsque la page a mesuré ce qu'elle dessine, ce qui est juste : avant, c'est un logo sans logo dedans. Mais rien ne bornait cette attente. Une page muette laissait donc une fenêtre invisible pour toute la session et sourde au raccourci fait pour la ramener, sans trace nulle part. Deux fautes s'ajoutaient à cela : la taille de la dernière fenêtre survivait à sa fenêtre, si bien que la seule ligne qui prouve qu'un bouton a été dessiné manquait sur toutes les sessions sauf la première ; et un refus de construire la fenêtre était dit sur le flux d'erreur, que ce programme, compilé sans console, n'a pas.

**Corrigé en surveillant ce qui n'a pas de recours.** Le bouton est la seule chose à nous posée sur l'image : sans lui, une session n'a plus de sortie que le clavier. La veille, qui passe déjà une fois par seconde, lui laisse trois tours pour dire ce qu'il dessine ; passé cela elle referme sa fenêtre et le tour suivant en remonte une neuve, dont la page repart de zéro. Trois tentatives par session, puis on le laisse tranquille : un bouton qu'on ne sait pas dessiner mérite une ligne de journal, pas une par seconde. La taille est oubliée avec sa fenêtre, et le refus de construire va au journal comme tout le reste.

**Une faute trouvée en chemin.** La taille du logo dont le placement est calculé était restée à cinquante-deux points alors que la page en dessine quarante-quatre depuis qu'il a été réduit : le bouton pendait à dix vrais pixels de son coin pendant toute chaque session.

## D46. La découpe du bouton se pose après le dessin, jamais avant (2026-08-25, pendant M4)

**Le défaut.** Une trace blanche derrière le bouton flottant après avoir cliqué une entrée de son menu, qui disparaissait dès qu'on repassait le curseur sur le logo et revenait au clic suivant.

**Ce que les essais ont établi.** Elle suit le bouton quand on le déplace, donc elle est dans sa fenêtre et non sur l'image. Elle sort avec **Statistiques** et avec **Mode de la souris**, c'est-à-dire les deux entrées qui referment le menu pendant que le curseur est loin du logo. Refermer le menu en recliquant le logo la produit aussi, mais le survol du logo la redessine dans la même image et personne ne la voit jamais.

**La cause.** La fenêtre du bouton est découpée sur ce que la page dessine, et cette découpe était demandée depuis `requestAnimationFrame`, c'est-à-dire **avant** que la page ait dessiné le nouvel état. Windows redessine la fenêtre à chaque découpe, et il la redessine avec son propre fond tant que la page n'a pas repeint par-dessus. Une image d'avance suffit donc à laisser un morceau de ce fond dans la découpe, et il y reste jusqu'au prochain coup de pinceau, qui ne vient jamais si rien ne bouge.

**Corrigé en appliquant la règle qui existait déjà.** Le survol du logo était le seul endroit qui suivait le dessin image par image jusqu'à ce qu'il ne bouge plus, et c'est pour cette raison qu'il n'a jamais montré le défaut. Ce suivi devient la seule façon de retailler la fenêtre : chaque changement d'état le lance, et il s'arrête de lui-même dès que deux images de suite dessinent la même forme. Une découpe est donc toujours posée sur une image que la page a réellement dessinée.

**Et une découpe identique n'est plus posée du tout.** Elle n'était pas gratuite : le système redessine la fenêtre à chaque fois, et la page en demandait une par seconde toute la session pour la barre des mesures, presque toujours de la forme que la fenêtre portait déjà.

**Ça n'a pas suffi, et la deuxième moitié est ailleurs.** La forme appartient à la fenêtre, le dessin appartient à la vue web portée dedans, et pour le système ce sont deux fenêtres et non une. Redessiner la fenêtre extérieure toute seule laisse donc la dernière image de l'intérieure là où la nouvelle forme la laisse passer, c'est-à-dire un morceau de quelque chose qui n'est plus dessiné nulle part. Il y reste jusqu'à ce que la page bouge d'elle-même, et une page dont le menu vient de se refermer sous une main qui est ailleurs ne bouge plus. Chaque découpe redemande maintenant le dessin de la fenêtre **et de tout ce qu'elle porte**, sans faire effacer le fond au passage, puisque ce fond est précisément le blanc dont il s'agit.

**Et le journal sait le dire.** À chaque changement d'état, une ligne donne le nombre de morceaux découpés, jusqu'où ils vont, ce que le système tient réellement comme forme, et la taille de la fenêtre. C'est le seul défaut qu'une capture d'écran ne peut pas montrer : tout l'aspect du bouton est cette forme, donc une forme qui a dérivé du dessin et une page qui dessine autre chose se ressemblent exactement, vues du dehors.

## D47. L'ancienne voie des touches système est retirée, et l'affaire est écrite quelque part (2026-08-25, pendant M4)

**Ce qui est retiré.** La voie que ZyrDesk portait lui-même, gardée le temps de départager les deux ([D43](DECISIONS.md)), et tout ce qui n'existait que pour elle :

- `crates/zyr-ui/src/keys.rs` en entier, 837 lignes ;
- dans `picture.rs`, le délai de grâce et le premier plan gardé en mémoire, qui n'avaient qu'un lecteur : le crochet, qui ne pouvait pas poser la question au système depuis l'endroit d'où il répondait ;
- le rattrapage des modificateurs restés en l'air, qui ne servait que là où ce programme avalait les touches et les repostait ; il n'avale plus rien ;
- le réglage `system_keys_in_the_engine` et sa plomberie, du fichier de réglages du service jusqu'à la ligne de commande du moteur, en passant par le tube et le drapeau `--system-keys-in-zyrdesk`.

Le mode `zyrdesk` est demandé au moteur à chaque session, sans interrupteur. Un interrupteur n'aurait de sens que si les deux réponses étaient défendables ; l'autre a été retirée parce qu'elle ne **pouvait** pas marcher, pas parce qu'on lui préférait celle-ci.

**Ce qui reste, et pourquoi.** Le suivi du premier plan reste, mais il ne décide plus de rien : il n'écrit qu'une ligne de journal nommant le programme qui vient de prendre le premier plan. Une session qui se tait est presque toujours une session devant laquelle quelque chose est passé, et c'est la seule ligne du produit qui dise laquelle.

**Deux trous trouvés en faisant le ménage.** Le correctif moteur qui porte toute cette affaire n'était **inscrit nulle part** : le manifeste des patchs, qui est censé être la source de vérité sur l'écart entre nos moteurs et les leurs, l'ignorait, alors qu'il est épinglé et compilé depuis le 24 août. Il s'appelle désormais P-M10 et il y est décrit en entier. Le compte des patchs de Moonlight était resté à sept alors qu'il en portait neuf, plafond compris, et le dépassement est motivé plutôt que constaté.

**Et l'affaire est racontée en un seul endroit.** [CLAVIER.md](CLAVIER.md) dit le symptôme, la règle de Windows qui commande tout, ce que fait le produit, les trois pièges qui font perdre une semaine, les quatre pistes déjà essayées qui ne peuvent pas marcher, où le code vit, et quoi lire dans les journaux si ça revient. Quinze allers-retours entre deux machines, c'est le prix d'une chose qui n'était écrite nulle part ; elle l'est maintenant.

## D48. Un écran qui appartient à quelqu'un n'est pas à nous (2026-08-25, pendant M4)

> Retirée le jour même par [D50](#d50-zyrdesk-répond-de-lécran-de-lhôte-quand-le-moteur-ny-arrive-pas-2026-08-25-pendant-m4), et sur deux points, pas un.
>
> **La conclusion était fausse.** Elle retirait au produit l'adaptation de la résolution de l'hôte à la session, qui est une des choses qui marchaient le mieux et une de celles que Victor voulait garder : « c'était très bien avant comme il adaptait la résolution et le scaling ». La demande n'a jamais été de ne plus toucher à l'écran, mais de le remettre à coup sûr en sortant. `dd_configuration_option` est revenu à ce qu'il était, et D50 s'occupe du retour.
>
> **Et le mécanisme décrit était mal lu.** Le paragraphe « ce que faisait ZyrDesk » affirme que le moteur rallume tous les écrans quand il échoue et se relance ainsi tout seul. Non : cette phrase est l'étiquette de la liste d'écrans qu'il imprime derrière, il ne rallume rien, et il note au contraire les écrans qu'il vient de voir pour ne plus réessayer tant qu'aucun n'est ajouté ni retiré. La boucle est donc bien réelle, mais elle se joue à deux : l'autre bureau à distance change les écrans, ce qui réveille le moteur, dont la remise change les écrans à son tour, ce qui réveille l'autre. Aucun des deux ne s'entretient seul. C'est pour ça que quitter ZyrDesk l'arrêtait net.
>
> Le dernier paragraphe tombe avec le reste : la taille de chaque écran, ajoutée à la lecture de la liste du moteur pour préparer ce qu'il annonçait, ne servait à rien d'autre et a été retirée avec lui.

**La demande, et la comparaison qui la fonde.** « Quand je quitte la session, l'écran de l'hôte doit se remettre nickel comme avant d'en prendre le contrôle. Parsec y arrive. » Il y arrive parce qu'il ne touche jamais à l'écran de l'ordinateur qu'il montre : il le filme tel quel et met l'image à l'échelle de son côté. Rien à remettre, donc rien qui puisse rater.

**Ce que faisait ZyrDesk, et pourquoi ça finit mal.** Sur une machine sans écran virtuel, nous demandions au moteur hôte de mettre l'écran physique à la taille de la session, et de le remettre après. Remettre est une chose qui peut rater, et elle rate précisément quand quelque chose d'autre a bougé les écrans entre temps : un deuxième bureau à distance, un moniteur qui se réveille, un câble. Ce qui suit est pire que ce qu'on évitait. Le code du moteur, lu ligne à ligne : il échoue à revenir à ce qu'il avait trouvé, **il rallume alors tous les écrans qu'il voit**, ce qui est en soi un changement d'écrans, ce qui est exactement la condition qui le fait réessayer. La boucle s'entretient toute seule et ne s'arrête jamais. Un relevé l'a montrée sur vingt secondes, entre la fin d'une session et l'arrêt du service, la personne entendant sa tour cliquer à travers ses moniteurs.

**Corrigé en ne touchant plus rien.** Une seule question décide, et ce n'est pas celle de la session : cet ordinateur a-t-il un écran à lui à donner ? Un écran que ZyrDesk a fait pousser existe pour prendre la forme qu'une session demande, et les vrais sont éteints le temps de la session puis rendus. Un ordinateur qui n'en a pas n'a que des écrans réels, et un écran réel appartient à qui est assis devant. Sur celui-là, `dd_configuration_option = disabled` et rien d'autre : pas « touché avec précaution », pas « touché puis remis », **pas touché**. Un écran auquel on n'a jamais touché revient en n'étant jamais parti.

**Ce que ça coûte, et ce qui reste à faire.** L'image arrive dans la forme de l'ordinateur d'en face et non dans la nôtre, donc une session qui demande une autre forme reçoit des bandes noires gravées à la source. Le remède n'est pas de déplacer les meubles d'en face : c'est de demander l'image dans **sa** forme à lui. Le moteur hôte ne publie sa résolution nulle part, donc elle doit voyager par le canal entre les deux services, et le lecteur de zyr-screen sait déjà la lire dans la liste d'écrans du moteur. En attendant, choisir une taille de la bonne forme dans le menu de la session suffit à supprimer les bandes.

## D49. L'écran virtuel se pose à chaque démarrage du service, pas seulement à l'inscription (2026-08-25, pendant M4)

**Le constat.** Une machine du banc d'essai n'a pas d'écran virtuel, et son journal le dit à chaque démarrage depuis des semaines : `no virtual screen among them`. Les fichiers du pilote sont pourtant bien là, le chemin se résout, et le service tourne avec les droits qu'il faut.

**La cause, et c'est une leçon déjà apprise ailleurs.** La pose était demandée **à l'inscription du service et nulle part ailleurs**. Un ordinateur dont le service a été inscrit avant que ce code existe, ou dont la pose a échoué une fois, n'a plus jamais d'écran virtuel : rien ne réessaie et rien ne le dit. Les règles de pare-feu, deux lignes plus haut dans le même fichier, portent depuis longtemps le commentaire qui explique exactement ce défaut et le corrige pour elles seules : elles sont posées à chaque démarrage, précisément pour qu'une machine inscrite trop tôt finisse par les recevoir. Le droit de démarrer le service pour la personne connectée aussi. L'écran virtuel, non.

**Corrigé en appliquant la même règle une troisième fois.** La pose est demandée au démarrage du service en plus de l'inscription. Les deux moments conviennent pour les deux mêmes raisons : poser un pilote demande des droits d'administrateur, que le service a, et demande que personne ne regarde de session, ce qui est vrai d'un service qui n'a pas encore démarré son moteur.

**Avec une condition, et elle n'est pas décorative.** La présence est demandée d'abord, et toute la pose en dépend. Poser un pilote sur un appareil qui le porte déjà fait réinstaller ce pilote par Windows, ce qui retire l'écran et le rend : fait à chaque démarrage, ce serait un ordinateur qui claque ses moniteurs chaque fois qu'on l'allume, c'est-à-dire précisément le défaut dont [D50](#d50-zyrdesk-répond-de-lécran-de-lhôte-quand-le-moteur-ny-arrive-pas-2026-08-25-pendant-m4) s'occupe par ailleurs. Quand la question ne peut pas être répondue, rien n'est posé et le journal dit pourquoi : une pose « au cas où » est la seule façon de tomber dans ce piège.

**Ce que ça change pour une machine qui en manquait.** Au prochain démarrage du service, l'écran virtuel arrive, le moteur le voit dans sa liste, la note qui le nomme est écrite, le moteur redémarre en le visant, et les sessions cessent d'agrandir l'écran de la personne assise devant. Le journal raconte chacune de ces étapes.

## D50. ZyrDesk répond de l'écran de l'hôte quand le moteur n'y arrive pas (2026-08-25, pendant M4)

**Ce qui est gardé, et pourquoi il fallait le dire.** L'hôte met son écran à la taille de la session et le remet à la fin, l'agrandissement suivant avec. C'est ce qui fait qu'une session ne montre pas un petit bureau agrandi après coup mais un vrai bureau dessiné à la bonne taille. [D48](#d48-un-écran-qui-appartient-à-quelquun-nest-pas-à-nous-2026-08-25-pendant-m4) avait retiré ça pour éviter un retour raté. C'était jeter la fonctionnalité pour éviter son seul défaut, et sur ce point Victor a été net : « c'était très bien avant comme il adaptait la résolution et le scaling ». Elle revient entière.

**Le vrai défaut, en une phrase.** Le moteur est le seul à savoir dans quel état il a trouvé les écrans, donc le seul à pouvoir les y remettre. Quand il n'y arrive pas, personne dans le produit ne le sait, personne ne le dit, et personne ne fait rien. La personne assise devant l'hôte se retrouve avec un écran qui n'est pas le sien et une tour qui claque ses moniteurs, sans une ligne nulle part pour expliquer pourquoi.

**Le moteur le dit pourtant, et une seule fois.** Il écrit dans son journal qu'il n'a pas pu remettre la configuration d'écrans, puis il se tait et réessaie à ses conditions à lui : uniquement quand un écran est ajouté ou retiré. Ce déclencheur est exactement ce que fait l'autre programme qui lui dispute les écrans, alors les deux se défont mutuellement toute la soirée. Le service lit désormais cette phrase-là dans le journal du moteur, à partir de l'endroit où ce moteur-ci a commencé à écrire, deux secondes sur deux secondes, sans jamais relire ce qui est derrière.

**Ce qu'il en fait : redémarrer le moteur.** Ce n'est pas un tour joué au moteur, c'est lui rendre ses propres occasions. Partir et revenir sont les deux moments où il remet les écrans de lui-même : une fois en sortant, sans rien pour le gêner, puis à nouveau en entrant, et cette fois-là aussi longtemps qu'il faut. Trois tentatives de plus là où il n'y en avait aucune. Et l'essai sans fin qui prenait les moniteurs en otage s'arrête à la seconde où il s'en va, ce qui est très exactement ce que Victor observait en quittant ZyrDesk à la main.

**Et s'il le redit sans qu'aucune session ne soit passée entre-temps ?** Alors le redémarrage a déjà été essayé et n'a rien donné : quelque chose d'autre tient les écrans et compte les garder. Le moteur se voit demander d'arrêter d'essayer, une fois, par la seule porte prévue pour ça dans son interface locale. Les écrans restent où ils sont, ce qui est moins bien qu'un écran remis et infiniment mieux qu'un écran qui n'arrête jamais de bouger. Le journal le dit dans ces termes-là.

**Jamais pendant une session.** Les deux réponses couperaient la session en cours, l'une en emportant le moteur, l'autre en lui faisant oublier ce qu'il doit remettre. Et aucune des deux n'aurait de sens : une session en cours a rebougé ces écrans et le moteur les remettra en la quittant. Une plainte entendue pendant qu'on sert quelqu'un est donc oubliée, pas mise de côté. Ça compte plus qu'il n'y paraît : quelqu'un qui trouve son écran de travers se reconnecte dans la seconde, et ce serait précisément lui qu'on couperait.

**Ce qui empêche le service de tourner en rond.** Chacune des deux réponses est donnée une fois par vie de moteur, et le redémarrage n'est offert qu'à un moteur qui a servi quelqu'un depuis son démarrage. Le moteur qui vient d'être redémarré n'a donc jamais le droit de se redémarrer lui-même, et la porte se rouvre à la session suivante. C'est la porte d'entrée du tunnel qui répond à ces deux questions-là, parce que c'est elle qui voit passer les sessions et qu'elle naît et meurt avec le moteur.

**Ce que ça ne fait pas.** ZyrDesk ne lit ni ne pose lui-même les modes d'écran de Windows. Le moteur le fait déjà, il le fait bien, et un service qui s'y mettrait aussi serait un troisième programme dans une bagarre qui en compte déjà deux de trop.

## D51. Un moteur emporté par sa session ne se remplace pas dans la seconde (2026-08-26, pendant M4)

**Le relevé, et il est sans ambiguïté.** Éteindre l'hôte depuis la session, puis le rallumer : l'écran reste dans la taille de la session. Le journal du service dit ceci, en cinq secondes : `engine stopped (code 1073807364) after 1089 s, restarting in 0 s`, puis un moteur démarré, puis le même code, puis un autre moteur. Trois moteurs pendant que la machine s'en allait.

**Ce que vaut ce nombre.** `1073807364` est `DBG_TERMINATE_PROCESS` : ce que Windows laisse sur un programme qu'il a emporté lui-même avec la session où il vivait. Trois choses font ça et rien dans le code ne les distingue : une déconnexion, un changement d'utilisateur, une extinction. Ce n'est ni une panne ni une chute, et le service le lisait comme une chute.

**Pourquoi ça coûte un écran.** Ce que les écrans de l'hôte étaient avant la session est écrit par le moteur et **nulle part ailleurs**. Le premier moteur, emporté sans avoir eu le temps de remettre quoi que ce soit, laisse ce papier intact : au prochain démarrage de la machine, un moteur le lit et remet l'écran, c'est le chemin de secours prévu et il marche. Un moteur démarré dans une machine déjà à moitié dehors, lui, dépense ce papier sur un ordinateur qui n'aura bientôt plus d'écrans du tout. Le lendemain il n'y a plus rien à remettre, plus personne pour se plaindre, et un journal muet.

**Corrigé en attendant au lieu de fournir.** Un moteur emporté par sa session n'est plus jamais remplacé sur-le-champ : la machine est laissée tranquille dix secondes. Sur une extinction, elle s'en va pendant cette attente et rien de nous ne redémarre. Sur un changement d'utilisateur, quelqu'un attend dix secondes un ordinateur que personne ne demande encore. Et l'attente double à chaque fois que ça se reproduit d'affilée, parce qu'une machine qui s'éteint emporte aussi tous les moteurs démarrés derrière le premier : dix, vingt, quarante. Un moteur qui tient sa vie remet le compteur à zéro.

**Le compte des pannes ne bouge pas.** Être emporté par sa session n'est pas une faute du moteur, et le lui compter finirait par faire renoncer une machine sur laquelle on change souvent d'utilisateur.

**Ce que 1115 était vraiment.** Le service croyait reconnaître une extinction à `ERROR_SHUTDOWN_IN_PROGRESS`. C'est le code que le moteur renvoie depuis **sa propre icône de barre des tâches**, dont « quitter » veut dire quitter. Nous démarrons le moteur sans icône du tout : aucun ordinateur ZyrDesk n'a jamais renvoyé ce code, et cette branche n'a jamais servi une seule fois. Elle reste, parce que si le moteur le renvoie un jour, le laisser tranquille reste la bonne réponse.

**Et le journal dit enfin ce qu'il voit.** Deux lignes changent. La fin d'un moteur est racontée en mots plutôt qu'en numéro, parce que `1073807364` se lit comme un incident et n'en est pas un. Et la liste des écrans que le moteur voit, écrite à chacun de ses démarrages, porte maintenant leur taille : `U28G2G6B (…, on at 3840x2160)`. « Est-ce que l'écran de l'hôte est bien revenu » est la question qu'on pose le plus souvent à ce produit, et jusqu'ici elle ne se répondait qu'en allant se planter devant la machine. La taille avait été lue puis retirée le matin même avec [D48](#d48-un-écran-qui-appartient-à-quelquun-nest-pas-à-nous-2026-08-25-pendant-m4), faute de lecteur ; le lecteur, c'était le journal.

## D52. L'écran de l'hôte est remis tout de suite, pas trois secondes plus tard (2026-08-26, pendant M4)

**La question de Victor, et elle vaut mieux que la réponse qu'elle avait.** « Quand j'éteins le PC il renvoie le bon écran, ou alors au redémarrage je vais toujours avoir du 1920x1200 et c'est ZyrDesk qui remettra le 4K en démarrant ? Parce que c'est la première que je veux, comme Parsec. » [D51](#d51-un-moteur-emporté-par-sa-session-ne-se-remplace-pas-dans-la-seconde-2026-08-26-pendant-m4) ne donnait que la seconde : l'écran revenait, mais après le démarrage de Windows, après l'écran de connexion, après le service et après le moteur. C'est un filet, pas une réponse.

**Ce qui manquait tient dans un nombre, et il n'était même pas de nous.** Le moteur attend avant de remettre l'écran, et son délai par défaut est de **trois secondes**. Nous ne l'avions jamais écrit dans sa configuration, donc nous prenions le sien. Ce délai existe pour épargner deux changements d'écran à quelqu'un qui se déconnecte et revient aussitôt. Il coûte infiniment plus qu'il ne rapporte ici.

**Le relevé le dit à la seconde près.** `23:46:29 session ended`, puis `23:46:30 engine stopped`. Une seconde entre la fin de la session et Windows emportant le moteur. La remise en place était prévue à trois. Elle n'a jamais eu lieu.

**Et ce n'est pas un cas tordu, c'est le cas ordinaire.** Éteindre l'ordinateur d'en face depuis la session est une façon normale de finir. La session se termine alors **parce que** cet ordinateur s'en va déjà : il ne reste pas trois secondes, il n'en reste pas une.

**Corrigé en ne faisant plus attendre personne.** `dd_config_revert_delay = 0`. La remise en place se fait sur place, dans le fil qui vient de voir la session finir, au lieu d'être mise dans une file pour plus tard. L'écran est rentré avant que la machine ait fini de partir, Windows note cette taille comme la sienne, et l'ordinateur redémarre en 4K dès l'écran de connexion. C'est la première option, celle qui était demandée.

**Ce que ça coûte, et c'est assumé.** Quelqu'un qui quitte sa session et se reconnecte dans la seconde voit l'écran d'en face changer deux fois au lieu de zéro. Le délai de trois secondes achetait exactement ça, et il l'achetait au prix d'un écran qui ne revient pas quand la machine s'éteint. L'autre produit de référence remet aussi tout de suite.

**Les deux moitiés vont ensemble.** D51 empêche de dépenser le papier qui dit ce qu'était l'écran ; celle-ci fait que, la plupart du temps, ce papier n'a plus à servir du tout. Le filet reste, et c'est très bien : une extinction plus brutale que d'habitude retombe dessus au lieu de tomber par terre.

## D53. L'écran d'ouverture attend l'image, pas le service (2026-08-26, pendant M4)

**Le symptôme, et il n'arrivait qu'une fois sur quelques-unes.** « Des fois quand je me connecte, au lieu du bel écran de chargement, il reste sur l'accueil, il met un grand rectangle vert, et ensuite l'image arrive. » Le rectangle vert est la carte d'une session en cours, celle de l'accueil. Elle était juste : la session était bien en cours. Ce qui était faux, c'est que l'écran d'ouverture était déjà parti.

**Ce que couvre cet écran.** Les quelques secondes entre le moment où quelqu'un demande une session et le moment où il y a quelque chose à regarder. Il partait au moment où le service prenait la session, ce qui n'est pas le même moment : le service tient la session dès que le lecteur tourne, et l'image arrive plusieurs secondes plus tard.

**Pourquoi ça ne se voyait presque jamais.** Le chemin ordinaire passe par une attente que personne n'avait mise là pour ça : après avoir démarré le lecteur, l'ouverture guette six secondes pour voir si l'ordinateur d'en face le renvoie tout de suite, ce qui est le signe qu'il ne nous reconnaît plus. Ces six secondes couvraient l'écart, par accident. Quand les deux ordinateurs viennent de se présenter à nouveau, cette guette est sautée, tout à fait exprès : se faire renvoyer juste après une présentation est une autre panne, et regarder deux fois n'y changerait rien. L'écart réapparaissait alors tout nu, quatre secondes d'accueil avec une carte verte et pas d'image.

**Un relevé, deux ouvertures.** Ordinaire : lecteur démarré à 19:47:14, image posée à 19:47:17, écran d'ouverture retiré à 19:47:20. Après ré-appairage : lecteur démarré à 19:51:57, écran d'ouverture retiré à 19:51:57, image posée à 19:52:01.

**Corrigé en attendant la bonne chose.** L'écran d'ouverture se retire quand l'image est posée dans la fenêtre, et pas avant. C'est déjà ce que le produit sait faire et ce qu'il fait déjà sur un fil à part, pour poser l'image à la milliseconde où le moteur ouvre sa fenêtre ; il suffisait de demander la réponse à cette attente-là au lieu d'en inventer une autre. Là où c'était déjà juste, ça ne coûte rien : le temps que le service tienne une session ordinaire, l'image est dans la fenêtre depuis plusieurs secondes.

**Et si l'image ne vient jamais**, ce que le produit laisse vingt secondes au moteur pour faire, l'écran d'ouverture se retire quand même et le journal le dit. Une fenêtre qui reste couverte pour toujours serait pire que la panne qu'elle cache.

## D54. En mode fenêtre, une session s'ouvre agrandie (2026-08-26, pendant M4)

**Demandé, et la raison tient debout toute seule.** Une session montre le bureau d'un autre ordinateur, dessiné là-bas à la taille demandée d'ici. Une fenêtre plus petite qu'elle ne pourrait l'être, c'est cette image-là rapetissée une deuxième fois à l'arrivée, pour rien. Personne n'ouvre un bureau à distance en comptant le regarder dans un coin.

**Ce qui se passait.** La fenêtre gardait la taille où elle avait été laissée, ce qui est très bien pour l'accueil et n'a aucun sens pour une session. Elle s'agrandit maintenant au moment où la session est demandée, donc avant l'écran de chargement : la même surface est lue pendant l'ouverture et occupée par l'image ensuite, sans fenêtre qui grandit sous les yeux.

**Agrandie et non plein écran.** La barre de titre reste, la barre des tâches reste, et le coin de la fenêtre reste attrapable pour qui veut autre chose. Le plein écran est un choix à part, qui se règle, se retient d'une session à l'autre et ne passe par rien de tout ceci : une session qui s'ouvre en plein écran s'ouvre exactement comme avant.

**Seulement à l'aller.** La fin d'une session rend l'écran mais ne touche pas à la taille de la fenêtre. Rapetisser la fenêtre de quelqu'un après une heure passée dedans serait un geste que personne n'a demandé.

## D55. Celui qui appelle se présente (2026-08-26, pendant M4)

**Le relevé, sur un troisième ordinateur.** Un PC au travail, joint depuis la maison par un tunnel WireGuard. La découverte marche : `PC-SAV at 192.168.2.5 answered a call on the local network`, et son empreinte entre dans la liste de ceux qui peuvent venir. La session, elle, est refusée à tous les coups : `no way to 192.168.2.5:47000 … Détail : read error: connection lost`.

**Ce que ce message dit vraiment.** La connexion s'est faite. Le code ne se serait pas plaint de ça sinon, il aurait dit « ne répond pas sur le port 47000 ». Elle a été établie, puis coupée par l'ordinateur d'en face au premier échange réel, qui est exactement le moment où il juge le certificat de celui qui arrive. Autrement dit : ce n'est ni le pare-feu, ni le tunnel, ni la route. C'est un refus, et un refus veut dire une seule chose ici, que cet ordinateur-là ne connaissait pas celui-ci.

**Pourquoi il ne le connaissait pas.** La découverte tenait en deux mots. Une machine crie « qui est là ? » et les autres répondent « moi, voici où je suis ». Le cri ne disait rien de celui qui criait. Donc celle qui appelle apprend, celle qui est appelée n'apprend rien. Sur un réseau ordinaire ça ne se voit jamais : les deux crient, les deux apprennent, en une seconde. Sur un tunnel privé entre deux machines, un seul bout a un voisinage à balayer, l'autre porte une adresse unique et n'a personne à appeler. Ce bout-là restait un inconnu pour toujours, et refusait chaque session comme telle.

**Corrigé en faisant dire son nom à celui qui appelle.** La question porte désormais ce que portait déjà la réponse : le port, l'empreinte et le nom. Celui qui est appelé écrit son appelant sur sa liste avant de lui répondre. La découverte fonctionne alors dans les deux sens, même quand un seul des deux peut tendre la main.

**Ce que ça ne change pas.** La règle de confiance est la même mot pour mot : qui dit où il est, sur un réseau que cet ordinateur tient pour sûr, est un voisin. Appeler et répondre sont la même déclaration ; il n'y en avait qu'une des deux d'écoutée. Et une question sans présentation, qui est ce que disaient les versions d'avant, reçoit toujours sa réponse et n'apprend toujours rien : un ordinateur mis à jour d'un seul côté doit continuer de trouver l'autre, sinon la correction couperait ce qu'elle prétend réparer.

## D56. Le menu de la session dit où l'on en est (2026-08-26, pendant M4)

**Trois demandes de Victor, et la même idée derrière les trois.** Un menu doit montrer l'état des choses, pas seulement offrir des gestes.

**La souris devient un interrupteur.** « Souris bureau ou jeu » annonçait ce que le clic ferait et jamais où l'on en était. Les deux modes ne se distinguent pas à l'oeil sur un bureau immobile, donc on cliquait pour voir, ce qui est la définition d'un réglage qu'on ne comprend pas. Les deux mots sont là maintenant, côte à côte, et celui qui est en place est allumé. Le mode vit dans le coeur, qui compte chaque bascule qu'il envoie, et il est redemandé à chaque ouverture du menu : le raccourci du produit bascule la souris sans passer par cette page.

**Ce que ça ne sait pas, et il faut le dire.** Le raccourci du moteur tapé directement dans l'image ne passe par nous nulle part. Le produit croirait alors une chose et le moteur en ferait une autre, jusqu'à la bascule suivante depuis le menu. C'était déjà vrai avant ; ce qui change est qu'un désaccord se verrait, au lieu de se deviner.

**Taille, débit et codec deviennent des curseurs.** Ce sont trois échelles : plus grand, plus rapide, et on en cherche le bon cran en regardant l'image bouger. Une liste qui s'ouvrait sur le côté demandait un clic pour l'ouvrir et un pour choisir, cachait ce qu'il y avait au-dessus et au-dessous de la valeur en place, et obligeait la fenêtre du bouton à être plus large que le menu pour loger ce qui s'en échappait par la gauche. Un curseur montre l'échelle entière et où l'on est dessus, d'un coup d'oeil.

**Les crans sont nommés et non calculés.** Le curseur va de zéro au nombre de valeurs moins une, et le mot correspondant est écrit au-dessus : les débits ne sont pas espacés régulièrement, et « Écran » n'est pas un nombre. Le mot suit le pouce pendant qu'on le pousse, et le choix ne part qu'une fois lâché : autrement, traverser toute la barre enverrait une demande par cran au service, et la dernière écrite ne serait pas la dernière voulue.

**Et la fenêtre du bouton s'en trouve simplifiée.** Elle était mesurée sur l'union du menu et des trois listes, ouvertes ou non, parce que celles-ci sortaient du flux et débordaient par la gauche. Il n'y a plus rien qui déborde : elle est mesurée sur le menu, comme elle aurait toujours dû l'être.

## D57. Le bouton flottant n'a plus à suivre le premier plan (2026-08-26, pendant M4)

**Le relevé.** Session sur le deuxième écran, quelqu'un travaille sur le premier : le bouton flottant disparaît entièrement, et revient à l'instant où l'on redonne le premier plan à ZyrDesk. Rien ne le cachait pourtant, la fenêtre de la session était entièrement visible.

**Ce qui le faisait.** Le bouton était dessiné au-dessus de toutes les fenêtres de la machine. À cette hauteur-là il n'avait pas le choix : laissé en place, il aurait flotté dans un coin par-dessus le travail de quelqu'un d'autre. Il était donc caché dès que le premier plan partait ailleurs.

**Et cette hauteur n'avait plus lieu d'être.** Elle datait du temps où l'image était une fenêtre du moteur, posée à côté de la nôtre : être au-dessus de tout était le seul moyen de se poser dessus. L'image est portée à l'intérieur de notre propre fenêtre depuis [D21](#d21-limage-du-bureau-distant-saffiche-dans-la-fenêtre-de-zyrdesk-2026-08-19-pendant-m4), et la raison est partie avec. La hauteur, elle, est restée, et le fait de se cacher avec.

**Corrigé en laissant le système faire son travail.** Le bouton appartient à la fenêtre de ZyrDesk, et le système sait déjà quoi faire d'une fenêtre qui appartient à une autre : il la tient au-dessus de celle-là, la descend avec elle, et laisse n'importe quoi d'autre les recouvrir toutes les deux. Il n'y a plus une seule ligne de code pour dire quand le bouton se montre : deux questions restent, s'il est prêt et s'il a été masqué à la main, et le reste appartient à Windows.

## D58. Quatre reprises sur le menu de la session (2026-08-26, pendant M4)

**Les lignes reprennent toute la largeur.** Elles étaient rentrées vers la droite d'un chevron plus une gouttière, pour garder une colonne au sous-menu qui s'ouvrait sur le côté. Ce sous-menu est parti avec [D56](#d56-le-menu-de-la-session-dit-où-lon-en-est-2026-08-26-pendant-m4) et le retrait est resté : les lignes commençaient plus à droite que les chiffres du haut et que les traits de séparation, et le menu se lisait de travers.

**Le curseur de la taille va du plus petit au plus grand.** Il suivait l'ordre dans lequel le produit offre ses tailles, qui n'est pas celui-là. Sur une barre, pousser vers la droite veut dire demander plus ; l'inverse se lit comme une panne.

**Un clic sur la session referme le menu.** C'est ce que fait tout menu ouvert depuis que les menus existent, et il fallait recliquer le logo. Le clavier suffit à le savoir, sans rien guetter et sans crochet posé sur la machine : cette fenêtre n'est jamais activée, mais cliquer dedans donne le clavier à sa page, et cliquer ailleurs le lui reprend. « Ailleurs » couvre l'image, une autre application et le bureau, c'est-à-dire tous les endroits où un menu resté ouvert n'a plus rien à faire.

**Et le liseré blanc sur la gauche du bouton.** La découpe de la fenêtre était arrondie au plus proche, donc parfois vers le dehors : elle réclamait alors une colonne de pixels que la page n'avait pas peinte, et le système la remplissait de son propre blanc avant que la vue web ait repeint. D'où un liseré qui n'apparaissait pas toujours, et beaucoup plus en déplaçant le bouton : à chaque pas la fenêtre bouge, le système recopie ce qu'il peut et efface au pinceau la bande découverte. La découpe arrondit maintenant vers l'intérieur, bords remontés et tailles rabotées. Un pixel peint en moins ne se voit pas ; un pixel blanc de trop, si.

## D59. Ctrl+Alt+Suppr voyage sur le canal du produit, pas par le clavier (2026-08-26, pendant M4)

**Ce que Victor a demandé.** Une entrée dans le menu de la session pour envoyer Ctrl+Alt+Suppr à l'ordinateur d'en face.

**Pourquoi aucun moteur ne peut le faire.** Windows garde cette combinaison pour lui aux deux bouts d'une session. L'ordinateur qui regarde ne la voit jamais : son propre Windows la prend avant tout programme. Et l'ordinateur regardé ne peut pas la sentir arriver par le flux : la façon dont un moteur tape des touches est exactement celle que Windows refuse pour celle-là. Il n'y a qu'une porte, `SendSAS`, et elle ne s'ouvre que pour un programme que le système tient pour sûr.

**Décision : elle passe par notre propre canal, et c'est le service d'en face qui presse.** Le menu demande, la demande traverse le tunnel sur le canal que ZyrDesk se réserve, le service de l'ordinateur hôte la reçoit et presse la combinaison sur sa propre machine. Aucun correctif de moteur, aucune touche envoyée nulle part.

**Dans le processus du service lui-même, et c'est la correction d'un premier essai raté.** Windows dit précisément qui a le droit de passer cette porte : un programme **qui tourne comme service**, ou un programme portant un manifeste `uiAccess`, signé, et installé sous Program Files ou System32. La première version confiait la frappe à un aller simple lancé dans la session qui tient l'écran, comme pour taper le moteur sur l'épaule : un processus qui tourne bien sous le compte système, mais qui n'est ni un service ni un programme à manifeste, donc aucun des deux. Tout remontait « fait », parce que `SendSAS` ne renvoie rien et ne peut pas refuser, et rien n'apparaissait à l'écran. C'est donc le service qui presse, dans son propre processus.

**Un service vit en session 0, qui n'a pas d'écran, et la séquence part sur celle qui en a un.** C'est toute la raison pour laquelle la stratégie de Windows propose « les services » comme réponse : un service qui ne pourrait réveiller que sa propre session ne réveillerait personne.

**Et la stratégie qui l'autorise est posée à chaque démarrage du service.** Windows n'ouvre cette porte que si une valeur du registre le dit, et elle n'y est pas par défaut. Elle était écrite seulement à l'enregistrement du service, ce qui est la quatrième fois que ce produit apprend la même leçon : une machine dont le service a été enregistré avant que ce code existe ne l'aurait jamais reçue, et rien n'aurait réessayé ni même dit quoi que ce soit. Les règles de pare-feu, le droit de démarrer le service et l'écran virtuel sont posés à chaque démarrage pour exactement cette raison. Elle est retirée quand le service est désinstallé : ce produit ne laisse pas derrière lui une machine réglée autrement qu'il ne l'a trouvée.

**Ce que le produit ne peut pas savoir, et ce qu'il écrit à la place.** `SendSAS` ne répond rien du tout : ni succès ni refus. Une frappe qui ne fait rien et une frappe que Windows n'a jamais autorisée se lisent donc exactement pareil. Le journal du service écrit donc, au moment de presser, ce qui décide vraiment de l'issue : la valeur de la stratégie réellement en place, la session dans laquelle tourne le service, et celle qui tient l'écran.

## D60. Le son d'une session se coupe ici, dans le mélangeur de Windows (2026-08-26, pendant M4)

**Ce que Victor a demandé.** Un « son on off » dans le menu de la session.

**Ici et pas là-bas.** L'ordinateur d'en face continue de jouer ce qu'il joue ; celui qui demande le silence ne demande pas le silence d'une pièce où il n'est pas, il demande celui de la sienne. C'est donc le son de cette machine-ci qui se coupe.

**Décision : le lecteur a une tranche dans le mélangeur de Windows comme n'importe quel programme, et c'est celle-là qu'on baisse.** Rien d'autre de ce qui joue sur cet ordinateur n'est touché : la musique déjà en cours continue. Aucun correctif de moteur, aucun réglage caché, et le résultat est visible dans le mélangeur de Windows comme pour tout autre programme.

**L'état se relit, il ne se retient pas.** Contrairement au mode de la souris, à côté dans le menu, qui vit dans le moteur et ne se laisse pas interroger. Le muet, lui, vit dans le mélangeur, que tout le monde peut ouvrir et qui répond volontiers. Un interrupteur qui montre ce qu'il croit plutôt que ce qui est est un interrupteur dont on ne se sert pas deux fois.

**Une brique à part, comme l'écran virtuel.** `zyr-sound` connaît le son de Windows et rien de ZyrDesk, comme `zyr-screen` connaît les pilotes et rien de ZyrDesk. Elle prend un numéro de programme, ou rien du tout, et répond si c'est coupé. Ce qui mérite d'être coupé, et quand, se décide ailleurs.

**Et elle s'appuie sur le paquet `windows` et non `windows-sys`.** Toute la famille audio de Windows est en COM, et `windows-sys` ne porte aucune interface COM : il ne connaît que des fonctions, des structures et des constantes. Les écrire à la main reviendrait à recopier des tables de fonctions que rien ne vérifie. Le paquet `windows` est du même éditeur, il était déjà dans le verrou du dépôt, et le compilateur y contrôle chaque appel. C'est la seule brique du produit qui s'en sert, et c'est justement pour cela qu'elle est à part.

## D61. Les enceintes de l'hôte se taisent sans la carte son de personne (2026-08-26, pendant M4)

> Révisée par [D64](#d64-couper-le-son-den-face-se-décide-du-côté-qui-regarde-2026-08-27-pendant-m4) : le mécanisme est le bon et ne bouge pas, mais le réglage était du mauvais côté. Il appartenait à l'ordinateur regardé ; il appartient maintenant à celui qui regarde, et voyage avec la session.

**Ce que Victor a demandé, et la contrainte qu'il a posée ensuite.** « De base le son de l'hôte reste actif sur le pc physique, faudrait une option pour choisir si on veut que ça coupe le son physiquement pour que le son passe que par le stream. » Puis : « je ne veux absolument pas dépendre de steam, tu te débrouilles comme tu veux mais je ne veux dépendre de personne. »

**La réponse habituelle est une carte son de quelqu'un d'autre.** Les moteurs, le nôtre compris, font ça en installant une deuxième carte son à laquelle aucun câble ne mène, puis en y basculant la sortie de l'ordinateur le temps de la session. Celle qu'ils installent est celle de Steam. C'est exactement la dépendance refusée, et il n'y en a pas d'autre à installer sans acheter un certificat et faire signer un pilote.

**Ce qui rend une autre réponse possible.** Ce que le moteur hôte enregistre n'est pas ce qui sort des enceintes : c'est le mélange que Windows remet à la carte son, recopié avant que la carte applique son propre volume et son propre muet. Couper le muet de la carte vide donc la pièce et ne touche pas d'un cheveu ce qui part dans la session. C'est documenté par Microsoft et c'est ce que constate tout le monde en coupant ses enceintes pendant un enregistrement.

**Décision : le service coupe le muet de la vraie carte son, et rien n'est installé.** Un réglage dans les paramètres, éteint tant que personne ne l'a demandé : un ordinateur qui se tait tout seul dès qu'on le joint est un ordinateur que celui qui est devant appellerait cassé.

**Depuis la session qui tient l'écran, comme Ctrl+Alt+Suppr.** Quelle carte le bureau utilise dépend de qui a ouvert sa session. Posée depuis la session du service, la question nomme une carte que personne n'écoute, et la pièce continuerait de jouer. C'est donc le même mécanisme d'aller simple dans la session de l'écran, pour la troisième fois.

**Ce qui est dû n'est pas ce qui a été demandé.** Des enceintes que la personne avait déjà coupées avant la session sont laissées telles quelles, et rien ne leur est rendu à la fin : ce serait défaire un geste que ce produit n'a pas fait. Ce qui est dû survit au service dans un petit fichier, parce que Windows se souvient d'une carte coupée à travers un redémarrage : une machine éteinte au milieu d'une session resterait silencieuse pour toujours sans rien nulle part pour dire pourquoi. Le fichier est lu au démarrage du service, et le son est rendu au premier tour de garde, en réessayant tant que personne n'a ouvert de session sur l'écran.

**Et ce réglage-là ne redémarre pas le moteur.** Les deux autres réglages d'hôte oui, parce que le moteur ne les apprend qu'au démarrage, et une session en cours vers cette machine tombe avec. Celui-ci est l'affaire du service et du mélangeur de la machine : l'activer en pleine session ne coupe pas la session pour laquelle on vient de l'activer.

**Au passage, une dépendance à Steam qui était active par omission.** ZyrDesk n'écrivait aucune ligne de son dans la configuration du moteur, donc héritait de ses défauts : chercher les fichiers de la carte son de Steam sur la machine et l'installer si on les trouve, puis y faire passer le son de l'ordinateur à chaque session. Deux lignes ferment ça. La seconde ne pouvait pas rester vide : vide ne veut pas dire « aucune » pour le moteur, ça veut dire « celle de Steam ». Il lui faut un nom qu'aucune carte ne portera jamais, et il écrit alors une fois par session qu'il ne l'a pas trouvée, ce qui est exactement la réponse voulue, écrite dans son propre journal.

## D62. Fermer une session pendant qu'elle s'ouvre ne relance aucun appairage (2026-08-27, pendant M4)

**Le relevé.** Session ouverte, réglages changés et appliqués, image relancée, tout va bien. Trois secondes plus tard, la session est fermée depuis le menu. Et là : « l'ordinateur distant ne reconnaît plus celui-ci, nouvelle présentation », puis un écran de chargement, puis « l'ordinateur distant a refusé l'appairage ». Rien de tout cela n'avait été demandé.

**Ce qui le faisait.** L'ouverture d'une session ne se termine pas quand l'image apparaît. Ce que cet ordinateur retient d'un appairage n'est qu'une note qu'il s'est écrite à lui-même, et l'ordinateur d'en face peut l'avoir oubliée : il refuse alors la session en moins d'une seconde, dans un journal que personne ne lit. L'ouverture surveille donc le lecteur pendant six secondes après l'avoir démarré, et s'il s'arrête, elle en conclut qu'on ne nous reconnaît plus et représente les deux machines.

**Et fermer une session ressemble exactement à ça.** Fermer rend son bureau à l'ordinateur d'en face, cet ordinateur reprend le flux, et le moteur s'arrête de la seule façon qu'il connaisse : sur un échec. Vu depuis la surveillance, c'est mot pour mot un ordinateur qui ne nous reconnaît plus. D'où un appairage relancé par-dessus une session qu'on venait de quitter, refusé par le moteur d'en face à qui personne ne demandait de code.

**Décision : la surveillance pose la question à celle qui sait.** Le code de sortie du moteur ne distingue pas les deux cas et ne le pourra jamais. La seule chose qui les sépare est qu'une personne a cliqué, et la fenêtre est la seule à le savoir. L'ouverture reçoit donc une question à poser, « est-ce que cette session est toujours voulue », posée par petits pas plutôt qu'une fois à la fin : répondue non, la surveillance s'arrête là, sans conclusion et sans appairage.

**Ce que ça ne change pas.** Une machine qui a vraiment oublié cet ordinateur donne toujours lieu à une nouvelle présentation, et tout de suite. La question n'est posée que pendant ces six secondes-là et nulle part ailleurs.

## D63. La voie revient toujours, pas seulement quand tout s'est bien passé (2026-08-27, pendant M4)

**Le relevé, dans le même incident.** Une fois l'appairage refusé, la fenêtre affichait « Sessions ouvertes : 1 » sans aucune session, et le journal du service montrait une voie ouverte que rien n'a jamais refermée.

**Ce qui le faisait.** La voie était rendue à un seul endroit : à la fin de l'attente d'une session qui avait tourné. Toutes les autres sorties de l'ouverture la laissaient debout, et il y en a plusieurs : un moteur qui ne démarre pas, un appairage refusé, une surveillance qui conclut mal. Le service, lui, ferme une voie quand le processus qu'on lui a dit de surveiller s'en va, et on le lui dit à la toute dernière ligne de l'ouverture. Une voie abandonnée avant cette ligne était donc une voie que personne ne fermerait jamais.

**Décision : la voie est rendue par le fait même d'être lâchée.** Elle appartient à ce qui la tient, et ce qui la tient disparaît sur toutes les routes de sortie, pas seulement sur celle qui marche. Rendre une voie deux fois n'est pas une erreur, ce que le service vérifie déjà par un essai à lui, ce qui rend l'ajout sans danger à côté de tout ce qui pourrait déjà l'avoir dite.

## D64. Couper le son d'en face se décide du côté qui regarde (2026-08-27, pendant M4)

**Ce que Victor a dit en essayant [D61](#d61-les-enceintes-de-lhôte-se-taisent-sans-la-carte-son-de-personne-2026-08-26-pendant-m4).** « Faut évidemment que ça soit côté client que cette option fonctionne, si faut le faire sur l'hôte c'est de la merde. » Il a raison, et c'est une faute de conception et non un oubli.

**Pourquoi c'était le mauvais côté.** Le réglage était une préférence de l'ordinateur regardé : pour couper le son d'une machine dans une autre pièce, il fallait d'abord aller sur cette machine pousser un interrupteur. C'est exactement le geste que la prise en main à distance existe pour éviter. Et celui qui sait si la pièce doit se taire est celui qui vient d'en prendre le contrôle, pas celui qui y est resté.

**Décision : le choix vit avec la session, du côté de celui qui l'ouvre.** Il est rangé avec tout ce qui décrit une session ouverte depuis cet ordinateur, à côté de la taille, du débit, du codec et de la souris. Il part avec l'ouverture, sur le canal que ZyrDesk se réserve dans le tunnel, comme Ctrl+Alt+Suppr et comme le code d'appairage : ce n'est l'affaire d'aucun moteur.

**Ce que le mécanisme garde de D61.** Rien ne change de ce qui coupe réellement le son : le service d'en face coupe le muet de la vraie carte, depuis la session qui tient l'écran, et aucune carte son n'est installée. Ce que la capture emporte est le mélange remis à la carte, recopié avant que la carte applique son muet ; la pièce se tait, le flux garde son son.

**Ce qui est demandé n'est pas ce qui est promis.** La demande part dès que la voie tient, avant même que le moteur démarre, et un refus est écrit au journal sans jamais faire échouer la session : un ordinateur qui ne peut pas se taire, faute de session ouverte dessus ou parce que Windows n'en veut pas, a quand même une session parfaitement bonne à donner.

**Et le silence appartient à la voie, pas à la machine.** Ce que la session a demandé est oublié quand la dernière voie se ferme, de sorte qu'une session suivante qui ne demande rien n'hérite pas du silence de la précédente. Le son revient donc quand la session part, quelle que soit la façon dont elle est partie et quoi qu'il soit advenu de l'ordinateur qui avait demandé.

## D65. C'est le coeur qui écoute Windows changer de thème, pas la page (2026-08-27, pendant M4)

**Le relevé.** « Le light/dark ne suit pas le système, surtout quand je change sur Windows lui-même : ZyrDesk ne s'adapte pas tout seul alors que toutes mes autres applications le font. »

**Ce qui le faisait, et ce sont deux choses qui se tenaient.** Une page web demande d'ordinaire à son navigateur ce que le système préfère, et le navigateur suit. Ici le navigateur est une vue web posée dans notre fenêtre, et la boîte à outils fige la réponse de cette vue à une valeur fixe au moment où la fenêtre est construite : juste à la première image, gelée ensuite. Windows peut basculer, la page ne voit rien et l'événement qu'elle guette ne se déclenche jamais.

**Et le seul chemin qui rafraîchissait ça, nous l'avions bouché.** La boîte à outils remet la vue à jour quand elle voit Windows basculer, sauf si un thème a été imposé à la fenêtre. Or ce programme imposait un thème à chaque démarrage, précisément pour que la barre de titre s'accorde à la page : la barre de titre appartient au système et la page ne peut pas l'atteindre. Les deux bouts se battaient donc, et accorder le cadre coûtait le suivi.

**Décision : Windows est interrogé directement, et surveillé.** Le coeur lit la même valeur que la boîte à outils, au même endroit, et ne la sonde pas : Windows lève la main quand elle change, et chaque fenêtre est prévenue. La page ne garde plus aucune opinion sur ce que veut le système ; elle ne se sert de sa propre réponse figée que pour la toute première image, où elle est encore juste, en attendant la réponse du coeur quelques millisecondes plus tard.

**Et la fenêtre n'est forcée que si quelqu'un a choisi.** « Suivre le système » est transmis comme une absence de choix et non comme la couleur à laquelle il revient sur l'instant. Les deux se ressemblent une seconde et sont contraires ensuite : une fenêtre à qui l'on ne dit rien suit Windows d'elle-même, cadre compris, tandis qu'une fenêtre à qui l'on dit « clair » y reste pour toujours et, pire, fait taire les avis de bascule.

**Ce que ça coûte.** Un fil qui dort tout du long, réveillé par Windows lui-même. L'autre façon de faire est d'interroger le registre sur une minuterie, soit mille questions pour une réponse qui change deux fois par jour.

## D66. Quatre reprises sur le bouton flottant (2026-08-27, pendant M4)

**« Appliquer les changements » relançait l'image sans rien appliquer.** Et c'était une course, ce qui explique le « souvent » : lâcher un curseur envoie le choix au service, ce qui prend un aller-retour. La ligne « Appliquer » est déjà à l'écran depuis le choix d'avant, donc rien n'empêche de la cliquer pendant ce voyage. La relance relisait alors les réglages tels qu'ils étaient, et l'image revenait identique. Elle attend maintenant que les choix en vol soient écrits avant de demander quoi que ce soit.

**Et la même relance retombait en silence sur les valeurs d'usine.** La lecture des réglages répondait « ce que fait le produit par défaut » dès que le service ne répondait pas, ce qui est le bon défaut pour une fenêtre qui s'ouvre et le mauvais pour une image qu'on rouvre : la personne demande une chose et en voit changer trois. La relance garde désormais ce que l'image montrait déjà.

**Le codec devient des boutons.** Ce n'est pas une échelle : quelques noms sans ordre entre eux, dont un « Automatique » qui n'est pas une valeur mais un renoncement. Une barre à pousser promettait un plus et un moins qui n'existent pas. Les boutons sont bâtis depuis la liste que le produit tient, jamais recopiés dans la page.

**Le menu s'ouvre vers le haut quand il n'y a plus de place en bas.** La fenêtre du bouton est aussi haute que le menu pendant toute la session et pend par le logo, qui occupe un de ses coins. Accrochée par le haut, un bouton posé bas laissait le menu déborder sous le bord de l'image, où il était simplement coupé. Accrochée par le bas, le menu pousse dans la place qui reste.

**C'est le coeur qui décide du sens, et la page qui obéit.** La page ignore où sur l'écran elle a été posée ; le coeur, lui, connaît l'image et le coin où la main a laissé le logo. La réponse voyage là où les deux se parlent déjà de la forme de cette fenêtre : la page dit ce qu'elle dessine, le coeur répond de quel côté ouvrir.

**Et tout ce que la page mesure se compte alors depuis le bas.** C'est la même règle que pour la largeur, pour la même raison : le dessin est mesuré dans la fenêtre telle qu'elle est et découpé dans celle qu'elle devient. Vers le haut, c'est le sommet de la fenêtre qui se déplace quand elle grandit, donc le bas est le seul bord qui ne bouge pas. Compté depuis le haut, le menu se serait décalé de toute la différence, ce qui est exactement ce qui arrivait à son bord droit avant qu'on compte la largeur depuis la droite.

**Le curseur montre enfin une main qui agrippe.** Il passait au sens interdit pendant tout le déplacement : le logo porte une image, une image se traîne toute seule sous Windows, et le système prenait la prise du bouton pour un glisser-déposer. Plus rien de ce bouton ne se traîne ni ne se sélectionne.

## D67. La touche Windows part dans la session, et un interrupteur dit laquelle des deux machines reçoit ces touches (2026-08-27, pendant M4)

**Le relevé.** « La touche Windows n'envoie pas sur la session quand je suis dessus. » Avec, la façon de faire du produit de référence : un mode immersif, hors duquel Alt+Tab et la touche Windows restent sur l'ordinateur qui regarde, et dans lequel tout part dans le flux.

**Ce qui le faisait, et c'était une moitié manquante et non une fonctionnalité absente.** Il faut deux choses pour qu'une de ces touches parte au loin : que Windows ne l'attrape pas ici, et que le moteur l'envoie là-bas. [D43](#d43-les-touches-du-système-ont-un-seul-propriétaire-et-ce-peut-être-le-moteur-2026-08-24-pendant-m4) avait réglé la première pour Tab et Échap. La seconde était intacte, et elle refusait.

**Le moteur a une porte devant la touche Windows, et elle était posée sur une question sans réponse ici.** Elle demande à sa fenêtre d'être celle que le système appelle le premier plan **et** de tenir la prise clavier de sa bibliothèque d'affichage. La première est impossible chez nous, la fenêtre de l'image étant portée dans la nôtre, donc fille, et le premier plan allant au chef de famille. La seconde est justement ce que notre mode éteint exprès, cette prise avalant Alt et Control en entier et coupant tous les raccourcis du produit. La porte répondait donc non pendant toute la session, et la touche Windows n'a jamais quitté l'ordinateur qui regarde. Tab et Échap ne s'en apercevaient pas : ils ne passent pas par cette porte.

**Décision : la porte est posée sur la même question que le crochet.** « Le clavier est-il réellement à cette fenêtre », qui est la seule réponse vraie ici et que notre correctif calcule déjà pour décider quoi avaler. Une fenêtre ne peut pas avoir deux réponses différentes à la même question dans le même processus.

**Et le crochet avale maintenant la touche Windows.** Sans cela elle partirait au loin **et** ouvrirait le menu Démarrer d'ici, ce qui est pire que les deux comportements pris séparément.

> Complétée par [D68](#d68-le-clavier-immersif-prend-tout-ce-quun-logiciel-peut-prendre-et-dit-ce-quil-ne-peut-pas-2026-08-27-pendant-m4)

**Décision : c'est un interrupteur, pas un état permanent.** Prendre ces touches tout le temps est faux dans l'autre sens : la main qui va chercher Alt+Tab veut parfois une fenêtre de l'ordinateur qui regarde. Il vit dans le menu du bouton flottant, à côté de ceux de la souris et du son, et il se lit comme eux : les deux côtés écrits, celui qui est en place allumé. Un réglage qui décide où va une touche doit dire où il en est sans qu'on ait à essayer.

**Il se bascule sans relancer l'image.** Par le chemin qui existe déjà pour la souris : ZyrDesk tape le raccourci du moteur dans la fenêtre de l'image. Relancer la session pour changer de côté aurait rendu l'interrupteur inutilisable, puisqu'on le jette justement pour deux secondes.

**Il est retenu, et il vaut « session » par défaut.** Retenu parce que c'est la règle du bouton flottant depuis le début : ce qu'on y règle ne se règle pas à chaque connexion. Et « session » par défaut parce qu'une session dont la touche Windows ne fait rien sans qu'on sache pourquoi est exactement le défaut que tout ceci répare ; l'autre côté ne surprend personne, l'interrupteur étant sous les yeux et le disant.

**Deux touches restent hors de portée, des deux côtés.** Windows+L et Ctrl+Alt+Suppr, qu'aucun crochet ne peut prendre, par construction et pour de bonnes raisons. La seconde a sa propre entrée dans le menu, qui passe par le canal du produit et par le service d'en face ([D59](#d59-ctrlaltsuppr-voyage-sur-le-canal-du-produit-pas-par-le-clavier-2026-08-26-pendant-m4)).

## D68. Le clavier immersif prend tout ce qu'un logiciel peut prendre, et dit ce qu'il ne peut pas (2026-08-27, pendant M4)

**Le relevé.** « Les raccourcis avec la touche Windows sont toujours en local, par exemple Windows+L. En fait il faut vraiment un mode immersif au clavier : quand c'est actif, absolument tout passe sur la session. »

**Ce qui manquait vraiment, et ce n'était pas la touche Windows.** Elle partait bien, et ses combinaisons avec elle : le crochet l'avale ici, donc le raccourci d'ici ne se déclenche pas, et l'ordinateur d'en face la reçoit maintenue pendant que la lettre qui suit voyage par le chemin ordinaire. Restaient deux touches, et une seule des deux était au système.

**La touche Impr. écran.** Windows la détourne vers son outil de capture depuis quelques versions. Elle rejoint les autres dans ce que le crochet avale du côté immersif ; le moteur savait déjà l'envoyer.

**Alt+F4, qui n'était volée par personne.** Ni par Windows ni par nous : c'est la bibliothèque d'affichage du moteur qui ferme sa propre fenêtre dessus, et fermer la fenêtre de l'image est terminer la session. Un raccourci qui, dans un mode dit immersif, ferme la session au lieu de fermer la fenêtre d'en face est exactement le contraire de ce qui est promis. La bibliothèque est donc priée de n'en rien faire tant que l'interrupteur est du côté immersif, et de le refaire dès qu'il en sort.

**Décision : deux touches ne seront jamais prises, et c'est écrit noir sur blanc.** Windows+L et Ctrl+Alt+Suppr sont traitées par Windows dans une partie du système qu'aucun crochet ne voit, exprès : ce sont les deux gestes qui rendent la main à la personne assise devant la machine, et un programme capable de les intercepter pourrait faire passer un faux écran de connexion pour le vrai. Aucun produit de bureau à distance ne les a. Elles ne s'envoient pas davantage : le moteur d'en face pose les touches par le mécanisme ordinaire, qui ne déclenche pas plus Windows+L là-bas qu'ici. Verrouiller l'ordinateur d'en face passe donc par l'entrée Ctrl+Alt+Suppr du menu, qui ne va pas par le clavier du tout, ou par son menu Démarrer que la touche Windows ouvre maintenant.

**Et le réglage change de nom.** « Alt+Tab, Windows / Ici / Session » énumérait des touches sans dire ce que ça fait, et la liste était déjà fausse le jour où elle a été écrite. C'est **Clavier : Partagé ou Immersif**, qui est le mot de la personne qui l'a demandé, et qui reste vrai quand une touche s'ajoute à ce que le mode emporte.

## D69. Le sens du menu appartient au dessin à l'écran, pas au souhait du coeur (2026-08-27, pendant M4)

**Le relevé, deux symptômes et une seule cause.** « Quand je déplace le bouton de haut en bas, des fois il ne suit plus mon curseur : il reste tout en haut alors que mon curseur est tout en bas. » Et, sur une capture d'écran : le retour de la croix par-dessus le bouton, celle-là même qui avait été chassée en juillet.

**Ce qui les faisait.** [D66](#d66-quatre-reprises-sur-le-bouton-flottant-2026-08-27-pendant-m4) a donné au menu le droit de s'ouvrir vers le haut, et le sens était gardé à un seul endroit. Or ce mot-là recouvre deux choses différentes : le sens que le coeur voudrait, et le sens dans lequel la page a réellement dessiné ce qui est à l'écran. Les deux diffèrent forcément un moment, le temps que la page entende la réponse et se remette en page ; et pendant un déplacement, où rien n'est demandé à la page, ils peuvent différer aussi longtemps que la main tient le bouton.

**Et tout ce qui lisait ce mot lisait le mauvais.** Une fenêtre accrochée par son bas alors que sa page dessine encore depuis le haut pose le logo une hauteur de menu au-dessus de la main qui le tient : c'est le bouton qui décroche du curseur. Et la découpe, taillée pour un dessin qui n'est pas celui-là, garde un morceau de fenêtre que la page ne peint pas, que le système remplit de son propre fond : c'est la croix. Le journal le disait déjà, `3 morceaux dessinés jusqu'à 687x0`, une hauteur nulle étant la signature d'un dessin lu à l'envers.

**Décision : la page dit dans quel sens elle a dessiné, et c'est ce sens-là qui découpe et qui pose la fenêtre.** Le souhait du coeur reste ce qu'il répond à la page ; il ne pose plus rien. Où se trouve le logo est un fait sur ce qui est dessiné, et il n'y a jamais qu'un seul dessin. Les deux se rejoignent à l'image suivante, quand la page a redessiné, et jusque-là tout est cohérent au lieu d'être à moitié dans chaque sens.

**Ce que ça change au déplacement.** Le coeur continue de calculer le sens qu'il voudrait pendant qu'une main déplace le bouton, mais il ne le pose plus ; le retournement attend le prochain dessin, qui vient à l'ouverture du menu. Le bouton suit donc le curseur du début à la fin, ce qui est la seule chose qu'on lui demande pendant ce geste.

## D70. La signature d'un pilote se lit en demandant au fichier la bonne chose (2026-08-27, pendant M4)

**Le relevé.** « Tu me dis qu'il faut mettre l'écran virtuel, mais normalement il est installé directement avec ZyrDesk : je t'avais demandé explicitement que pour l'utilisateur ce soit invisible. » Il a raison, c'est ce qui a été décidé et écrit, et le journal des deux tours disait la même ligne depuis des jours : `MttVDD.cat carries no signature`, sur un fichier qui en porte trois.

**Ce qui le faisait.** Avant de poser un pilote, le service nomme son éditeur comme attendu par la machine, sans quoi Windows ouvre une fenêtre de confirmation sur un bureau où il n'y a personne. Pour cela il faut lire qui a signé, et la lecture était demandée de la façon la plus large possible : « ce fichier, c'est quoi ? ». Or un catalogue de pilote est un message signé dont le contenu se trouve être une liste d'empreintes de fichiers ; à cette question-là Windows répond la liste, rend un magasin qui la contient, et il n'y a aucun certificat dedans. Zéro certificat, donc « aucune signature », donc pas d'installation, donc pas d'écran virtuel, sur toute machine à qui ce pilote n'avait pas été donné autrement.

**Décision : la question est posée dans l'autre sens.** Ce fichier est un message signé, rendez ce qui l'a signé. C'est la voie documentée et c'est ce que fait tout outil qui lit une signature.

**Et un seul certificat est nommé, celui de l'éditeur.** Une signature en porte plusieurs : celui de l'éditeur, et les autorités qui le cautionnent à leur tour. Le message dit lequel est le sien, et c'est le seul repris. Nommer une autorité comme attendue étendrait le laissez-passer de cette machine à tous les pilotes que cette autorité a jamais signés, ce qui est beaucoup de monde et personne de chez nous. La promesse écrite dans la documentation, « ça n'accorde rien de plus », n'était donc pas tenue non plus.

**Le journal dit maintenant quel éditeur a été nommé.** Dire à une machine d'attendre des pilotes de quelqu'un sans écrire de qui, c'est le genre de ligne qu'on ne peut pas vérifier.

## D71. Verrouiller l'ordinateur distant est une entrée du menu, comme Ctrl+Alt+Suppr (2026-08-27, pendant M4)

**La demande.** « Pour Windows+L tu peux faire une option dans le bouton flottant comme pour Ctrl+Alt+Suppr, du coup ? »

**Oui, et c'est la même réponse au même problème.** [D68](#d68-le-clavier-immersif-prend-tout-ce-quun-logiciel-peut-prendre-et-dit-ce-quil-ne-peut-pas-2026-08-27-pendant-m4) a établi que Windows+L ne peut ni être attrapée ici ni être tapée là-bas, quel que soit le mode du clavier. Une touche qui ne peut pas voyager n'est pas une touche perdue : c'est une entrée de menu qui manque. C'est exactement le raisonnement qui a donné son entrée à Ctrl+Alt+Suppr, et il ne demande pas à être refait.

**Décision : la demande prend le canal du produit, et le service d'en face lève l'écran.** Même chemin, même forme, même endroit dans le menu, juste en dessous.

**Et c'est le miroir exact de Ctrl+Alt+Suppr, jusque dans la mécanique.** Windows n'accepte cette frappe-là **que** d'un service, donc le service la presse dans son propre processus. Il n'accepte de lever un écran de verrouillage **que** d'un programme assis sur le bureau interactif, ce qu'un service n'est justement pas ; le service se relance donc une seconde dans la session qui tient l'écran, ce qu'il sait déjà faire pour deux autres besoins et qui ne demandait aucune mécanique nouvelle.

**Les deux refus de Windows disent la même chose.** Ce que vaut un écran de verrouillage tient entièrement à ce que personne ne puisse le lever ni le baisser depuis l'extérieur du bureau auquel il appartient. Ce n'est pas une gêne qu'on contourne, c'est la garantie qu'on utilise : la demande passe par le seul programme de cette machine-là à qui son propre Windows accorde ce geste, et jamais par le clavier.

**Ce qu'il faut savoir en s'en servant.** L'image ne se coupe pas : le moteur hôte tourne avec les droits du système et sait capturer l'écran de verrouillage. On voit donc l'ordinateur d'en face se verrouiller, et on peut le déverrouiller de loin si on a le mot de passe, en s'aidant de l'entrée Ctrl+Alt+Suppr quand cette machine la réclame.

## D72. Le pointeur tient dans l'image parce que ZyrDesk le dit, et le bouton suit la main pas à pas (2026-08-27, pendant M4)

**Le relevé, deux morceaux.** « Si je déplace le bouton et que je sors de mon écran à droite, lui reste en place mais ma souris se déplace hors écran à l'infini. Et ce glissement se fait même sans attraper le bouton. »

**Deux causes, une par morceau, et toutes les deux vraies.**

**Le bouton, d'abord : il additionnait sans jamais se recaler.** Le bouton est tenu contre l'image, ce qui est voulu. Mais le déplacement mesurait l'écart depuis le début du geste : une main qui continue au-delà d'un bord demandait une place que le bouton ne peut pas prendre, et chacun de ces pixels restait dans la somme. Revenir n'a alors rien bougé tant que la main n'avait pas tout rendu, et le bouton attendait au bord pendant que le curseur était à un demi-écran de là. C'est exactement ce qui a été décrit.

**Décision : le geste se suit pas à pas, et ce qu'on suit est la place où le bouton est réellement.** Chaque pas part de là où il est, pas de là où il aurait été si l'image avait été infinie. Ce que la place refusée ne prend pas est perdu tout de suite plutôt qu'accumulé.

**Le pointeur, ensuite : le moteur avait ce qu'il fallait et ne pouvait pas s'en servir.** Il sait tenir le pointeur à l'intérieur de l'image, et il le fait quand sa fenêtre occupe un écran entier. Sa fenêtre est une petite fenêtre ordinaire portée dans la nôtre pendant toute la session : la condition est fausse du début à la fin, quoi que la personne soit en train de regarder. Le pointeur pouvait donc sortir de l'image sans que rien ne l'arrête, ce qui sur une machine à deux écrans veut dire qu'il s'en va.

**C'est le même défaut que celui du clavier**, à un mois d'intervalle et pour la même raison : une condition posée sur « ma fenêtre est-elle un écran entier », dans un produit où cette fenêtre n'est jamais rien d'autre qu'un morceau de la nôtre. Toute question de cette forme répond non pour la session entière.

**Décision : c'est ZyrDesk qui répond, et il le dit avec l'interrupteur du moteur.** Le moteur cesse de décider tout seul dès qu'on jette cet interrupteur-là, ce qui est précisément ce qu'on veut : il n'y a plus qu'un avis sur le pointeur et c'est le bon.

**Et il suit le plein écran, pas autre chose.** En fenêtré le pointeur doit pouvoir sortir : les autres fenêtres de cet ordinateur sont autour de l'image, et les atteindre est toute la raison pour laquelle on n'est pas en plein écran. En plein écran il n'y a rien autour, et un pointeur qui part sur le deuxième écran est un pointeur perdu.

## D73. La cadence de l'écran immobile se demande depuis le côté qui regarde (2026-08-27, pendant M4)

**La demande.** « Il faut absolument me rajouter dans le bouton flottant l'option pour choisir si on veut le FPS constant ou pas, parce que dans les réglages c'est relou et en plus je la trouve pas. »

**Il ne la trouvait pas parce qu'elle n'est pas là où elle sert.** Elle existe, sur l'écran d'accueil, dans le bloc « ce que cet ordinateur fait quand c'est lui qu'on regarde ». C'est-à-dire sur la machine qu'il faudrait aller régler à la main, pendant qu'il est assis devant l'autre. C'est mot pour mot la faute de conception de [D64](#d64-couper-le-son-den-face-se-décide-du-côté-qui-regarde-2026-08-27-pendant-m4), et elle a été refaite.

**Ce que le réglage fait.** Le moteur d'en face n'encode que lorsque son écran change, et sa réponse propre est la moitié de la cadence demandée : sur un bureau immobile, le pointeur avance par à-coups. Lui demander de renvoyer l'écran quand même rend le pointeur fluide et coûte une image complète encodée soixante fois par seconde pour rien. Lequel des deux vaut mieux dépend de la machine et de ce qu'on y fait, donc c'est un choix et pas un défaut à défendre.

**Décision : le choix vit avec la session, du côté de celui qui l'ouvre, comme le son.** La seule personne capable de dire si l'image est fluide est celle qui la regarde ; ce que ça coûte est payé en face, donc c'est une demande et non un ordre, et un refus est écrit au journal sans jamais faire échouer la session.

**Et il est demandé à l'ouverture, jamais au milieu.** Le moteur d'en face ne lit ce réglage qu'à son démarrage : en changer le fait repartir, et un moteur qui repart au milieu d'une session est cette session qui s'en va. Il se range donc dans le menu avec la taille, le débit et le codec, qui ont exactement la même contrainte, et il part avec eux quand on applique. C'est la même relance d'image qu'on voit déjà, à ceci près que le moteur d'en face redémarre au passage.

**Ce que ça ne change pas.** L'interrupteur de l'accueil reste ce qu'il est : le réglage de cette machine-ci quand c'est elle qu'on regarde, utile pour la poser une fois d'avance. Les deux disent la même chose sur des machines différentes, et le dernier qui parle gagne, ce qui est le comportement attendu d'un réglage qu'on peut changer des deux bouts.

## D74. La cadence plancher d'un écran immobile est une période, pas un délai ajouté au travail (2026-08-27, pendant M4)

**Le relevé.** « Le mode fluide ne fonctionne pas, je suis à 37 fps sauf quand je bouge la souris, là il passe à 60. »

**Le réglage partait bien, et le moteur en face l'appliquait.** Le journal montre la demande à chaque ouverture de session. Ce n'était donc pas le chemin, c'était ce qu'il y a au bout.

**Ce qui le faisait, et le chiffre le disait.** Le moteur hôte n'encode que lorsque son écran change, et se rattrape sur un écran immobile en réencodant l'image précédente au bout d'un temps donné, ce temps étant l'inverse de la cadence plancher. Or il était passé tel quel à l'attente d'une nouvelle image : **ajouté** à tout ce que la boucle fait par ailleurs au lieu de le couvrir. Sur un bureau immobile la période devenait l'attente **plus** l'encodage, et la cadence obtenue valait `1000 / (période + encodage)`.

**Le calcul se vérifie sur les relevés du client, qui mesure lui-même le temps d'encodage de l'hôte.** Sur trois sessions indépendantes : 2,1 ms d'encodage prédisent 53,3 images par seconde, il en a été mesuré 52,98 ; 9,3 ms prédisent 38,5, il en a été rapporté 37 ; 22,2 ms prédisent 25,7 sur une machine qui en donnait 30 en moyenne, mouvements compris. La première correspond à deux décimales.

**Et bouger la souris le masquait entièrement.** Les images arrivent alors d'elles-mêmes, l'attente se termine aussitôt, et la cadence redevient celle de la capture. D'où « ça marche quand je bouge la souris », qui est la description exacte d'un délai qui ne s'applique qu'à l'arrêt.

**Décision : la boucle vise une échéance au lieu d'attendre une durée.** L'attente est ce qu'il reste du temps de cette image-là, donc l'encodage sort de l'attente au lieu de s'y ajouter. ~~Et l'échéance suivante est une période après la précédente, jamais plus d'une période après maintenant.~~ Cette seconde moitié est corrigée par [D75](#d75-la-cadence-de-la-session-est-celle-de-lécran-et-une-image-capturée-passe-avant-une-image-répétée-2026-08-27-pendant-m4) : deux grilles de même pas finissent par se toucher, et ce qu'elle produisait alors était des images en trop.

**C'est un patch du moteur hôte, et le premier depuis le renommage.** Il n'a rien de ZyrDesk : le défaut touche tout bureau distant servi par ce moteur, et il est candidat à une contribution en amont. Il porte le plafond de Sunshine à deux sur deux, ce qui est le signal que le prochain besoin de ce côté se traite en amont ou par une interface officielle.

## D75. La cadence de la session est celle de l'écran, et une image capturée passe avant une image répétée (2026-08-27, pendant M4)

**Le relevé.** « Je dépasse les 60 fps, il faudrait que ce soit aligné avec mon écran. Là je n'ai pas de déchirure, mais j'ai l'impression que les images supplémentaires cassent la fluidité. »

**Trois choses différentes se cachaient derrière ce chiffre, et une seule était déjà réglée.**

**Un : la cadence demandée était écrite en dur.** Une session s'ouvrait à soixante images par seconde, toujours, quel que soit l'écran devant lequel on est assis. C'est mot pour mot la faute que la taille faisait avant qu'on la mesure : un nombre juste sur l'écran que la plupart des gens ont, et faux sur tous les autres. Sur un écran à cent quarante-quatre, deux rafraîchissements sur trois montrent l'image précédente ; sur un écran à trente, une image sur deux est jetée sans avoir jamais été vue.

**Décision : la session demande la cadence de l'écran sur lequel elle va s'afficher, mesurée au même endroit et au même moment que sa taille.** L'écran de la fenêtre et non l'écran principal, parce qu'un cent quarante-quatre à côté d'un soixante est le cas ordinaire d'un bureau à deux écrans. Bornée entre trente et cent quarante-quatre : en dessous, c'est une lecture qui a mal tourné plutôt qu'un écran sur lequel on travaille ; au-dessus, chaque image supplémentaire est payée entièrement en face, et un bureau distant est du texte et un pointeur, pas un jeu.

**Et un écran plus rapide que le plafond reçoit une part entière de sa propre cadence, pas le plafond.** Tout l'intérêt de mesurer est que les images tombent une par rafraîchissement ; une cadence qui ne divise pas celle de l'écran en met certaines deux par rafraîchissement et laisse les autres réafficher la précédente, ce qui est exactement le défaut qu'on cherche à fermer. Un écran à deux cent quarante reçoit donc cent vingt et non cent quarante-quatre.

**Windows répond zéro ou un pour un écran dont il ne tient pas la cadence, et ça ne veut pas dire « très lent ».** Ces deux valeurs-là veulent dire « pas mesuré » et retombent sur soixante, comme un écran qu'on n'a pas pu mesurer du tout. Sans ça, un écran illisible aurait été moins bien traité qu'un écran invisible.

**Deux : la cadence plancher d'en face était écrite en dur elle aussi, et au même nombre.** Le fichier de configuration du moteur hôte demandait soixante, parce que soixante était ce que toutes les sessions demandaient. Vers un écran à cent quarante-quatre, l'écran immobile serait réémis à soixante ; vers un écran à trente, il l'aurait été à soixante, c'est-à-dire **plus vite que la session ne l'a demandé**. Un plancher au-dessus du plafond est une contradiction, et le moteur ne l'attrapait pas.

**Décision : le plancher est plafonné par ce que la session demande, et la configuration écrit le plafond du produit.** Ce fichier est écrit avant que quiconque sache à quelle cadence la session s'ouvrira ; demander le plus rapide qu'une session atteigne jamais, en sachant que le moteur ne réémettra pas au-delà de ce qui lui est demandé, est la façon exacte de dire « la cadence de la session », quel que soit l'écran.

**Trois : deux grilles de même pas finissent par se toucher, et ce jour-là tout part en double.** C'est la moitié de [D74](#d74-la-cadence-plancher-dun-écran-immobile-est-une-période-pas-un-délai-ajouté-au-travail-2026-08-27-pendant-m4) qu'il fallait reprendre. La répétition existe pour un écran qui a cessé de changer. Mais quand l'écran change, la capture avance sur une grille à elle, à la même cadence que la répétition ; les deux dérivent l'une vers l'autre jusqu'à se toucher, et à cet instant le moindre soubresaut fait expirer l'attente un cheveu avant que l'image n'arrive. Les deux partent. Celui qui regarde jette la répétition, il n'a nulle part où la montrer, mais elle a d'abord été dessinée, encodée et transportée.

**Décision : une image capturée achète une période de battement en plus de la sienne, une image répétée en achète exactement une.** Un écran immobile n'envoie rien du tout : la capture se tait, l'attente expire, et les répétitions tombent alors sur une grille fixe à la cadence demandée, ce qui était le but depuis le début. Une période de battement suffit à ce qu'une image arrivée à l'heure gagne toujours, donc une répétition ne part que lorsqu'une image manque réellement.

**Ce que ça ne change pas, et qu'il faut dire clairement.** Le moteur client cale déjà l'affichage sur l'écran et jette ce qui arrive plus vite que l'écran ne sait montrer. C'est pour cela qu'il n'y a pas de déchirure, et c'est ce que notre ligne de statistiques compte sous `dropped_jitter_pct`, resté entre 0,05 % et 0,07 % sur les relevés. Les images en trop n'étaient donc jamais affichées : ce qu'elles coûtaient, c'est du travail en face et de la place sur le lien, et c'est déjà une raison suffisante de ne pas les envoyer.

## D76. Attendre en aveugle coûte le pire cas à chaque fois (2026-08-27, pendant M4)

**Le relevé, resté ouvert depuis [D59](#d59-ctrlaltsuppr-voyage-sur-le-canal-du-produit-pas-par-le-clavier-2026-08-26-pendant-m4).** L'image gèle un instant à chaque Ctrl+Alt+Suppr.

**Ce que fait cette touche, et pourquoi le moteur perd la main.** Elle fait changer Windows de **bureau** : le bureau sécurisé n'est pas celui où la session travaille, et la duplication d'écran est retirée au moteur pendant toute la bascule. Le moteur doit donc tout reprendre. C'est normal, ce n'est pas ce qui coûte.

**Ce qui coûte, c'est qu'il attendait sans regarder.** Rien dans le moteur ne peut être prévenu que la bascule est finie : la seule façon de savoir est de redemander. Il redemandait **deux fois, avec deux cents millisecondes de sommeil entre les deux**. Une bascule qui dure trois millisecondes coûtait donc deux cents millisecondes, exactement comme une qui en dure cent quatre-vingt-dix. Le même bout de code était écrit trois fois dans le même fichier.

**Décision : il redemande toutes les cinq millisecondes jusqu'à quatre cents, et le motif est écrit une fois.** Le pire cas est intact, et même allongé : une bascule vraiment lente a maintenant plus de temps qu'avant. C'est le cas courant qui change, et c'est le seul qu'on voit.

**Et la deuxième moitié était dans la synchronisation, plus intéressante que la première.** L'événement qui dit « réinitialisation en cours » réveille les fils qui l'attendent quand on le lève, et quand on l'arrête. Pas quand on l'**efface**, c'est-à-dire au seul changement qui annonce que c'est terminé. Le fil qui encode n'avait donc aucun moyen d'être réveillé et redemandait toutes les vingt millisecondes ; il payait cette période entière après que l'image était redevenue disponible, et cette période-là était la dernière chose entre la bascule et le retour de l'image.

**Décision : effacer réveille, et le fil attend au lieu de redemander.** Une attente bornée, pas infinie : ce type ne connaît pas les raisons d'abandonner que son appelant connaît, donc l'appelant garde la main dessus. C'est un défaut du moteur et pas un besoin ZyrDesk : n'importe quel programme bâti sur ce type l'a.

**Et le moteur dit maintenant le chiffre au lieu de le laisser deviner.** Le journal écrit combien de temps la reprise a pris et laquelle des deux moitiés l'a prise. Ce n'est pas une décoration : sur les deux défauts précédents, le temps perdu l'a été à supposer un chiffre au lieu de le lire, et il n'y avait aucun moyen de le lire.

**Ça franchit le plafond de Sunshine, de deux à trois, et c'est assumé.** Rien de ce qui précède n'est atteignable de l'extérieur : ce sont deux constantes internes et une primitive de synchronisation interne. Ce n'est pas un interrupteur de confort, ce sont deux défauts, et les deux sont candidats à une contribution en amont.

## D77. L'écran virtuel dort entre les sessions (2026-08-27, pendant M4)

**La demande.** « L'écran virtuel est toujours actif, donc sur mon PC il y a deux écrans qui apparaissent en permanence : celui de mon portable et le virtuel. Ça ne devrait jamais être actif hors d'une session. »

**Il a raison, et le défaut est de conception, pas d'implémentation.** Le pilote était posé au démarrage du service, et Windows démarre un périphérique à l'instant où il est déclaré. L'écran existait donc de la minute où le produit est installé jusqu'à celle où il est retiré. Personne n'a demandé ça : une machine que personne ne regarde a les écrans que son propriétaire a branchés, et pas un de plus.

**Décision : le pilote reste installé, l'écran dort.** Deux choses différentes qu'on avait confondues. Installer le pilote est long, demande les droits administrateur et fait cliqueter Windows ; c'est fait une fois. **Endormir** le périphérique, c'est ce qu'un clic droit « Désactiver » fait dans le gestionnaire de périphériques : instantané, réversible, et l'écran disparaît complètement, comme débranché. Il dort donc partout ailleurs qu'en session.

**Il se réveille sur demande, et la demande vient du côté qui regarde.** Une nouvelle question sur le canal du produit, comme le son et la cadence : « réveille ton écran virtuel pour une image de cette taille ». Elle part à l'ouverture de la session et la réponse arrive **avant** que l'image ne s'ouvre, parce que le moteur d'en face ne peut capturer qu'un écran déjà là. La taille voyage avec, parce que le pilote lit les tailles qu'on lui a écrites au moment où il se réveille et qu'il n'y a pas de deuxième chance.

**Un refus n'a jamais fait échouer une session, et ça ne change pas.** Un ordinateur sans écran virtuel sert ce que son propre écran sait dessiner et le nôtre étire le reste, ce que faisait chaque session avant que cet écran existe. C'est écrit au journal et la session continue.

**Le rendormissement a deux chemins, et le deuxième est celui qui compte.** Une session qui se termine proprement le dit. Une session dont l'ordinateur a été fermé, débranché ou a planté ne dit rien du tout, et c'est précisément là qu'un écran resterait sur le bureau de quelqu'un sans que personne sache d'où il vient. La surveillance qui tient le moteur regarde donc, à chaque tour, s'il reste réveillé sans personne derrière, et le rendort. Le service l'endort aussi à chaque démarrage, ce qui rattrape un service tué au milieu d'une session.

**Le seul moment où il se montre sans session, et pourquoi il est inévitable.** Le moteur d'en face nomme un écran par une empreinte de son identité que rien d'autre sur la machine ne calcule pareil, et il ne la dit que des écrans qu'il voit. Un écran qui dort n'est jamais vu. Sur un ordinateur qui n'a jamais fait tourner de moteur avec lui réveillé, ce nom ne serait donc jamais appris et l'écran virtuel ne servirait jamais à rien. Il est donc réveillé pour exactement un démarrage du moteur, **une fois dans la vie d'un ordinateur**, et rendormi dès que le nom est écrit. Quelqu'un assis devant voit un deuxième écran apparaître et repartir, une fois.

**Et un défaut du moteur hôte tombait pile en travers.** Il ne cherchait l'écran nommé dans sa configuration qu'à sa toute première énumération. Un écran branché après son démarrage n'était donc jamais repris, quel que soit le nombre de fois qu'il revenait, ce qui est exactement la vie d'un écran virtuel allumé pour une session et éteint après : le moteur aurait continué de capturer l'écran du bureau pendant toute sa vie. Il le préfère maintenant à chaque énumération, et le nom est relu de sa configuration à chaque passage, ce qui dit que c'était l'intention depuis le début.

## D78. Un appairage abandonné bloquait tous les suivants (2026-08-27, pendant M4)

**Le relevé.** « Je ne peux plus me connecter au PC du SAV, c'est quoi ce merdier », avec trois tentatives d'affilée finissant toutes sur `400 Invalid uniqueid`.

**Ce n'était pas le réseau, ni le tunnel, ni le code d'appairage.** Le service a bien ouvert la voie, bien remis le code, et l'échange a bien avancé de trois étapes sur quatre à la première tentative, puis de deux, puis d'une. Cette dégradation-là est la signature du défaut.

**Le moteur hôte garde les appairages en cours dans une table indexée par l'identifiant du client, et il n'y écrivait que si la clé était absente.** Une tentative interrompue n'importe où après sa première étape laisse une entrée dont l'étape a avancé. La tentative suivante du même client se voyait rendre **cette entrée-là** : son nouveau certificat était jeté, lui remettre un code échouait au contrôle d'ordre, et ce contrôle supprime l'entrée par sécurité. L'appel suivant du client ne trouvait donc plus rien et s'entendait répondre que son identifiant était invalide. À partir de là, les deux ordinateurs ne pouvaient plus jamais s'appairer, quoi qu'ils tentent, jusqu'au redémarrage du moteur hôte.

**Décision : demander le certificat du serveur, c'est dire « je commence un appairage », donc c'est le seul appel en droit de dire de quoi il part.** Il remplace ce qui était là au lieu de le retrouver.

**Et la remise du code avait le même défaut vu de l'autre côté.** Elle allait à l'appairage que la table tenait en premier, ce qui, après une tentative abandonnée, n'était pas celui qui attendait. Elle va maintenant à un appairage qui attend vraiment, et le dit clairement quand il n'y en a aucun.

**Le contournement en attendant une recompilation** : redémarrer le service ZyrDesk de la machine d'en face vide cette table.

## D79. La résolution est une liste, et sa vraie question est « lequel des deux écrans décide » (2026-08-27, pendant M4)

**La demande.** « Pour l'option taille, change ce nom pourri et mets Résolution, ensuite mets-la en sous-menu avec un chevron, et deux options d'abord : utiliser la résolution du client, utiliser la résolution de l'hôte, puis la liste des résolutions. »

**Le nom était faux et la barre l'était aussi.** « Taille » ne dit pas de quoi, et un curseur promet une échelle : plus à droite, plus grand. Or les deux premières entrées de cette liste ne sont pas des tailles du tout, elles disent **lequel des deux ordinateurs décide**, ce qu'aucune barre ne sait exprimer. Et il y en a quinze en dessous, ce qui fait des crans qu'on ne vise plus.

**Décision : une ligne qui ouvre une liste, avec les deux façons de décider en tête et les nombres ensuite.** Chacune des deux porte, écrit dessous, ce qu'elle fait vraiment. Pas une infobulle : une infobulle demande un survol que personne ne fait sur un menu qu'on traverse.

**Le sous-menu remplace le menu au lieu de s'ouvrir à côté.** Cette fenêtre est étroite et suit ce que la page occupe : une colonne de plus la ferait déborder de l'image. C'est aussi la porte qu'on avait déjà refermée une fois, quand un sous-menu latéral décalait toutes les lignes vers la droite pour lui garder une gouttière.

**« Résolution de l'hôte » a demandé bien plus que la ligne du menu.** C'est le seul choix dont le résultat n'est pas connu de ce côté-ci : rien ici ne sait ce qui est branché là-bas. La question d'écran qui voyage déjà avec la session répond donc désormais **la taille que l'ordinateur d'en face va afficher**, et la session s'aligne dessus avant de démarrer son moteur. Sans écran virtuel demandé, cette machine répond la taille de son écran à elle ; avec, elle répond ce qu'on lui a demandé.

**Et c'est le choix qui ne réarrange rien chez l'autre.** Aucun écran virtuel réveillé, aucune résolution changée sous quelqu'un qui est peut-être assis devant. Ce qu'il coûte est de ce côté-ci : l'image est mise à l'échelle pour tenir dans l'écran qui la regarde.

**Ce que la liste offre.** Les quinze tailles sont celles auxquelles les écrans se font, du 3840x2160 au 1024x768, avec leur rapport écrit à droite. Le rapport est calculé et non écrit à côté de chaque nombre : une deuxième table s'écarterait de la première le jour où une taille s'ajoute. Et il n'est pas montré pour les deux premières entrées, dont le résultat dépend d'un écran qu'on n'a pas encore vu.

**Ce qui a été écrit avant continue de vouloir dire ce qu'il voulait dire.** Le choix « écran du client » s'écrivait `screen` dans les préférences déjà posées sur les machines. Il s'écrit `client` maintenant, et `screen` reste lu comme tel : lu et jamais écrit, donc un choix fait une fois ne change pas de sens sous les pieds de qui l'a fait.

## D80. Un écran naît à la taille qu'on lui demande, et un refus de Windows se réessaie (2026-08-27, pendant M4)

**Le relevé.** « Gros plantages depuis la maj, impossible de tenir plus de 5 s. » Les journaux des deux machines l'expliquent en trois lignes, et le défaut est bien celui que [D77](#d77-lécran-virtuel-dort-entre-les-sessions-2026-08-27-pendant-m4) avait introduit.

**Un : l'écran se réveillait à la mauvaise taille.** Un écran virtuel qui démarre porte **la première taille de sa liste**, et la liste était dans un ordre fixe qui commence au plus petit. Une session demandant 1920x1080 recevait donc un écran né en 1280x720, et le moteur d'en face devait réarranger tout le bureau une seconde fois pour le corriger. Sur une machine à trois écrans, cette seconde réorganisation tombait pendant que ce moteur éteignait déjà les autres écrans pour la session : les deux se défaisaient l'un l'autre, et l'image ne tenait pas.

**Décision : la taille demandée passe en tête de la liste.** L'écran naît à la bonne taille, il n'y a plus rien à corriger, et il ne reste qu'une seule réorganisation du bureau au lieu de deux.

**Et le service ne mentait plus qu'à moitié.** Il répondait « cet ordinateur affichera 1920x1080 » pendant que l'écran faisait 1280x720. C'est vrai maintenant.

**Deux : un refus de Windows était compté comme un succès.** Le journal de la machine hôte : `the virtual screen would not go to sleep: Windows a refusé, code 13`. Windows refuse d'arrêter un périphérique d'affichage pendant que quelque chose d'autre réorganise le bureau, ce qui à la fin d'une session est exactement ce que le moteur est en train de faire, puisqu'il remet les écrans qu'il avait éteints. Un refus est donc **ordinaire** et veut dire « recommence dans un instant ».

**Il était noté comme fait quand même.** L'écran restait allumé pour toujours, plus rien ne le regardait, et le moteur suivant le trouvait au démarrage et le capturait à la taille qu'il portait ce jour-là. C'est ce qu'on lit dans le relevé : `screens the engine sees: VDD by MTT (on at 1280x720)`, puis `Capture size : 1280x720` alors que les deux vrais écrans sont en 3840x2160.

**Décision : on réessaie jusqu'à ce que ce soit fait, toutes les deux secondes.** Ce qui est écrit dans le journal est ce qui s'est passé, pas ce qu'on espérait.

**Trois, et c'était déjà corrigé la veille : répondre trop tôt.** Windows rend la main quand le périphérique a démarré, pas quand l'écran fait partie du bureau. Le réveil attend maintenant que le bureau compte un écran de plus.

**La leçon des trois.** Réveiller un écran, c'est demander à Windows de refaire son bureau, et le moteur d'en face fait exactement la même chose au même moment pour la même session. Chaque fois qu'on lui donne moins de travail, il y a moins de risque que les deux se croisent. C'est la même famille de défaut que celle décrite au sujet des écrans qu'un moteur n'arrive pas à remettre : deux programmes qui réarrangent la même chose se défont l'un l'autre.

## D81. On demande au périphérique ce qu'il fait, pas ce qui a été écrit sur lui (2026-08-27, pendant M4)

**Le relevé, et il se contredit tout seul.** Sur la machine hôte, à une seconde d'intervalle :

```
08:11:12 virtual screen already asleep
08:11:13 screens the engine sees: VDD by MTT (on at 1280x720) ; ...
08:11:13 the engine is capturing the virtual screen
```

Le service dit que l'écran dort. Le moteur le voit allumé et le capture. L'un des deux se trompe, et c'est le nôtre.

**Ce qu'on lisait.** L'état du périphérique était lu dans les drapeaux que l'outillage de Windows écrit quand quelqu'un active ou désactive un matériel. Ces drapeaux disent ce qui a été **demandé**, pas ce qui s'est passé. Or Windows refuse d'arrêter un périphérique d'affichage pendant que quelque chose d'autre réorganise le bureau, et **quand il refuse, il a déjà écrit que le périphérique est éteint**.

**La cascade complète, et elle explique tout ce qui a été relevé depuis deux jours.** Un écran qui a continué de dessiner se lisait donc comme endormi. Alors :
- Plus rien n'essayait de l'arrêter : `virtual screen already asleep` sur un écran allumé, à chaque démarrage du service.
- Le réveil suivant le trouvait « endormi », le réveillait pour rien, puis attendait qu'un écran de plus rejoigne le bureau, ce qui n'arrivait jamais puisqu'il y était déjà : `the virtual screen was woken but has not joined the desktop after 5000 ms`.
- Et une demande d'endormissement sur un périphérique que Windows croit déjà éteint est refusée avec le code 13, qu'on lisait comme un vrai refus alors que c'est « c'est déjà écrit ».
- Pendant ce temps l'écran restait sur le bureau en 1280x720, le moteur hôte le trouvait à son démarrage et le capturait : cet ordinateur servait un bureau de 1280x720 étiré, en permanence, session ou pas.

**Décision : la question se pose au périphérique lui-même.** Un périphérique démarré est un périphérique qui dessine un écran, quoi que quiconque ait écrit à son sujet. C'est une autre question que « qu'est-ce qui a été demandé », elle a une autre réponse, et c'est celle-ci qui compte.

**Ce qu'il faut en retenir au-delà de ce défaut.** Deux fois de suite sur ce sujet, on a pris pour acquis ce qu'un appel Windows a répondu au lieu de vérifier ce qui s'était réellement produit : d'abord en croyant qu'un périphérique démarré était un écran prêt ([D80](#d80-un-écran-naît-à-la-taille-quon-lui-demande-et-un-refus-de-windows-se-réessaie-2026-08-27-pendant-m4)), puis en croyant que des drapeaux disaient un état. Tout ce qui touche à l'affichage se vérifie en le regardant, jamais en le déduisant.

## D82. Un service n'a pas de bureau, et on ne range pas un écran pendant que le moteur remet les autres (2026-08-28, pendant M4)

**Le relevé.** La lecture d'état est corrigée depuis [D81](#d81-on-demande-au-périphérique-ce-quil-fait-pas-ce-qui-a-été-écrit-sur-lui-2026-08-27-pendant-m4) et le contrôle passe, mais l'ouverture d'une session traîne cinq secondes et la machine hôte se retrouve avec des écrans rallumés que son propriétaire avait éteints.

**Un : compter les écrans depuis un service ne compte rien.** L'attente posée la veille marchait sur le nombre d'écrans du bureau, lu en parcourant les périphériques d'affichage de ce programme. Cette question-là porte sur le poste de travail de celui qui la pose, et un service est assis sur un poste **sans bureau du tout**. Les écrans sont là, la réponse ne vient pas, et l'attente attendait un changement qui ne pouvait pas se voir : `the virtual screen was woken but has not joined the desktop after 5000 ms` sur un écran parfaitement réveillé, cinq secondes ajoutées à chaque ouverture.

**Ce qui le prouve dans le même relevé.** L'endormissement qui suit réussit du premier coup, donc le périphérique tournait bien ; et le moteur d'en face, en essayant de remettre les écrans, nomme cet écran dans sa topologie, donc il y était.

**Décision : la question se pose à la configuration d'affichage que le système tient, pas au poste de travail de celui qui demande.** C'est aussi ce que lit le moteur d'en face, donc les deux moitiés du produit regardent enfin la même chose.

> Cette moitié-là de D82 n'a jamais été écrite dans le code, et la voie annoncée n'était pas la bonne. Corrigée et remplacée par [D85](#d85-une-décision-écrite-nest-pas-une-décision-appliquée-2026-08-28-pendant-m4).

**Deux : on rangeait l'écran pendant que le moteur remettait les autres.** Une session qui se termine, c'est le moteur d'en face qui remet en place les écrans qu'il avait éteints pour elle, et l'arrangement qu'il remet est celui qui contenait notre écran virtuel. Nous l'endormions dans la même seconde. Le moteur se retrouvait à restaurer un écran qui n'existe plus :

```
Error: Device {5eb52002-...} does not exist in the available path source data!
Failed to change topology to: [...]
Warning: Failed to revert display device configuration. Enabling all of the available devices
```

**Et « allumer tous les écrans disponibles » est exactement ce qu'il ne faut pas faire chez quelqu'un.** Sur la machine du relevé, un écran éteint par son propriétaire s'est rallumé, et le service a dû redémarrer le moteur par-dessus. Nous avons cassé la disposition d'écrans de quelqu'un en rangeant la nôtre.

**Décision : on attend que le bureau cesse de changer avant d'endormir.** Pas un délai choisi au hasard : le moteur change le compte d'écrans à chaque écran qu'il déplace, donc une période sans aucun changement est une période où plus rien ne se passe. Dix secondes de patience, huit dixièmes de calme pour conclure, et ce que ça coûte est quelques secondes que personne ne regarde.

**Et c'est la troisième fois que le même piège se referme.** Croire qu'un périphérique démarré est un écran prêt, croire que des drapeaux disent un état, croire qu'une énumération répond depuis un service. À chaque fois, une réponse de Windows prise pour la réalité. Tout ce qui touche à l'affichage se vérifie en le regardant, et depuis l'endroit d'où il est visible.

## D83. On ne devine pas par où passer, on essaie (2026-08-28, pendant M4)

**Le relevé, et il est net cette fois.** « Ça marche sans Mullvad, mais dès que je le remets, ça casse le flux au bout de deux secondes. Dans exactement les mêmes conditions, le logiciel de référence n'a pas ce problème. »

**Le chiffre qui l'accompagne** : `Average network latency: 63 ms (variance: 0 ms)` entre deux ordinateurs posés sur le même bureau. Variance nulle : ce n'est pas de l'encombrement, c'est un chemin qui ajoute systématiquement soixante-trois millisecondes. Une session est encore possible, agréable non.

**Ce que nous faisions, et c'était un tirage au sort.** Une machine avec plusieurs cartes répond à un appel sur chacune, et chaque réponse arrive à part. Nous écrivions le pair et **remplacions** son adresse à chaque réponse : celle qui restait était celle de la dernière arrivée. Sur la machine du relevé, deux chemins existent vers le même ordinateur, et le tirage tombait sur celui qui traverse un réseau virtuel, lui-même repris par le VPN.

**Et rien ne permet de les distinguer en regardant.** Une adresse, ce sont quatre nombres. Lequel de ces nombres mène à travers un tunnel n'est écrit nulle part, ni dans l'adresse, ni dans le nom de la carte, ni dans ce que Windows en dit. Choisir « la première » ou « la plus petite » revient au même : deviner.

**Décision : toutes les adresses sont gardées, et la voie s'ouvre vers toutes à la fois. La première qui répond gagne.** Ce n'est pas une astuce, c'est la seule façon d'avoir la réponse : le chemin le plus rapide est celui qui répond le premier, par définition, et il n'y a rien à interpréter. Les autres tentatives sont abandonnées dès qu'il y a un gagnant.

**Le journal dit qui a gagné et en combien de temps**, parce que le jour où quelqu'un se demandera par où passe sa session, c'est cette ligne qui répondra : `192.168.1.20:47000 answered first, after 3 ms`.

**Ce que ça règle au-delà du VPN.** Toute machine avec une deuxième carte, un adaptateur virtuel, une machine virtuelle ou un réseau maillé était exposée au même tirage, et le perdait silencieusement une fois sur deux. Le symptôme n'était pas une panne mais une session simplement moins bonne, ce qui est le genre de défaut que personne ne signale et que tout le monde subit.

## D84. La course n'a servi à rien parce qu'il n'y avait qu'un concurrent (2026-08-28, pendant M4)

**Le relevé, et il tient en une ligne.** Sur la machine qui appelle, au moment d'ouvrir la session :

```
opening a way to 192.168.2.20:47000, expecting 0829cc7e...
```

**Cette phrase-là n'est écrite que dans un seul cas : quand il n'y a qu'une adresse à essayer.** La course décidée en [D83](#d83-on-ne-devine-pas-par-où-passer-on-essaie-2026-08-28-pendant-m4) écrit une autre phrase, qui nomme les adresses en lice. Elle n'a jamais eu lieu. Les chiffres du client le confirment sans discuter : `Average network latency: 59 ms`, inchangé.

**Pourquoi une seule.** La machine d'en face a quatre adresses, son propre journal les nomme toutes. Celle qui appelle n'en connaissait qu'une, et il n'y avait rien à garder en plus : sur cette machine, la découverte par annonce mDNS ne passe pas, et l'autre chemin de découverte, celui qui appelle directement, **n'apprenait qu'une adresse par nature**. Celle d'où la réponse est arrivée. C'est-à-dire celle où la question avait été envoyée : on redécouvrait ce qu'on savait déjà.

**Le défaut n'était donc pas dans le rangement, il était dans ce qui se dit.** Une machine qui se présente disait son port, son empreinte et son nom. Elle ne disait pas où elle répond. Une machine à quatre cartes répond sur celle que sa table de routage a choisie et se tait sur les trois autres ; celle qui l'écoute connaît une porte sur quatre, n'a aucun moyen de deviner les autres, et ouvre toutes ses sessions par celle dont on lui a parlé.

**Décision : un ordinateur qui se présente nomme toutes les adresses auxquelles il répond.** C'est ce que l'annonce mDNS a toujours fait ; c'est désormais aussi ce que dit l'appel direct, qui est le chemin qui marche quand mDNS ne passe pas. Huit adresses au plus, parce que chacune est une porte de plus à essayer et que la ligne doit tenir dans un seul petit datagramme.

**Ce que ça oblige à changer d'autre.** Le numéro de version de ce dialogue passe de 1 à 2. Deux versions différentes ne se parlent plus au lieu de se mécomprendre : lue à l'ancienne, la nouvelle ligne prendrait la liste d'adresses pour une empreinte et l'empreinte pour un nom, ce qui est exactement le genre d'accord faux qu'un numéro de version existe pour empêcher.

**Et le journal dit enfin ce qu'il fallait.** `PC-VICTOR at 192.168.2.20, also answering at 192.168.1.20, 10.141.87.37` : la ligne qui manquait, celle qui dit qu'il y avait un choix à faire.

**La leçon, et c'est la deuxième fois cette semaine.** Une correction qui repose sur une donnée doit se demander d'où vient cette donnée. La course était juste, son entrée était vide, et rien dans le code ne disait qu'une liste d'adresses pouvait n'en contenir qu'une pour une raison structurelle.

## D85. Une décision écrite n'est pas une décision appliquée (2026-08-28, pendant M4)

**Le relevé.** Sur la machine hôte, la ligne que [D82](#d82-un-service-na-pas-de-bureau-et-on-ne-range-pas-un-écran-pendant-que-le-moteur-remet-les-autres-2026-08-28-pendant-m4) déclarait réglée, mot pour mot :

```
the virtual screen was woken but has not joined the desktop after 5000 ms
```

**Le diagnostic de D82 était bon, sa correction n'a jamais été écrite.** Le texte annonçait que le comptage passerait par la configuration d'affichage du système. Le code, lui, comptait toujours les périphériques d'affichage du programme, c'est-à-dire la question aveugle depuis un service. Seule une ligne de dépendance avait bougé, sans que rien ne l'utilise. Cinq secondes perdues à chaque ouverture de session, sur un écran parfaitement réveillé.

**Et la réponse annoncée n'était pas la bonne non plus.** Toutes les questions d'affichage de Windows passent par le poste de travail de celui qui demande, la configuration d'affichage comprise. Un service n'en a pas. Choisir cette voie, c'était remplacer une question aveugle par une autre en espérant.

**Ce dont nous avons la preuve, en revanche**, c'est que les périphériques répondent depuis le service : c'est déjà comme ça que l'écran virtuel est trouvé, réveillé, interrogé et endormi, et ces opérations-là marchent. Un périphérique appartient à la machine, pas à une session.

**Décision : les écrans se comptent au périphérique.** Un écran qui se réveille, c'est un moniteur qui arrive dans la liste des moniteurs de la machine, et cette liste-là répond de partout. C'est la même mesure pour les deux attentes qui en dépendent : celle qui attend qu'un écran devienne un écran, et celle qui attend que le bureau cesse de bouger avant de ranger le nôtre.

**La règle qui manquait.** Une décision qui décrit un changement de code se relit contre le code. Écrite mais pas appliquée, elle est pire qu'absente : elle raye le défaut de la liste.

## D86. Une taille qu'on ne peut plus changer se prend sur le plancher, pas sur le plafond (2026-08-28, pendant M4)

**Le mot qui a tout débloqué.** « Dès que la session est établie, au bout de deux secondes, elle se fige totalement. » Pas une coupure : un **gel**. La connexion tient, la fenêtre répond, le clavier part, et l'image s'arrête net.

**Ce que ça élimine d'un coup.** Une connexion perdue coupe tout et laisse une raison derrière elle. Un gel avec la connexion vivante veut dire que ce qui passe par les canaux fiables continue de passer et que ce qui passe par les datagrammes ne passe plus. Chez nous, les canaux fiables portent le contrôle et le RTSP ; les datagrammes portent la vidéo et le son. Le journal du moteur client le dit sans ambiguïté : quelques images décodées, puis plus rien, et le contrôle encore debout quinze secondes plus tard.

**Le mécanisme, vérifié dans le transport et pas supposé.** Le transport part d'un paquet prudent et sonde vers le haut. Quand les gros paquets commencent à disparaître, il conclut que le chemin ne les porte plus et **retombe d'un coup au plus petit paquet que QUIC impose à tout chemin**, puis attend une minute avant de resonder. Cette bascule prend une seconde ou deux, et elle arrive exactement sur les chemins où elle compte : un tunnel privé porté à l'intérieur d'un autre, où la première sonde passe et où plus rien ne passe une fois la vidéo lancée.

**Et le moteur ne peut pas suivre.** On lui dit une taille de paquet une fois, à son démarrage, et il la garde toute la session. Nous la calculions sur la mesure du moment : 1290 octets. À la seconde où le transport retombait au plancher, **chaque paquet vidéo devenait trop gros pour être envoyé**, et chacun était jeté. En silence.

**Décision : la taille demandée au moteur se calcule sur ce que le chemin ne peut plus cesser d'offrir, pas sur ce qu'il offre à l'instant.** Une valeur qu'on ne pourra plus corriger se prend au pire cas, c'est la seule lecture qui vaille quelque chose. Le surcoût mesuré est de 1101 octets par paquet au lieu de 1290, soit quinze pour cent de paquets en plus pour la même image, et ce que ça achète est une session que le chemin ne peut plus tuer en se rétrécissant sous elle. Le plancher garanti n'est pas un chiffre choisi par nous : c'est celui en dessous duquel une connexion QUIC ne peut pas exister du tout.

**Effet de bord agréable** : les deux secondes d'attente qui servaient à laisser la découverte se faire disparaissent de l'ouverture de chaque session.

**Et la vraie faute, celle qui a coûté quatre jours : le silence.** Le tunnel jette des paquets à deux endroits, et les deux étaient muets. Un paquet trop gros pour le chemin, jeté plutôt que découpé ; et la file d'envoi qui déborde, où le transport sacrifie les plus anciens. Aucun des deux ne termine la session, **et c'est précisément pour ça qu'il faut les dire** : une session qui meurt laisse une raison, une session qui se tait ne laisse rien. Les deux comptes existaient en mémoire depuis le début et personne ne les lisait. Ils sont écrits dans le journal maintenant, une fois par voie et par espèce, avec la place qui reste sur le chemin et le nombre de fois où il s'est rétréci.

**La règle.** Un endroit du produit qui jette quelque chose sans le dire est un défaut à part entière, même quand jeter est la bonne décision. Ce qui se perd en silence finit par se payer en journées.

## D87. La longueur de la route se dit, parce qu'elle change en cours de session (2026-08-28, pendant M4)

**Le relevé, et il vient de l'usage.** Le gel est réglé ([D86](#d86-une-taille-quon-ne-peut-plus-changer-se-prend-sur-le-plancher-pas-sur-le-plafond-2026-08-28-pendant-m4)). Reste ceci : « le ping est multiplié par au moins deux quand je réactive le VPN commercial sur la machine hôte ».

**Ce que notre code fait, et il ne fait rien d'autre.** La session est ouverte vers une adresse du réseau privé maillé de son propriétaire, et elle y reste : nous remettons un paquet au système pour cette adresse-là, avant comme après. Ce qui a bougé n'est pas notre destination, c'est la route que prennent les paquets **du maillage lui-même** une fois qu'un autre VPN a pris la route par défaut de la machine. Le maillage part alors faire un détour avant de sortir. La destination est identique, le trajet a doublé.

**Ce n'est donc pas un défaut du produit, et ce n'en est pas moins un défaut du produit.** Nous ne choisissons pas cette route et nous ne pouvons pas la choisir. Mais la session a doublé de longueur pendant qu'elle tournait, et **rien nulle part ne l'a dit** : le seul endroit où ça se voyait était un compteur dans une fenêtre de statistiques que personne n'a ouverte. C'est la même faute que celle du paquet jeté en silence, une semaine plus tôt, sous une autre forme.

**Décision : la longueur de la route est écrite à l'ouverture de chaque voie, et réécrite chaque fois qu'elle double ou qu'elle est divisée par deux.** Pas à chaque lecture : un réseau respire, et un journal qui rapporte la respiration ne rapporte rien. Et pas en dessous de cinq millisecondes, parce que sur un câble la route passe d'un tiers de milliseconde à une milliseconde sans que personne ne sente quoi que ce soit.

**La règle, générale.** Ce que le produit ne peut pas corriger, il doit au moins le dire. Une dégradation invisible coûte plus cher qu'une panne, parce qu'une panne se raconte et qu'une dégradation se subit.

## D88. Le même sommeil en aveugle, un cran plus haut (2026-08-28, pendant M4)

**Le relevé, obtenu parce qu'on l'a enfin mesuré.** L'image se fige une à deux secondes au verrouillage de l'ordinateur d'en face. Le chemin du verrouillage a été chronométré des deux côtés ([R55](testing/M4-PROTOCOLE.md)), et notre moitié est hors de cause : soixante et une millisecondes, puis quarante-neuf. Le moteur, lui, dit ceci :

```
Capture reinitialized after 702ms (92ms waiting for the encoders to let the display go, 610ms finding it again)
Capture reinitialized after 489ms (61ms ..., 428ms finding it again)
Capture reinitialized after 486ms (30ms ..., 456ms finding it again)
```

**Trois réinitialisations pour un seul verrouillage, et toujours la même moitié qui coûte.** Retrouver l'écran prend quatre cent vingt-huit à six cent dix millisecondes ; l'attente des encodeurs, trente à quatre-vingt-douze.

**Et l'arithmétique est lisible à l'œil nu.** Le moteur redemandait l'écran deux fois, avec deux cents millisecondes de sommeil entre les deux : quatre cents millisecondes de sommeil pur, et vingt-huit de travail réel dans le cas à quatre cent vingt-huit.

**C'est exactement le défaut corrigé par [P-S4](../patches/MANIFEST.md), une copie plus haut, et manquée.** P-S4 a réparé trois copies du motif dans le fichier de la duplication d'écran. Il y en avait une quatrième dans la boucle de capture, sur l'écran lui-même, et elle n'a pas été cherchée.

**Décision : on redemande l'écran au lieu de dormir dessus**, toutes les vingt-cinq millisecondes jusqu'à cinq cents. Vingt-cinq et non cinq comme un cran plus bas : construire un écran n'est pas gratuit, c'est la raison d'être du sommeil d'origine, et tourner à vide dessus serait remplacer un défaut par un autre.

**La leçon, et elle est de méthode.** Un défaut corrigé à un endroit se cherche partout ailleurs dans la même forme, tout de suite, dans le même lot. « Le même motif était écrit trois fois dans le même fichier » aurait dû être une question et pas une conclusion : trois fois dans ce fichier-là, et combien dans les autres.

**Et ce qui l'a rendu trouvable en une soirée** : le chronomètre posé la veille sur le verrouillage. La ligne du moteur ne disait pas seulement « ça a pris sept cents millisecondes », elle disait laquelle des deux moitiés les avait prises. Sans cette séparation, le relevé aurait désigné le moteur sans désigner l'endroit.

## D89. Une dette qu'on ne peut pas payer n'est pas une dette, c'est un piège (2026-08-29, pendant M4)

**Le relevé, et il est sans appel.** « Quand je lance ZyrDesk, ça me fout en l'air mes paramétrages d'écran par défaut, c'est insupportable de devoir tout refaire à chaque fois. » Dans le journal du moteur, à chacun de ses démarrages :

```
Trying to revert applied display device settings. API is available: true
Error: Device {5eb52002-...} does not exist in the available path source data!
Error: Failed to change topology to: [["{5eb52002-...}"]]
Warning: Failed to revert display device configuration (will retry once devices are added
or removed). Enabling all of the available devices:
  ["{7db8b83a-...} - SAMSUNG", "{a1676a5f-...} - U28G2G6B", "{aed131a5-...} - U28G2G6B"]
```

**Ce numéro-là est celui de notre écran virtuel.** Le moteur garde l'arrangement d'écrans qu'il a trouvé avant qu'une session ne le change, et il le remet à chacune de ses vies jusqu'à y arriver. C'est juste, et c'est exactement le seul cas où ça ne peut pas marcher.

**Notre écran virtuel dort entre les sessions.** Un arrangement qui le nomme nomme donc un écran qui n'existe pas au moment où le moteur essaie. L'essai échoue, et ce que le moteur fait quand il échoue est **rallumer tous les écrans qu'il trouve**. Puis il garde l'arrangement et recommence au démarrage suivant. Et à tous les suivants. L'écran que son propriétaire avait éteint se rallumait à chaque lancement du produit, pour toujours, sans rien pour briser le cercle.

**Et le moteur ne peut rien y comprendre.** Il n'a aucun moyen de distinguer un écran parti d'un écran endormi, ni la moindre raison de soupçonner que l'un des deux va revenir. Ce côté-ci le sait, puisque c'est lui qui l'endort.

**Décision : au démarrage du service, un arrangement qui nomme notre écran virtuel est jeté.** Au démarrage et nulle part ailleurs : c'est le seul instant où aucune session ne peut être en cours, donc le seul où un arrangement en attente vient forcément d'une exécution qui ne s'est pas terminée.

**Et seulement celui-là.** Un arrangement qui ne nomme que de vrais écrans est une vraie dette envers une vraie personne : il est laissé exactement où il est.

**L'autre moitié, dans le même lot.** L'écran virtuel laissé allumé par une exécution interrompue était rangé au démarrage du service, **juste avant** que le moteur ne démarre. C'était lui retirer un périphérique d'affichage une seconde avant qu'il n'essaie de remettre un arrangement qui le nomme, et c'était en même temps l'événement qui le fait réessayer, puisqu'il réessaie à chaque ajout ou retrait de périphérique. Il est rangé après, une fois que le moteur a dit ce qu'il avait à dire, et le rangement attend déjà que le bureau cesse de changer avant de toucher à quoi que ce soit.

**La règle.** Quand un moteur tient une promesse qu'il ne pourra jamais honorer, ce n'est pas à lui de s'en apercevoir : c'est à celui qui a créé la condition. Nous endormons cet écran, donc c'est nous qui savons qu'un arrangement qui le nomme est mort-né.

## D90. Un écran se décrit par sa taille et par la taille de ce qu'on y écrit (2026-08-29, pendant M4)

**Le relevé.** « Je suis en mode résolution client, il a bien mis la résolution mais pas le scaling : je suis à 125 % sur mon portable et du coup l'écran n'est pas scalé. » La session portait 1920x1200, l'écran virtuel naissait en 1920x1200, et tout ce qui était écrit dessus arrivait deux fois plus petit qu'à la maison.

**Une taille toute seule ne décrit pas un écran.** Le même panneau à la même définition écrit un texte deux fois plus petit à cent pour cent qu'à deux cents. « La résolution du client » promet le bureau de la personne qui regarde, et son bureau c'est autant l'agrandissement que le nombre de pixels : la moitié qui manquait était la moitié qu'on voit.

**Le moteur hôte n'a rien pour ça.** Ses options d'écran couvrent la définition, la fréquence, le HDR et l'arrangement des écrans, et s'arrêtent là. Il n'y a pas de réglage à lui passer, donc rien à demander en amont : c'est ZyrDesk qui pose l'agrandissement, sur l'écran qu'il a lui-même fait pousser.

**Windows ne publie qu'un seul chemin pour le faire**, et c'est un message privé sur l'appel qui lit la configuration d'affichage. Sa propre page de paramètres l'utilise, tous les outils qui déplacent ce chiffre l'utilisent, et il n'a pas bougé depuis Windows 8.1. Il se demande par numéro et non par nom, il parle en pas le long de la liste que Windows offre plutôt qu'en pour cent, et il compte ces pas depuis celui que Windows recommande pour cet écran-là. Les trois sont écrits dans le fichier qui l'appelle, avec ce qu'ils veulent dire.

**Décision : l'agrandissement voyage collé à la taille, dans une seule valeur.** Séparés, les deux dérivent au premier changement, et un écran qui a l'un sans l'autre est le bureau de quelqu'un d'autre à la bonne résolution. La demande d'écran qui traverse le tunnel porte donc « largeur x hauteur @ agrandissement », d'un bout à l'autre.

**Zéro veut dire « aucun demandé », et prend ce que Windows recommande.** Deux cas le disent : une session qui n'a pas su mesurer l'écran qu'elle regarde, et une session qui a demandé une taille à la main. Cette taille n'est l'écran de personne, il n'y a donc rien à copier, et un agrandissement pris sur un autre panneau vaut moins que la recommandation de Windows. C'est posé à chaque réveil et pas seulement quand un chiffre est nommé : cet écran n'appartient qu'aux sessions, le laisser là où la session précédente l'a mis serait une machine qui se souvient du bureau d'une autre.

**Et « résolution de l'hôte » ne touche toujours à rien**, agrandissement compris : aucun écran n'est demandé du tout dans ce cas, ce qui est exactement ce que cette entrée promet.

**Où ça tourne, et pourquoi ce détour.** Tout ce que Windows dit de l'arrangement des écrans est répondu pour le poste de travail de celui qui demande, et un service siège sur un poste sans le moindre écran : depuis là, il n'y a rien à agrandir. Le service envoie donc cette course dans la session qui tient l'écran, exactement comme celle qui lève l'écran de verrouillage et celle qui coupe les enceintes. C'est la quatrième, et la forme était déjà là.

**Et ça ne fait jamais échouer une session.** Une session sur un écran écrit à la mauvaise taille reste une session ; une session refusée pour ça n'en est plus une. Ce qui s'est passé part dans le journal de l'hôte, en une phrase, et la session continue.

## D91. On ne touche pas aux écrans de quelqu'un, on lui rend son bureau (2026-08-29, pendant M4)

**Le relevé, et il annule une partie de [D77](#d77-lécran-virtuel-dort-entre-les-sessions-2026-08-27-pendant-m4).** « Il m'a coupé mes écrans physiques pour s'afficher sur un seul côté client, c'est pas ce que je veux, faut qu'il laisse les écrans physiques comme ils sont. Là actuellement ZyrDesk désactive mes écrans, c'est pas bon. » Trois écrans 4K éteints pour qu'un seul porte une image de 1920x1200, et une télé rallumée à chaque démarrage du service.

**Ce qu'on avait construit, et pourquoi c'était trop.** L'écran virtuel résolvait un vrai problème : servir une image plus grande que l'écran de l'hôte sans déformer, et sans déranger la personne assise devant. Mais pour que le bureau se déplace dessus, il fallait éteindre les autres, et c'est cette moitié-là qui est insupportable. On avait résolu un problème de netteté en en créant un plus grand.

**Décision : une session règle la taille de l'écran principal de l'hôte, et rien d'autre ne bouge.** Rien n'est éteint, rien ne change de place, rien ne pousse. C'est ce que font les bureaux distants qui ne fabriquent pas d'écran, et c'est ce que Victor demande explicitement en le comparant à ce qu'il connaît.

**L'écran virtuel garde le seul usage pour lequel il est réellement bon** : une machine qui n'a aucun écran branché, dans un placard, où il est la seule chose à filmer. C'est décidé au démarrage du moteur, qui est le seul moment où il lit quel écran filmer, et il est réveillé depuis le service parce que démarrer un périphérique d'affichage demande les droits administrateur.

**Le moteur ne s'occupe plus des écrans du tout, et c'est la moitié qui compte.** Il sait le faire et le faisait : cinq lignes de sa configuration lui demandaient de poser la taille, d'éteindre le reste et de tout remettre à la fin. Il remet un arrangement relevé à son propre démarrage, il abandonne dès que quelque chose d'autre a bougé un écran entre-temps, et **ce qu'il fait quand il abandonne est rallumer tous les écrans qu'il trouve**. C'est exactement ce qu'on lisait dans les journaux de Victor. Ces cinq lignes sont parties.

**C'est donc le produit qui promet, et qui tient.** Avant qu'une session ne touche à quoi que ce soit, tout le bureau est écrit sur le disque : pour chaque écran, allumé ou éteint, sa place par rapport aux autres, sa taille, sa cadence, son agrandissement, son orientation, et lequel est le principal. À la fin, tout est remis, écrans éteints compris. Une ligne par écran, lisible à l'oeil : ce fichier est ce qu'on ouvre quand un bureau est revenu de travers.

**Et il survit à la machine.** La note est écrite avant de toucher au bureau et effacée seulement une fois tout remis, donc elle survit au service, et c'est tout l'intérêt : les sessions qui laissent un bureau derrière elles sont celles dont l'ordinateur a été fermé, débranché ou a planté, et celles-là ne disent rien à personne. Elle est relue au démarrage du moteur et honorée là.

**Un bureau et une dalle sont deux tailles, et Windows le sait depuis longtemps.** Le relevé sur le portable de Victor : sa carte graphique n'offre réellement rien au-delà de sa dalle, la liste s'arrête à 1920x1200, et pourtant le produit de référence lui met un bureau 3840x2160, capture d'écran à l'appui. Il ne demande pas la même chose que nous. **L'ancienne interface d'affichage ne connaît qu'une taille par écran, et cette taille est le signal envoyé à la dalle** : elle s'arrête donc là où la dalle s'arrête. La moderne sépare les deux, le bureau a une taille, la dalle en a une autre, et la carte graphique réduit le premier dans la seconde. Un portable dessine alors un vrai bureau 4K, que son propriétaire voit en petit avec des bandes là où les formats diffèrent.

**Décision : c'est la seconde tentative, jamais la première.** Un écran qui offre la taille demandée est réglé par l'ancien appel, qui est simple, éprouvé et porte déjà toutes les sessions du produit. La moderne ne sert qu'à l'écran qui ne l'offre pas, où le choix est entre un bureau réduit et une image floue. Le chemin qui marche n'est pas touché, et c'est délibéré.

**Deux choses qu'on ne devine pas en lisant la documentation.** Les deux appels doivent être prévenus qu'un bureau peut différer de sa dalle, sans quoi ils décrivent un monde où les deux tailles sont égales ; et l'indice qui dit où un écran range sa taille cesse alors d'être un nombre pour devenir deux moitiés, dont seule la haute compte. Lire le mot entier nomme un écran qui n'a rien à voir. Windows garde par ailleurs, **par écran**, un interrupteur qui refuse tout bureau plus grand que la dalle, et il faut le lever : c'est la différence entre marcher et ne pas marcher, et c'est ce qui produit la boîte « la résolution choisie n'est pas prise en charge ».

**On demande à Windows un mode qu'il offre, on n'en fabrique pas un.** Le refus qui a lancé tout ça, « that screen does not have that size » sur un portable à qui on demandait 3840x2160, ne venait pas de l'écran : il venait de nous. Un mode d'affichage construit ici à partir d'une largeur et d'une hauteur ne porte ni profondeur de couleur ni fréquence, et Windows le compare à ce que le pilote offre. La bonne façon est de **lire la liste** des modes de l'écran, d'y prendre celui qui a la taille voulue, et de le poser tel quel. La fréquence courante l'emporte, puis la plus rapide : une session n'a pas à faire tomber en soixante hertz un écran qui en fait cent quarante-quatre.

**Et il y a deux listes, pas une.** La première est ce que le moniteur dit de lui-même, et elle s'arrête à la taille de la dalle. La seconde, qu'il faut demander explicitement, est ce que la carte graphique sait réellement produire, et sur presque tous les portables elle contient des tailles plus grandes que la dalle, dessinées en entier puis réduites dedans. C'est cette seconde liste qui permet à un portable 1920x1200 de servir un bureau 4K, et c'est exactement la capacité pour laquelle on avait fait pousser un écran virtuel entier. Elle était là depuis le début.

**Quand la taille n'y est vraiment pas, le journal dit ce que l'écran offre.** Huit tailles, les plus grandes d'abord. C'est la question que se pose la personne qui lit : est-ce que ce que j'ai demandé était déraisonnable pour cette machine.

**Un agrandissement appartient à une taille, et pas à une session.** Le relevé qui suit, dans l'autre sens : depuis un écran 4K à 175 % vers un portable 1920x1200, l'hôte refuse la taille, garde la sienne, et prenait quand même les 175 %. Un agrandissement demandé au nom d'une taille qui n'a pas été obtenue n'appartient plus à rien : il n'est donc posé que si la taille est réellement là, et la taille est relue plutôt que supposée. Et il fait partie de ce qui est remis, au même titre que la taille : une session qui n'avait changé que lui ne remettait rien du tout, puisque rien n'avait changé de taille.

**« Résolution de l'hôte » veut dire le bureau de son propriétaire, pas celui que la session d'avant a laissé.** Le relevé : passer une session en cours de « Résolution du client » à « Résolution de l'hôte » laissait l'hôte 4K en 1920x1200 pour le reste de la soirée. Basculer ferme la voie qui portait la taille et en ouvre une autre dans la même seconde ; entre les deux, plus personne ne regarde, mais la remise en place tourne sur le fil qui tient le moteur et n'a pas encore eu son tour. La session suivante demandait alors l'écran de l'hôte et recevait ce que la précédente avait posé. Une session qui ne nomme aucune taille rend donc le bureau elle-même avant de répondre, et elle ne le fait que si personne d'autre ne regarde : une autre session en cours est servie à la taille qu'elle a demandée, et la lui retirer est précisément la chose que tout ceci interdit.

**Et le basculement en cours de session est le moment fragile, pas le cas rare.** C'est ce que Victor fait le plus souvent, et c'est là que ça cassait : le rendu de bureau n'était fait que si aucune autre session n'était ouverte, or une session qui se ferme et la suivante qui s'ouvre dans la même seconde sont comptées ensemble tant que la première n'a pas fini de sortir. Cela donnait un tirage au sort, les mêmes trois clics marchant un soir et ne faisant rien le lendemain. Une session qui demande l'écran de l'hôte l'obtient donc maintenant sans condition : ce que cela coûte à un second spectateur est une image qui change de taille, contre un premier spectateur servi sur le mauvais écran. Que les deux puissent se chevaucher est O1, encore ouverte.

**Le service cesse enfin d'être aveugle sur les écrans.** Tout ce que Windows dit de l'arrangement des écrans est répondu pour le poste de travail de celui qui demande, et un service siège sur un poste qui n'en a aucun. Interrogé sur ce qu'il montrait, l'hôte répondait qu'il ne savait pas mesurer son propre écran, et la session gardait la taille qu'elle avait supposée : c'est de là que venait un client en 1920x1200 persuadé qu'un hôte en 3840x2160 lui montrait du 1920x1200. La session qui tient l'écran écrit ce qu'elle voit, le service le lit. C'est la quatrième course qu'on envoie là-bas, après le verrouillage, les enceintes et l'agrandissement.

## D92. Un agrandissement n'est pas un pourcentage, c'est un pas compté depuis une recommandation qui bouge (2026-08-29, pendant M4)

**Le relevé, et il a fallu quatre essais pour en venir à bout.** « Le PC portable reste à 100 %, il ne revient pas à 125 %. » La taille revenait bien, l'agrandissement non, et le journal n'avait qu'une seule chose à dire : cet écran ne répond pas. Il disait vrai, et c'était la mauvaise question.

**Ce que Windows garde n'est pas ce qu'il montre.** La page des paramètres affiche « 125 % », mais ce qui est réellement écrit pour l'écran est un **pas** le long d'une liste fixe, compté depuis celui que Windows recommande **pour cet écran à la taille qu'il a en ce moment**. Changer la taille du bureau déplace la recommandation : le pas n'a pas bougé, ce qu'il veut dire a changé. C'est ainsi qu'un écran 4K à 175 % passé en 1920x1200 se retrouve à 125 % sans que rien n'ait été écrit dessus, et qu'il revient à 175 % tout seul quand le bureau rentre à la maison.

**Le piège, lui, n'a rien d'accidentel.** Poser 175 % pendant que le bureau est en 3840x2160, puis ramener ce bureau à 1920x1200, laisse l'écran sur un pas qui n'est plus dans la liste annoncée. Le journal a fini par le dire mot pour mot : « il est au pas -2 d'une liste comptée depuis le pas 1, qui va de -1 à 3 ». Un pas hors de la liste ne vaut aucun pourcentage, et l'écran interrogé ne répond plus rien du tout.

**De là partait un cercle dont on ne sort pas tout seul.** Un écran qu'on ne peut plus lire ne met rien dans le relevé fait avant la session suivante ; ce qui n'est pas relevé n'est pas remis ; donc il reste dans cet état, indéfiniment. La seule chose qui en sortait un portable était d'ouvrir les paramètres d'affichage à la main. Deux choses cassent ce cercle. Un pas qui ne veut plus rien dire n'est pas une raison d'abandonner, c'est le seul cas où écrire sans lire est exactement juste ; et l'agrandissement est remis pour **tout écran allumé**, pas seulement pour ceux dont la taille est revenue de travers.

**Un troisième oubli tenait à la même famille.** Les appels qui décrivent les écrans doivent être prévenus qu'un bureau peut différer de sa dalle, sans quoi ils ne savent pas décrire un écran dans cet état et répondent que cette machine n'a aucun écran. Un portable dont le bureau avait été agrandi pour une session n'était donc plus trouvé du tout : ni son agrandissement remis, ni son bureau compté comme rendu.

**Décision : ce qu'on remet est l'agrandissement de la personne, jamais un défaut.** Victor l'a posé en une phrase : « si ton code c'est juste se baser sur la recommandation de Windows ça me convient pas, il faut que ça reprenne le scaling d'avant la session, si des users n'utilisent pas le scaling recommandé après ils sont aussi dans la merde. » C'est exactement le contraire de ce que le code faisait alors, et c'est lui qui a raison.

**Donc une mémoire, et elle survit à tout.** Un fichier à côté du relevé, `data/screen/screen-scales.txt`, une ligne par écran désigné par l'identité qui survit à un redémarrage et non par sa place dans la liste. Il retient le dernier agrandissement qui a pu être lu, il est mis à jour dès qu'il change, et il n'est relu que pour un écran qui refuse de répondre. La recommandation de Windows existe toujours, mais elle est descendue au tout dernier rang : elle ne sert plus qu'à un écran jamais lu une seule fois, c'est-à-dire à une machine où ce fichier n'existe pas encore.

**Et cette mémoire n'écoute que le propriétaire.** Elle n'est mise à jour que tant que le relevé d'avant session n'existe pas, c'est-à-dire tant que le bureau est encore celui de son propriétaire. Dès qu'une session le tient, ce que les écrans dessinent est l'oeuvre de cette session : le retenir reviendrait à servir, à la prochaine session incapable de lire un écran, l'agrandissement qu'un inconnu avait demandé.

## D93. On nomme toujours l'écran que le moteur filme (2026-08-30, pendant M4)

**Le relevé.** « Ça change bien côté physique mais côté client non, et en plus il m'affiche mon écran de gauche alors qu'avant de switcher de mode de résolution j'étais sur l'écran principal. » L'écran physique de l'hôte prenait bien la taille demandée et la rendait bien à la fin ; ce que le client recevait était l'autre écran, aplati dans la taille demandée.

**Le moteur n'était jamais dit quel écran filmer, et ce n'était pas un oubli anodin.** Sans nom dans sa configuration, il filme celui que la carte graphique énumère en premier, ce qui n'est déjà pas l'écran principal sur toutes les machines. Pire, il reprend le premier écran qui répond chaque fois qu'il doit recommencer à filmer, et il doit recommencer précisément quand on change une définition. Or **un écran dont on change la définition disparaît de cette énumération pendant tout le changement** : celui que la session venait de régler était exactement celui que le moteur laissait tomber, au profit du voisin, pour le reste de la session.

**Décision : l'écran filmé est nommé, sur toute machine.** L'écran principal de l'hôte quand la machine a des écrans, celui qu'elle fait pousser quand elle n'en a aucun. C'est la même mécanique dans les deux cas, et elle existait déjà pour le second : le moteur est la seule chose qui sache nommer un écran d'une façon que sa propre configuration accepte, donc son nom est **lu dans son journal** et jamais recalculé, écrit à côté du service, et le moteur redémarre une fois quand ce nom change. Il ne lit ce réglage qu'à son démarrage.

**Et la moitié qui reste est dans le moteur.** Nommer l'écran ne suffit pas tant que n'importe quel autre fait l'affaire au moment où il manque. Les deux boucles de reprise du moteur prenaient le premier écran qui répondait ; elles redemandent maintenant l'écran nommé pendant trois secondes avant de se rabattre, ce qui est long devant un changement de définition et court devant un écran vraiment débranché. C'est le complément de P-S5, dans la fonction que P-S5 avait déjà corrigée à moitié, et ce n'est toujours pas une fonctionnalité ZyrDesk : c'est un défaut qui touche tout bureau distant servi par ce moteur.

## D94. Un « oui » de Windows sur l'affichage se relit, il ne se croit pas (2026-08-30, pendant M4)

**Le relevé.** Sur un troisième ordinateur, écran 1920x1080, une session en résolution du client demande 1920x1200. Le journal écrit coup sur coup deux phrases qui se contredisent : « `\\.\DISPLAY1` dessine un bureau 1920x1200 réduit dans sa dalle », puis « `\\.\DISPLAY1` ne sait pas dessiner 1920x1200, donc il garde sa taille ». La seconde est la vraie. Windows avait répondu « c'est fait » sans rien faire.

**Deux causes, et la première est la nôtre.** L'interrupteur qui autorise un bureau plus grand que la dalle se pose écran par écran, et ce qu'un chemin d'affichage dit de lui-même est calculé **au moment où on le lit**. On le lisait avant de poser l'interrupteur : le chemin ne portait donc pas la marque qui autorise un bureau différent de sa dalle, et toute la demande était écrite dans des termes que Windows ignore poliment. Sur le portable, où l'interrupteur était déjà posé, cela ne se voyait pas. L'interrupteur est maintenant posé d'abord, et le bureau relu ensuite.

**La seconde est un mot de trop dans la demande.** On disait à Windows qu'il avait le droit d'ajuster ce qu'on lui demandait, et ce qu'il fait d'une demande qu'il ne peut pas satisfaire du tout est répondre « oui » en n'ajustant rien. On demande maintenant **exactement**, ce qui l'oblige à faire ou à dire pourquoi, et l'autorisation d'ajuster n'est donnée qu'en second recours, sur une demande déjà refusée telle quelle.

**Décision : sur cet appel, on relit toujours.** Ce que la fonction annonce est ce que l'écran dessine après coup, jamais ce qu'on lui a demandé. Une taille qui n'a pas été prise le dit avec les deux chiffres, et le journal nomme la raison : un écran qui ne sait pas porter de bureau différent de sa dalle, un chemin qui ne porte pas le bloc décrivant où le bureau se pose, ou, quand la demande portait tout ce que Windows réclame, une carte graphique qui ne dessine rien de plus grand que la dalle sur cette sortie. C'est la différence entre « cette machine ne peut pas » et « on a mal demandé », et c'est la première question de qui lit cette ligne.

**Et les deux corrections faites, la réponse est la troisième.** Sur ce PC, le chemin porte bien la marque et bien le bloc, la demande est faite exactement, et Windows répond oui en laissant l'écran où il est. Les deux machines qui marchent ont une carte Intel et une dalle interne ; celle qui ne marche pas a une carte d'un autre fabricant et un écran externe, dont la liste de modes ne contient rien au-delà de la dalle. Un bureau plus grand que la dalle n'est donc pas une chose qu'on obtient partout, et ce n'est pas la demande qui décide.

## D95. L'écran virtuel revient, en dernier recours et sans rien éteindre (2026-08-30, pendant M4)

**Le relevé, et il ferme la question de [D94](#d94-un-oui-de-windows-sur-laffichage-se-relit-il-ne-se-croit-pas).** Un PC dont la carte graphique ne dessine aucun bureau plus grand que sa dalle, quelle que soit la forme demandée : essai fait depuis un client 16:10 puis depuis un client 16:9, même refus. Sur cette machine, résolution de l'hôte et résolution du client donnaient la même image, et rien dans notre code ne pouvait y changer quoi que ce soit.

**Le mur est réel et il n'est pas le nôtre.** Pour qu'un client reçoive un bureau plus grand, il faut que le bureau de l'hôte soit plus grand ; si sa dalle ne sait pas l'afficher, la personne assise devant ne peut pas le voir. Le produit de référence a le même mur et s'en sort de la même façon : là où il ne peut pas étirer la dalle, il pose un écran que personne ne regarde.

**Décision : la machine qui ne peut pas est filmée sur l'écran qu'elle fait pousser.** C'est le second usage de cet écran, à côté de celui de [D91](#d91-on-ne-touche-pas-aux-écrans-de-quelquun-on-lui-rend-son-bureau) qui le réservait à la machine sans aucun écran branché.

**Et pendant cette session, c'est le seul écran de la machine.** Premier essai : les écrans physiques restaient allumés, personne n'éteignait rien, et le résultat a été jugé en trois mots. « On se retrouve avec 2 écrans et c'est à chier. » Il avait raison, et la raison est mécanique : un écran laissé allumé à côté n'est pas un écran neutre, c'est la seconde moitié d'un bureau que personne ne voit. Les fenêtres y atterrissent et disparaissent de la session, le pointeur sort par le bord de l'image et se perd, Windows range tout à cheval sur les deux. **Vu de loin, une machine à un écran doit ressembler à une machine à un écran**, quoi qu'il ait fallu faire ici pour y arriver ; une machine à deux écrans montre son écran principal. C'est la règle, et c'est celle du produit de référence.

Les écrans physiques sont donc éteints le temps de la session. Ce n'est pas ce que [D91](#d91-on-ne-touche-pas-aux-écrans-de-quelquun-on-lui-rend-son-bureau) refusait : ce qui était insupportable là-bas, c'était de les éteindre **sans les rendre**, sur une machine qui n'en avait aucun besoin, et de les voir revenir de travers au démarrage suivant. Ici la machine ne peut pas servir la session autrement, et Victor a posé la règle lui-même : « ZyrDesk fait ce qu'il veut quand je demande la session mais une fois la session finie il doit absolument tout remettre comme c'était avant. » Ce qui rend cela tenable n'est pas cette décision, c'est le relevé pris avant d'y toucher : chaque écran y est écrit, allumé ou éteint, et remis à la fin de la session ou au démarrage suivant du service si cet ordinateur n'a pas eu le temps de finir.

**Ce n'est appris qu'en essayant, et retenu.** Un écran qui a refusé une fois un bureau plus grand que lui refusera toujours, alors son nom est écrit à côté du service. Le moteur ne lit quel écran filmer qu'à son démarrage, et le redémarrer emporte le tunnel et avec lui toutes les sessions en cours : la bascule ne peut donc pas se faire au milieu d'une session. Elle se fait quand plus personne ne regarde. Concrètement, la première session qui découvre le mur est servie comme avant, et c'est la suivante qui profite de l'écran virtuel.

**Les garde-fous, parce que c'est la seule partie qui compte vraiment.** Le bureau ne déménage et rien ne s'éteint que si le relevé d'avant session existe : sans papier disant comment revenir, on ne touche à rien. Tout est écrit d'un coup et appliqué d'un coup, jamais moitié par moitié : la moitié d'un tel arrangement serait un ordinateur avec deux écrans l'un sur l'autre, ou pire, aucun. À la fin d'une session, **le bureau est remis d'abord et l'écran virtuel endormi ensuite**, dans cet ordre : l'inverse laisserait Windows décider où poser le bureau et l'arrangement remis un instant plus tard se battrait contre sa décision. Et un écran resté allumé par une exécution qui n'a pas fini est endormi au démarrage suivant du service, comme il l'était déjà.

## D96. Le journal d'un ordinateur se lit d'où l'on est (2026-08-30, pendant M4)

**Le besoin, dit par Victor.** « Pour faire l'aller-retour c'est hyper relou. » Une panne de session se diagnostique sur les deux journaux à la fois, celui de la machine qui regarde et celui de la machine regardée, et jusqu'ici le second se copiait en marchant jusqu'à elle. C'est exactement l'aller-retour qu'un bureau à distance existe pour supprimer, et c'était le dernier qui restait.

**Décision : un seul auteur du journal, deux lecteurs.** C'est le **service** qui rassemble la page, pas la fenêtre. La moitié de ce qu'un journal dit n'est connue que de lui : l'empreinte de la machine, ce qui empêche l'accès distant, la confiance au réseau local, les ordinateurs vus, les sessions ouvertes. Une fenêtre qui lirait les quatre fichiers toute seule aurait une page amputée précisément des lignes que personne ne peut recalculer.

Ce qui compte n'est pas l'économie de code, c'est que **la page lue de loin soit la même que la page lue sur place**. Deux versions de la même page, écrites à deux endroits, se seraient mises à diverger au premier ajout, et deux journaux qu'on ne peut plus comparer ligne à ligne ne servent à rien.

**Et quand le service se tait, la fenêtre rassemble ce qu'elle peut.** C'est justement le moment où l'on ouvre un journal. Elle écrit alors les quatre fichiers et le silence du service à la place des lignes manquantes, plutôt que de laisser un blanc ou de refuser la page.

**Qui a le droit de lire.** Ceux que cet ordinateur laisse déjà entrer, et personne d'autre. La question mérite d'être posée franchement, parce que c'est une permission accordée sans que la personne assise devant la machine soit consultée. La réponse est qu'elle est **plus petite que celle qu'ils ont déjà** : ces ordinateurs-là peuvent prendre l'écran, le clavier et la souris de cette machine. Une page de ce qu'elle a écrit est moins que cela. La lecture laisse en outre une ligne dans le journal de la machine lue, comme tout ce qu'un ordinateur distant demande ici.

**Vider se fait de loin aussi, et c'est une correction.** La première version de cette décision réservait le vidage à la machine sous la main, au motif qu'effacer le journal de quelqu'un qui est en train de le lire jetterait les lignes qu'il regarde. Victor a tranché en une phrase : « bah non faut pouvoir vider aussi hein », et il a raison, parce que l'argument était le mauvais.

Un journal ne se lit pas, il se compare. La manière dont on trouve une panne est : vider les deux journaux, refaire ce qui ne marche pas, lire les deux. Une page qui porte trois semaines de lignes sans rapport est une page que personne ne lit jusqu'au bout, et c'est justement pour ça que **Vider** existe. Pouvoir vider seulement celui des deux qui est sur le bureau où l'on se trouve laisse la marche jusqu'à l'autre machine exactement là où elle était, c'est-à-dire annule la moitié de ce que cette décision apporte. Le seul risque écarté était celui d'un geste de travers, et la double confirmation le couvrait déjà.

**Ouvrir le dossier reste chez soi**, en revanche : ces fichiers sont sur l'autre machine, et ouvrir une fenêtre sur le bureau de quelqu'un d'autre n'est pas ce qu'on demandait.

**Deux plafonds au lieu d'un, sur les deux canaux.** C'est le premier message du produit qui pèse une page et non une ligne, et les deux canaux avaient jusqu'ici une seule limite pour les deux sens. Un plafond protège **celui qui écoute de celui qui parle**, et les deux côtés ne sont pas exposés à la même chose : le service écoute n'importe quel programme que la personne peut lancer, un programme n'écoute que le service qu'il a appelé ; cet ordinateur prend des questions de tous ceux qu'il laisse entrer, et des réponses seulement de la machine où il est allé. Les questions gardent donc leur limite ancienne, et seules les réponses ont le droit de peser une page.

## D97. Le bouton flottant n'est pas transparent, il est découpé, et tout ce qui est blanc autour de lui vient de là (2026-08-30, pendant M4)

**Le symptôme, dit par Victor.** « Cet artefact blanc avec la croix par-dessus le FAB », qui apparaît presque à chaque fois après **Appliquer** sur un changement de résolution, plus « un effet aliasing autour ». Deux plaintes, une seule cause.

**Ce que le bouton est vraiment.** Sa fenêtre est demandée transparente, et l'une des couches sous la page refuse de l'être. Ce qui a été fait à la place est une **découpe** : la page mesure ce qu'elle dessine, le cœur taille la fenêtre à cette forme avec une région du système, et rien n'est dessiné hors d'une région. Ça marche, mais ça a deux conséquences qu'il faut regarder en face.

La première : **une région est un masque à un bit**. Elle n'a pas de demi-pixels. La page, elle, dessine des coins arrondis lissés. Le masque coupe donc la courbe en escalier, et là où il ne la coupe pas, les pixels à demi transparents du bord sont mélangés non pas à l'image derrière, mais **au fond de la fenêtre**, puisque la fenêtre est opaque. Ce n'est pas de l'aliasing : c'est un bord lissé posé sur le mauvais fond.

La seconde : **tout pixel que la page n'a pas encore peint montre ce fond**, et ce fond était blanc.

**Trois endroits fabriquaient du blanc, et c'étaient les trois plaintes.**

1. **La découpe demandait un redessin.** Poser une région en demandant le redessin fait effacer la fenêtre au pinceau de sa classe *avant* que quoi que ce soit d'autre arrive, et la vue web repeint quand elle peut. Ce qui se voyait entre les deux, c'était la forme elle-même remplie de blanc, c'est-à-dire un logo blanc posé sur l'image, et il restait là jusqu'à ce que quelque chose bouge. **Appliquer** est le pire moment possible pour ça : le menu se referme, donc la forme change, donc on découpe, à la seconde exacte où la machine est la plus occupée à relancer une session vidéo. La demande de redessin est retirée ; il y en avait déjà un juste après, écrit exprès pour ne pas effacer le fond.

2. **Le masque réclamait un pixel de plus que la page n'en peint.** La page rogne ses mesures vers l'intérieur, exprès, pour ne jamais réclamer une colonne qu'elle n'a pas peinte. Le cœur, écrit cinq jours plus tôt, rajoutait un pixel à droite et en bas de chaque morceau. Personne n'était revenu enlever le second en ajoutant le premier : les deux se battaient, et il restait un liseré clair sur deux bords.

3. **Le fond lui-même, et la demande de transparence qui l'empêchait d'exister.** La fenêtre demandait à être transparente, se le voyait refuser, et c'est exactement pour ça qu'elle est découpée : rien n'est dessiné hors d'une découpe, donc la découpe fait le travail que la transparence aurait fait. Ce que la demande continuait de faire, en revanche, c'était **empêcher qu'on donne une couleur au fond sous la page**. On ne la demande plus, et ce fond est maintenant peint du bleu très sombre du contour du logo. Le logo est cerné de cette couleur sur tout son tour, donc un bord lissé qui s'appuie dessus s'appuie sur lui-même et disparaît ; et un pixel pas encore peint devient le noir du logo au lieu d'un bloc blanc sur l'image de quelqu'un.

**Et le menu se referme avant de relancer, plus après.** « Appliquer » fait partir l'image et revenir, ce qui prend des secondes et met un écran de chargement à la place. Le menu attendait la fin pour se replier : il restait donc posé par-dessus ce chargement tout du long, la fenêtre découpée à sa taille à lui. Un refus le rouvre pour porter sa raison, qui vit dedans.

**Quatrième endroit, trouvé au journal : la découpe courait devant le dessin.** Le liseré blanc du bord gauche, pendant l'animation du survol et jamais au repos. Les nombres le disent sans ambiguïté : le bord gauche de la découpe passe de 1019 à 1013 pendant que le logo grandit, soit six colonnes découvertes. Le logo grandit depuis son coin haut droit, donc c'est bien par la gauche qu'il s'étend.

La page mesure dans le rappel d'animation, c'est-à-dire **avant que l'image mesurée soit peinte**, et la découpe est posée dans la foulée. Pendant au moins une image, elle montre donc six colonnes que la vue web n'a pas encore touchées.

Poser la découpe sur l'image d'avant plutôt que sur celle qui vient ne règle rien : ça déplace le défaut du grandissement au rétrécissement. **La règle juste est l'intersection des deux** : par morceau, le plus petit de ce qui vient d'être peint et de ce qui va l'être. Elle est toujours à l'intérieur de ce qui est peint, dans les deux sens. Elle coûte un ou deux pixels rognés sur un bord lissé tant que ça bouge, ce qui ne se voit pas, et rien du tout dès que c'est immobile, les deux dessins étant alors le même. Un morceau qui vient d'apparaître, la carte du menu par exemple, attend une image pour la même raison : personne ne l'a encore peint.

**Ce qui reste, et il faut le dire.** La vraie réponse à l'escalier des coins n'est pas une meilleure couleur de fond, c'est une transparence par pixel qui marche, ce qui veut dire aller voir pourquoi la couche du dessous la refuse. Tant qu'on découpe au masque, les coins seront durs. C'est le prochain travail sur ce bouton, pas celui-ci.

## D98. Un codec que la machine d'en face ne sait pas faire ne s'offre pas (2026-08-31, pendant M4)

**Le symptôme, dit par Victor.** Il choisit AV1 en sachant que sa machine hôte ne sait pas l'encoder. La session s'ouvre très bien, en HEVC, parce que les deux moteurs s'entendent entre eux sur ce qu'ils savent faire. Mais **AV1 reste coché dans le menu**, pour toute la session, et rien ne dit que ce choix n'a pas été honoré. « C'est un peu mal foutu. »

Il a raison, et c'est même le pire genre de défaut : rien n'échoue, rien ne se voit, et le menu ment tranquillement.

**Qui sait, et qui ne sait pas.** Le codec est choisi par l'ordinateur qui regarde et encodé par l'ordinateur regardé. Le second est **le seul** à savoir s'il en est capable : ça dépend de sa carte graphique, pas de la nôtre. Rien du côté qui choisit ne peut le deviner.

**Décision : on demande, on ne devine pas.** Une question de plus sur le canal du produit, posée pendant la session : « qu'est-ce que ton moteur sait encoder ? » L'hôte répond en lisant ce que **son propre moteur a écrit à son démarrage**, exactement comme pour les écrans (D93) : ce moteur essaie chaque encodeur que la machine pourrait avoir et note ceux qui ont répondu. Recalculer ça de notre côté voudrait dire recopier son idée de ce qu'une carte sait faire, et une copie pareille est fausse sur la première machine que personne n'a testée.

Ce qui n'est pas dans la réponse est barré dans le menu, avec le mot qui explique au survol. **Barré et pas effacé** : une possibilité qui disparaît d'un ordinateur à l'autre laisse croire à un menu qui change d'avis, là où c'est la machine d'en face qui n'a pas la même carte.

**Une réponse vide veut dire « il n'a rien dit », jamais « il ne sait rien faire ».** Hors session, ou pendant que son moteur démarre, la question n'a pas de réponse ; et un ordinateur qui n'encoderait rien ne pourrait pas être regardé du tout. Une question sans réponse laisse donc le menu exactement comme il était plutôt que d'en griser la moitié.

**« Automatique » n'est jamais hors de portée**, puisque c'est le choix de ne pas choisir. Et c'est déjà ce que le produit fait par défaut, ce qui répond à l'autre moitié de la demande : le réglage retenu est celui de la personne, et tant qu'elle n'a rien dit, c'est aux deux moteurs de s'entendre.

**Lequel des journaux du moteur, et c'est une correction.** La première version lisait `engine-console.log`, la sortie console que le service capte à côté du moteur. Elle n'a rien donné du tout, et pour deux raisons qui se cumulent. Ce fichier est **vide sur certaines machines** : sur le PC de Victor, la section « Le moteur hôte » du journal ne contient rien, alors que le moteur tourne parfaitement. Et c'est un **des quatre fichiers que le bouton « Vider » efface**, y compris depuis l'autre bout d'un tunnel depuis D96 : vider son journal aurait retiré la réponse jusqu'au redémarrage suivant du moteur.

Ce qui est lu est donc `engine.log`, **le journal que le moteur écrit lui-même**. C'est déjà celui d'où sortent les écrans (D93), il n'est pas rassemblé par le journal du produit, et personne ne l'efface. La règle qui en sort vaut pour tout ce qui viendra : **ce que le produit relit du moteur se relit dans le journal du moteur, jamais dans une copie que le produit tient à côté.**

## D99. On ne fournit une photo de sa propre fenêtre que quand Windows ne peut pas la prendre (2026-08-31, pendant M4)

**Le symptôme, dit par Victor.** Dans le Win+Tab du client, pendant une session, la vignette de ZyrDesk est nettement plus petite que celles de toutes les autres fenêtres, alors que la fenêtre est agrandie. Et pareil en plein écran.

**D'où ça vient.** Ce que Win+Tab, Alt+Tab et la barre des tâches montrent est une photo que le système prend d'une fenêtre. ZyrDesk lui disait de ne pas la prendre : il levait les deux attributs qui veulent dire « cette fenêtre fournit elle-même son image », et répondait au message par lequel le système la réclame.

C'était juste au moment où ça a été écrit. L'image de la session est dans une fenêtre à elle, posée par-dessus la nôtre ; le système photographiant **une** fenêtre, il ramenait la page d'accueil que la session cache. Fournir l'image nous-mêmes était la seule réponse.

Ça a cessé d'être vrai. Depuis que l'image est **portée** par notre fenêtre pendant toute la session, c'est-à-dire adoptée comme fenêtre fille, elle est dessinée dans notre composition à nous : la photo du système la contient déjà, et de plein droit. L'ancien réflexe est resté, et il coûtait exactement ce que Victor voit. Une fenêtre qui fournit son image n'est plus jamais photographiée en direct, et cette image ne peut pas dépasser la taille que le système réclame dans son message, laquelle est bien plus petite que la carte que Win+Tab dessine. La vignette était donc plafonnée à cette taille-là, quelle que soit la taille de la fenêtre.

**Décision.** La question « qui photographie la session ? » se pose à un seul endroit et se lit sur un seul fait : est-ce que l'image est portée par notre fenêtre ? Si oui, le système prend sa photo lui-même, et il la prend à la taille qu'il veut. Si non, ZyrDesk fournit la sienne comme avant.

Le « si non » n'est pas théorique et c'est pour ça qu'il reste : Windows peut refuser l'adoption, ce qui arrive quand les deux fenêtres ne mesurent pas l'écran de la même façon, et le journal le dit quand ça arrive. Sur une machine comme celle-là, la session est de nouveau deux fenêtres posées l'une sur l'autre, et la photo du système redeviendrait fausse. La règle vaut donc pour les deux cas au lieu d'en supposer un.

**Ce qu'on en retient.** Une réponse au système qui remplace ce qu'il sait faire tout seul se paye toujours quelque part, ici en taille. Quand la raison qui l'a justifiée disparaît, ce n'est pas neutre de la laisser : c'est un défaut qui vieillit tout seul.

## D100. La session dit quel écran de l'hôte elle regarde, et celui qui ne dit rien regarde le principal (2026-08-31, pendant M4)

**La demande de Victor.** Son PC a deux écrans allumés et une télé éteinte en troisième. Il veut pouvoir basculer entre les deux écrans allumés depuis le bouton flottant, et il veut que par défaut ce soit **l'écran principal** qui soit pris, pas le secondaire.

**Le fait qui commande tout le reste.** Le moteur de l'hôte lit quel écran filmer **une seule fois, à son démarrage**. Il n'y a pas de moyen de le lui redire en cours de route : ce n'est pas un choix de conception de notre côté, c'est ainsi que le moteur est fait. Changer d'écran veut donc dire redémarrer ce moteur, et redémarrer ce moteur emporte le tunnel, donc la session.

Le moteur sait bien basculer d'écran en direct, par une frappe réservée venue du client, mais il le fait **par numéro dans l'énumération de la carte graphique**, et cette énumération est précisément celle dont D93 dit qu'elle n'est pas fiable : elle change d'un appel à l'autre, et un écran en train d'être redimensionné en sort. Ce chemin-là a donc été écarté.

**Décision : la session porte l'écran, comme elle porte déjà la taille, le débit et le codec.** À chaque ouverture, elle dit à l'hôte de quel écran elle veut être servie ; rien de nommé veut dire son écran principal. L'hôte l'écrit, et son moteur redémarre si ce n'est pas celui qu'il filme.

Il **le dit** plutôt que de laisser l'autre bout le découvrir sur une voie qui casse : la réponse est soit « j'y suis déjà », soit « je redémarre ». Sur la seconde, le client lâche la voie, laisse au moteur d'en face le temps de revenir, rouvre une voie et repose la question, jusqu'à huit fois. L'écran d'ouverture le dit à la personne, parce que c'est plusieurs secondes qu'on lui a fait attendre.

La session ordinaire ne fait jamais ce tour-là : elle demande l'écran principal, qui est celui que l'hôte filme déjà, et la réponse arrive du premier coup.

**Pourquoi l'écran choisi ne va pas dans les réglages.** Il nomme **un** écran d'**un** ordinateur : l'identifiant est une empreinte que le moteur de cette machine-là est seul à calculer. Écrit dans les préférences, il partirait demander à une autre machine un écran qui n'est pas le sien. Il vit donc le temps de la session, et une nouvelle session s'ouvre sur l'écran principal d'en face.

**Et c'est ça, la réponse à « que ça prenne l'écran principal par défaut ».** Une session qui ne dit rien demande l'écran principal, donc une machine laissée sur un écran secondaire par une session précédente revient au principal à la session suivante, en payant un redémarrage de moteur que le journal explique. Le service oublie aussi ce choix à son démarrage : un ordinateur qui redémarre ne doit pas revenir en servant l'écran que quelqu'un avait choisi la semaine d'avant, sans personne pour le voir.

**Ce qui est offert et ce qui ne l'est pas.** Seuls les écrans sur lesquels la machine affiche vraiment. Un écran éteint, la télé de Victor par exemple, ne montrerait qu'une image noire ; et l'écran que le produit fait pousser n'est un écran pour personne assis devant la machine. Une machine à un seul écran n'a pas de choix à offrir : la ligne du menu ne s'affiche pas du tout, plutôt que de proposer de choisir entre une chose et elle-même.

**Et la liste vient de la machine d'en face, comme les codecs (D98) et les écrans (D93).** C'est son moteur qui nomme ses écrans, avec une empreinte que rien d'autre ne calcule pareil. Une liste vide veut dire « il n'a rien dit », jamais « il n'a pas d'écran ».

## D101. La transparence du bouton flottant n'était pas refusée, elle était demandée à moitié (2026-08-31, pendant M4)

**Le symptôme, dit par Victor.** Sur un fond blanc, la bordure noire autour du logo du bouton flottant est « toute saccadée », pas lisse. C'est l'escalier que D97 avait nommé et laissé ouvert.

**Pourquoi aucune couleur de fond ne peut y répondre.** La fenêtre du bouton est découpée à la forme que la page dessine, et une découpe du système est **un masque à un bit par pixel**. Elle n'a pas de demi-pixel. Une fenêtre opaque a donc un bord dur, quelle que soit sa couleur : le contraste change, la marche reste. La seule réponse est que les pixels à demi couverts se mélangent à l'image derrière plutôt qu'à un fond, c'est-à-dire une vraie transparence par pixel.

**Ce qui manquait, et c'est établi et non deviné.** La boîte à outils demande la transparence en disant au compositeur d'honorer l'alpha de chaque pixel, avec une région de flou vide. C'est tout ce qu'elle fait. Deux choses le disent :

- La **documentation du compositeur** elle-même prévient que « certaines opérations GDI ne préservent pas l'alpha, donc attention aux fenêtres filles, dont l'alpha est imprévisible ». Notre fenêtre est un cadre qui porte une vue web, laquelle est exactement une fenêtre fille.
- Les autres boîtes à outils qui ont eu cette panne l'ont corrigée **au même endroit** : il faut en plus que la fenêtre se déclare *layered* et annonce une opacité constante de 255, ce qui est la façon documentée de dire « prends l'alpha de chaque pixel et pas un seul nombre pour tous ».

**Décision.** On redemande la transparence, et on ajoute nous-mêmes la moitié manquante juste après la construction de la fenêtre, au même endroit où ses autres styles sont posés. C'est deux appels, sur notre propre fenêtre, comme les coins arrondis le sont déjà.

**Et la couleur de fond s'en va avec, ce n'est pas un oubli.** Les deux semblent s'exclure : la boîte à outils peint cette couleur sur toute la fenêtre avant que la page soit dessinée, donc une fenêtre qui en aurait une serait de cette couleur et de rien d'autre. Ce qu'elle achetait paraît disparaître sans rien coûter : un pixel que la page n'a pas encore peint ne montrerait plus du blanc mais rien, le fond de la vue web devenant transparent en même temps.

**Cette phrase est fausse sur ses deux moitiés, et c'est elle qui a coûté le plus cher.** Voir « le fond noir pur » plus bas : les deux ne s'excluent pas, et un pixel que personne n'a peint ne montre pas rien.

**Ce qui reste découpé, et pourquoi.** La découpe n'est pas retirée. Elle ne sert plus à faire le bord, elle sert à laisser passer les clics : hors de la forme, la souris atteint l'image de la session.

**Et la découpe arrondit maintenant vers le dehors, ce qui est la seconde moitié.** Victor : « c'est mieux, mais la bordure noire n'est pas du tout homogène, elle est plus épaisse à gauche. » Le journal confirme au passage que la transparence a bien pris : aucune ligne de refus.

La mesure arrondissait chaque morceau **vers l'intérieur**, et pas de la même quantité sur les quatre bords : l'origine était remontée d'une fraction de pixel et la taille rabotée d'une autre, donc le bord opposé bougeait de la somme des deux. Un pochoir n'ayant pas de demi-pixel, ça rognait le bord lissé d'un pixel d'un côté et de deux de l'autre, et le contour ressortait épais ici et fin là. Sur fond blanc, ça se voit.

Chaque bord est désormais arrondi vers le dehors, et les quatre de la même façon : la découpe contient tout ce que la page a dessiné, donc le contour qu'on voit est celui que la page a peint, avec son lissage, partout pareil. Ce que ça réclame en plus est une frange d'un pixel que personne n'a peinte, et **c'est précisément ce qui ne coûtait rien qu'une fois la transparence acquise** : cette frange était blanche avant, c'était le liseré de D97, et elle n'est plus rien du tout. Les bords sont arrondis un par un et non l'origine puis la taille, sinon l'erreur se cumule sur le bord opposé et la bordure redevient inégale dans l'autre sens.

**Troisième et dernière prudence tombée pour la même raison : la découpe ne reste plus une image en arrière.** Victor : « au survol ça zoome sans la bordure noire, et c'est pas super lisse quand même. »

C'est la règle de l'intersection posée par D97, qui découpait sur le plus petit du dessin d'avant et du dessin qui vient. Elle existait pour la même raison que les deux autres : la page mesure dans le rappel d'animation, donc avant que l'image mesurée soit peinte, et un pixel réclamé trop tôt était blanc.

Ce que D97 estimait qu'elle coûtait, « un ou deux pixels rognés pendant que ça bouge », était faux d'un ordre de grandeur. Le logo grandit de six pour cent au survol depuis son coin haut droit : sur un logo de soixante-dix-sept pixels, ça fait près de cinq pixels, et ils tombent entièrement sur le bord gauche et le bord bas. La découpe coupait donc en plein milieu du dessin pendant toute l'animation : elle enlevait le contour noir de ces deux bords et le remplaçait par l'escalier franc du pochoir. C'est exactement les deux plaintes en une.

Elle est retirée : la découpe suit le dessin qui vient. Un pixel réclamé une image trop tôt ne montre plus rien, ce qui ne se voit pas, là où une bordure absente sur deux côtés se voit tout de suite.

**Ce qu'il faut retenir des trois.** La fenêtre était opaque, donc chaque prudence évitait du blanc et coûtait de la netteté ; personne ne pouvait payer le second prix tant que le premier existait. La transparence acquise, les trois prudences n'achetaient plus rien et ne coûtaient plus que leur prix. Elles sont tombées dans l'ordre où Victor les a vues, ce qui est la seule façon honnête de les enlever : une à la fois, en regardant.

**Ce qui restait après les trois, et c'est de l'arithmétique, pas une prudence.** Victor : « au premier survol ça refait pareil et après c'est bon, et sans survol il y a toujours ce tour pixelisé ». Deux défauts encore, sans rapport l'un avec l'autre.

Le premier survol : le suivi du dessin s'arrête dès que deux images de suite dessinent la même forme, ce qui est juste au repos et faux au démarrage d'une animation. Entre la souris qui entre et la transition que le navigateur crée vraiment, il passe une image ou deux où rien n'a encore bougé ; le suivi s'y arrêtait, et la découpe restait celle du repos pendant tout le grandissement. Les survols suivants trouvaient le style déjà calculé et la transition démarrée à l'image d'après, d'où « et après c'est bon ». Le suivi écoute maintenant les événements de transition eux-mêmes, qui disent exactement quand elle commence et quand elle finit.

Le tour pixelisé au repos : arrondir vers le dehors laisse **zéro** de marge quand un bord tombe pile sur un pixel, et ce zéro se paye dans les coins. Un coin arrondi n'est pas un bord : au plus loin de l'angle, un rayon r ne dépasse de sa boîte que de 0,29 r, et le rayon de la découpe est arrondi au pixel alors que celui du dessin ne l'est pas. La marge y tombait au dixième de pixel, donc sous le lissage, donc le pochoir coupait dedans. La découpe prend désormais **un pixel plein** au-delà de l'arrondi, et son rayon est arrondi vers le bas plutôt qu'au plus proche, un coin moins rond débordant de sa boîte là où un coin plus rond y rentre. La marge du coin ne peut donc plus être plus petite que celle des bords.

**Et le journal dit ces nombres-là**, morceau par morceau : le dessin en vrais pixels non arrondis, la découpe, les quatre marges et celle du coin. Une marge négative est le pochoir qui coupe dans le dessin, et c'est la seule chose qu'on ne pouvait pas lire jusqu'ici, puisqu'elle se joue sur des fractions de pixel que les nombres arrondis avaient déjà perdues. La fenêtre dit aussi, une fois à sa construction, les styles qu'elle porte vraiment et l'alpha relu : poser un style et l'avoir ne sont pas la même phrase, et la différence entre les deux est toute la différence entre un bord lisse et un bouton posé sur une plaque.

**Et une leçon sur le débogage lui-même, payée sur le premier journal.** Ces lignes étaient écrites à chaque découpe, donc dix fois par seconde tant qu'une main restait sur le bouton. Un journal garde les cent vingt dernières lignes d'un fichier : douze secondes de survol ont chassé tout le reste, **y compris la ligne des styles**, dans le seul journal qui avait été rassemblé pour la lire. Un débogage qui noie sa propre réponse ne débogue rien. Première correction : dites une fois par session, plus chaque fois qu'une marge passait **sous le pixel**. Elle ne valait rien non plus, et pour une raison bête : au repos la marge du coin vaut 0,93, donc ce cas-là est permanent, donc la ligne revenait à chaque découpe comme avant. **Un seuil qui est franchi en permanence n'est pas un seuil.** Le seul nombre qui veuille dire « le pochoir coupe dans le dessin » est une marge **négative**, et c'est celui-là qui réveille le journal, plus une fois toutes les lignes à la construction du bouton. Et par-dessus, dans les deux cas : jamais deux fois les mêmes nombres, un morceau qui n'a pas bougé n'ayant rien à ajouter. La ligne de la découpe elle-même suit la même règle, sur le nombre de morceaux, la taille de la fenêtre et les refus.

**Ce que les nombres ont répondu.** Toutes les marges entre 1,0 et 2,0, dans les coins entre 0,82 et 1,6 : **le pochoir ne mord plus nulle part**. Ce qui reste n'est donc pas la découpe.

**Et ils ont répondu autre chose, que personne ne cherchait.** Victor : « c'est bizarre, de temps en temps il se met nickel et après il rechie. » Une géométrie ne va pas et vient : cinquante-cinq pixels sont cinquante-cinq pixels. Ce qui va et vient, dans le journal, c'est **la taille du dessin lui-même**, morceau par morceau : 43,16 quand le bouton est appuyé, 47,17 au survol, et jamais 44,50, qui est la valeur au repos. Rapportées à 44,50, ces trois-là sont exactement 0,97, 1,06 et 1,00, c'est-à-dire les trois échelles du survol et de la prise en main.

Or **une mise à l'échelle CSS ne redessine rien**. Le navigateur rasterise le logo une fois, à sa taille, et le compositeur étire ensuite cette image. Un dessin de cinquante-cinq pixels réels rendu à cinquante-huit ou à cinquante-trois est donc **rééchantillonné**, ce qui est précisément un tour qui n'est pas net. Et comme il ne l'est que quand l'échelle n'est pas un, ça donne mot pour mot « de temps en temps c'est nickel et après ça rechie » : net quand la souris est ailleurs, mou dès qu'on l'approche ou qu'on appuie.

**Le bouton a donc grandi par sa taille et non par une mise à l'échelle.** Changer la taille refait la mise en page et redessine le dessin vectoriel à la taille voulue, là où l'échelle étirait une image déjà faite. Le coin d'ancrage était déjà donné par le bloc, qui est collé en haut à droite et aligne ses enfants à droite.

**La règle qui en sort, et elle vaut pour tout ce produit.** Un dessin vectoriel qu'on anime s'anime par sa taille. Une mise à l'échelle est une loupe posée sur une photo : elle est gratuite pour le compositeur et elle coûte la netteté, ce qui est exactement le mauvais côté du marché pour une marque de cinquante pixels posée sur le travail de quelqu'un.

**Et redessiner net ne sert à rien si on redessine à côté de la grille.** Victor : « un peu mieux, mais là sur la droite c'est pas lisse. »

Cette fois la réponse a été **mesurée et non raisonnée** : le logo a été dessiné pour de vrai dans un navigateur, à 125 %, sur fond blanc, et les pixels de ses bords ont été comptés. Un bord est franc quand le premier pixel peint est déjà le noir plein du contour ; il est gris quand c'est une teinte intermédiaire. Coins arrondis exclus, puisque là le dégradé est le dessin lui-même :

| Taille du logo | Bords droits d'un noir franc |
|---|---|
| 55,00 px (repos) | 52 % |
| 53,35 px (appuyé, -3 %) | 28 % |
| 58,30 px (survol, +6 %) | **2 %** |

**La taille de repos n'est pas une taille parmi d'autres, c'est la bonne.** 55 sur les 440 du dessin tombent juste : un huitième. Chaque nombre du dessin y atterrit donc sur un pixel entier, un demi ou un quart, et deux de ses quatre bords verticaux tombent pile sur la grille. À 58,30 les mêmes nombres tombent n'importe où, et un trait noir qui s'arrête au milieu d'un pixel y est gris. Le grandissement du survol coûtait donc très exactement ce qu'on lui demandait d'apporter.

**Trois échappatoires ont été essayées et mesurées, aucune ne tient.**

- *Caler la boîte du bouton sur un pixel entier.* Déjà le cas, et sans effet : décalée d'un demi-pixel, elle échange simplement les bords francs contre les autres (58 bords francs contre 48), et tout décalage vertical la fait chuter à 12.
- *Arrondir la taille du survol à un pixel entier*, 58 au lieu de 58,30. On remonte un peu, on reste très loin du repos : ce qui compte n'est pas que la boîte tombe sur la grille, c'est le **rapport** de la taille aux 440 unités du dessin.
- *Caler le dessin lui-même* sur des multiples de 8 unités. Ça marche, et bien : 62 % de bords francs au repos au lieu de 52. Mais uniquement à 125 % avec un bouton de 44 points. Pour que tous les nombres d'un dessin tombent juste à 100, 125, 150, 175 et 200 % à la fois, chacun doit être un multiple d'un **onzième** de la boîte, ce qui pour un contour d'un quinzième est impossible. Ce serait un réglage pour une machine, donc un bricolage.

**Le grandissement a donc été retiré, et il a été remis le lendemain.** Victor : « c'est encore pire, il n'y a plus l'animation au hover. » C'était son bouton et son choix, il l'a fait, et le mesuré ne le remplace pas : la netteté du contour et le retour sous la souris sont deux qualités, et laquelle vaut le plus n'est pas une question qui a une réponse dans un fichier de nombres.

**Et le retirer avait un second coût, que personne n'avait vu.** Cette animation était aussi, sans que ça ait jamais été décidé, **la seule chose qui faisait redessiner ce bouton** entre deux ouvertures du menu. Le cœur ne redécoupe que quand la forme change, parce qu'une découpe n'est ni gratuite ni silencieuse : le système redessine la fenêtre à chaque fois. Le survol faisait donc changer la forme dix fois par seconde, donc dix redessins, et tout ce qui pouvait traîner sur ce bouton était balayé au passage. Sans animation, plus rien ne bouge tant que le menu n'est pas ouvert, et ce qui apparaît reste. Le journal du produit le disait déjà, à propos d'un autre défaut : la trace « restait là jusqu'au survol suivant ».

**Ce qu'il faut en retenir, et c'est la vraie leçon de ce tour-ci.** Une animation qui n'existait que pour l'oeil tenait aussi un rôle que personne ne lui avait donné. Enlever quelque chose de décoratif n'est jamais seulement enlever de la décoration tant qu'on n'a pas cherché ce qui s'appuyait dessus.

**Ce qui reste vrai malgré tout**, et il faut le dire : sur le portable de Victor, à 125 %, le logo entier fait **55 pixels réels** et son contour **3,5**. Un trait de trois pixels et demi ne peut pas s'arrêter net des deux côtés : il fera toujours trois pixels pleins et un demi. Le repos reste le mieux que ce dessin puisse donner à cette taille. Si ça ne suffit pas, la suite n'est plus une correction : c'est un choix de taille de bouton ou de dessin, et c'est à Victor de le dire.

**Et la croix, enfin nommée, parce qu'on a fini par regarder ses pixels.** Victor l'a montrée depuis juillet et elle a été expliquée deux fois, différemment, sans jamais être mesurée. La capture est désormais rangée dans le dépôt, à `docs/testing/captures/bouton-flottant-croix.png`, parce qu'elle est pénible à reprendre : l'outil de capture de Windows la fait disparaître le temps de son propre voile.

L'or du logo vaut `239,181,54` dans le dessin. Dans la capture il vaut `131,99,30` là où le fond derrière est noir, et `228,201,139` là où il est clair. 131 / 239 = **0,548**, et le second cas le confirme. C'est l'opacité au repos, `0.55`, écrite dans la feuille de style.

**Première conclusion, et elle était fausse : « c'est l'écran d'en face vu au travers ».** Victor l'a refusée tout de suite, et il avait raison : « ça me le fait sur les trois PC exactement pareil, donc il y a forcément quelque chose qui amène cette cochonnerie ». Trois machines qui montrent la même chose ne regardent pas un contenu, elles montrent un défaut.

**La preuve tient en une phrase, et elle était sous les yeux depuis le début.** La chose claire **s'arrête pile au bord du logo**, et le noir tout autour d'elle est pur. Or ce qui serait derrière la fenêtre se verrait aussi à côté du bouton, la capture étant deux fois plus large que lui. Donc elle n'est pas derrière la fenêtre : elle est **dedans, sous la page**.

**Ce qu'il y a dessous, obtenu en retirant le logo par le calcul.** Chaque pixel de la capture vaut 0,55 fois le dessin plus 0,45 fois ce qu'il y a dessous ; le dessin est connu, donc le dessous se calcule. Ce qui sort est sans ambiguïté : **une barre de titre claire avec un bouton de fermeture**, carré blanc et croix noire, et la zone client sombre en dessous. C'est le cadre qu'un système peint dans une fenêtre à sa naissance.

**Et c'est bien cette décision-ci qui l'a révélé.** Tant que la fenêtre était opaque, la boîte à outils repeignait son fond sur toute sa surface avant chaque dessin de la page, donc ce cadre était couvert et personne ne l'avait jamais vu. Devenue vraiment transparente, elle ne repeint plus rien, et un logo à 55 % ne couvre pas ce qu'il y a dessous : il s'y mélange. C'est exactement la mesure.

**Et ça explique les deux détails que personne n'arrivait à relier.** « Ça part quand j'approche la souris » : le survol rendait le logo entier, donc opaque, donc il couvrait le cadre. « La capture d'écran ne la prend pas » : le voile de l'outil de capture fait la même chose.

**Décision : le bouton est franc en permanence.** Le fondu au repos couvrait mal quelque chose qui ne devrait pas être là, et il n'y avait pas de demi-mesure possible : s'effacer, c'est se mélanger à ce qu'il y a dessous, quel que soit ce dessous. Opaque, le logo couvre le cadre entièrement, ce que le survol prouvait déjà sur les machines de Victor. Le bouton reste discret par sa taille, et le survol continue de le faire grandir.

**Et le journal dit désormais le style ordinaire de cette fenêtre**, à côté de ses styles étendus : barre de titre, menu système, bordure, cadre redimensionnable. C'est la moitié qui manquait pour nommer le peintre de ce cadre, et couvrir n'est pas guérir : tant qu'on ne sait pas qui le peint, il est là.

La lecture de la boîte à outils dit déjà quoi attendre : elle crée toute fenêtre avec `WS_CAPTION | WS_CLIPSIBLINGS | WS_SYSMENU` et, sans décorations, n'enlève que `WS_CAPTION` et `WS_THICKFRAME`. **Le menu système reste**, et `WS_EX_WINDOWEDGE` avec lui, ce que les styles étendus déjà relevés confirment au bit près. La ligne dira si un cadre y est resté pour autant.

**Et la même règle a servi une troisième fois, pour que cette ligne-là arrive.** Le premier journal envoyé après la correction ne la contenait pas : elle avait été chassée par trente lignes « le premier plan passe à ZyrDesk » écrites d'affilée, le système envoyant cet avis à chaque passation, y compris celles qui rendent le premier plan à qui l'avait déjà. Une douzaine de clics sur le bouton suffisaient. Elle ne se dit plus que quand la fenêtre au premier plan change vraiment.

**Et c'est Victor qui a donné le dernier mot, sans le savoir : « ça n'apparaît que quand on clique dessus, ça fait un flash ».** Un clic est très exactement le moment où le système repeint le cadre d'une fenêtre, puisque c'est là qu'elle change d'activation. Le cadre n'est donc pas peint une fois à la naissance et oublié : il est **repeint à chaque activation**, dans la fenêtre elle-même, sous une page qui ne le couvre pas. Le logo opaque cachait le résultat au repos ; le flash est le même cadre pris entre le coup de pinceau du système et celui de la page.

**Décision : cette fenêtre n'a plus de cadre à peindre.** Là où ses styles sont déjà repris pour la transparence, on lui retire tout ce qui lui en donne un : barre de titre, bordure, cadre de dialogue, cadre redimensionnable, menu système, boutons réduire et agrandir, et les quatre bords relevés côté styles étendus. Un style n'est relu qu'au recalcul du cadre, donc on le demande dans la foulée, sans bouger ni retailler ni réactiver la fenêtre. Un bouton découpé à la forme d'un dessin n'a pas de cadre à montrer, donc on ne lui en donne pas à peindre.

Ce n'est pas une supposition : la boîte à outils a été lue, elle bâtit toute fenêtre avec `WS_CAPTION | WS_CLIPSIBLINGS | WS_SYSMENU` et n'ôte que `WS_CAPTION` et `WS_THICKFRAME` quand on demande « sans décorations ». Les styles étendus relevés dans le journal de Victor, `0x80c0190`, portent `WS_EX_WINDOWEDGE` au bit près. Le journal dira désormais quatre « false » si la reprise a pris.

**Et le journal a répondu quatre « false » et l'artefact était toujours là.** `style ordinaire 0x4000000`, styles étendus passés de `0x80c0190` à `0x80c0090` : la reprise a bien pris, la fenêtre n'a plus rien qui lui donne un cadre, et ça n'a rien changé. La piste était fausse. Elle reste juste sur un point, et c'est le seul qu'on garde : une fenêtre découpée sur un dessin n'a pas de cadre à montrer, donc on ne lui en laisse pas.

**Le fond noir pur, qui est la vraie réponse, et elle était dans la boîte à outils depuis le début.** Cette boîte à outils ne demande pas au système une fenêtre transparente. Elle allume **le flou derrière la fenêtre sur une région vide**, qui est le vieux tour dont toute la règle tient en une phrase : **un pixel peint en noir pur y devient entièrement transparent**.

Or, sans couleur de fond, elle **n'efface rien du tout**. Son traitement de l'effacement se lit en douze lignes : s'il y a une couleur, elle remplit toute la zone client avec ; sinon elle passe la main, et la classe de la fenêtre n'a pas de pinceau. Ce qui n'est jamais effacé, c'est **la mémoire tampon de la fenêtre**, que personne n'a nettoyée et qui contient ce qui s'y trouvait avant. C'est ça, la croix : de la mémoire jamais peinte, montrée là où la page ne peint pas.

**Et ça explique le clic, ce que ni le fondu ni le cadre n'expliquaient.** Ouvrir le menu **retaille la fenêtre**, une fenêtre qui grandit fait grandir ce tampon, et la bande neuve n'a jamais été peinte par personne. D'où un artefact qui apparaît au clic et repart à l'image suivante, quand la page a fini de peindre par-dessus.

**Décision : la fenêtre reçoit un fond, et ce fond est le noir pur.** La boîte à outils efface alors toute la zone client à chaque fois, et chacun de ces pixels est transparent puisqu'il est noir pur. Rien du dessin de ce produit n'est noir pur, le contour du logo étant 9,13,22, donc rien de ce qu'on peint n'est rendu translucide au passage. La tentative de la première moitié de cette décision avait pris justement ce 9,13,22 comme fond et conclu que les deux s'excluaient : il n'était pas assez noir, donc il restait opaque, donc le bouton se retrouvait posé sur une plaque. **Quatre unités de rouge séparaient une plaque d'une fenêtre propre.**

L'alpha vaut zéro et il est lu : la couche fenêtre l'ignore et prend le noir, la couche vue web l'honore et reste transparente. C'est écrit dans la documentation des deux couches.

**Et ça n'a rien changé non plus, ce qui fait trois.** L'écran d'en face vu au travers, le cadre de la fenêtre, le tampon jamais effacé : trois réponses raisonnées, trois fois faux. Chacune des trois a été plaidée à partir d'une **capture d'écran**, et une capture d'écran d'une fenêtre découpée ne montre que ce que la découpe laisse passer. Ce que personne n'a jamais regardé, c'est **la fenêtre elle-même**, la part que la découpe cache comprise, qui est pourtant le seul endroit d'où l'artefact puisse venir.

**Décision : le bouton se photographie.** À chaque fois que sa fenêtre change de taille, qui est le moment où l'artefact se montre, le coin haut droit de cette fenêtre est écrit en image à côté du journal, découpe non appliquée. Huit au plus par session, et le journal dit où. Le seul appel de copie qui atteigne une fenêtre dessinée sur la carte graphique est déjà employé dans ce produit pour la vignette de session : c'est la même surface qui sert, rendue commune plutôt que réécrite.

Ce n'est pas une correction, c'est un instrument, et c'est ce qui manquait depuis le début : **trois raisonnements de suite valent moins qu'une mesure.**

**Et l'instrument a répondu à la première session.** La septième photo, prise à l'instant où le menu s'ouvre, est gardée dans le dépôt à `docs/testing/captures/bouton-flottant-decoupe-decalee.png`. On y voit, sans rien avoir à déduire : **la carte du menu dessinée dix-huit pixels à gauche de la forme gardée pour elle.**

**Ce que ça veut dire.** Les morceaux de la forme sont comptés depuis le bord droit de la fenêtre, et la page les compte dans la fenêtre **telle qu'elle est**. Le cœur, lui, découpait contre la taille que la fenêtre **allait avoir**, au motif qu'une forme plus large que sa fenêtre est simplement rognée par elle et que ça ne coûtait donc rien. Ça coûtait dix-huit pixels : ouvrir le menu élargit cette fenêtre d'autant, et découper contre la nouvelle largeur pose toute la forme dix-huit pixels à droite de ce qui est réellement peint. Une bande de fenêtre que personne n'a peinte apparaît le long d'un bord de la carte, et le logo est rogné de l'autre. **C'est le flash blanc, et c'est ici qu'il se fabrique.**

**Décision : on découpe contre la taille que la fenêtre a, pas contre celle qu'elle prend.** Une image de l'ancienne forme sur l'ancien dessin est exactement ce qu'on veut, puisque les deux vont ensemble. La page redemande à l'image suivante, mise en page à la nouvelle largeur cette fois, et c'est celle-là qui est découpée contre la nouvelle largeur, la fenêtre l'ayant alors pour de bon.

**Et la leçon sur l'instrument.** Une capture d'écran d'une fenêtre découpée ne montre que ce que la découpe laisse passer, c'est-à-dire précisément la partie qui a l'air juste. Trois explications ont été bâties sur ces captures et les trois étaient fausses. La première photo prise de l'intérieur a suffi.

**Et un refus se dit.** Si Windows refuse ces deux appels, le journal l'écrit. C'est la différence entre un bouton au bord lisse et un bouton posé sur une plaque, et rien d'autre à l'écran ne dirait lequel des deux on regarde.

**Et ça n'a rien changé non plus, ce qui fait quatre.** La correction est juste en elle-même, la photo la prouve, et l'artefact est resté. Une cinquième explication a suivi, tirée du blanc de la carte du menu : le bouton serait dans le mauvais thème. Victor a répondu « claire ». Le blanc était donc la bonne couleur, et ça faisait cinq.

**L'instrument ne pouvait pas répondre, et c'est de sa faute.** `PrintWindow` ne copie rien : il **demande à la fenêtre de se redessiner**, et une fenêtre qui se redessine dessine ce que la page dit, qui est juste par définition. Deux archives de photos sont revenues vides pour cette seule raison, et ce n'était pas une réponse rassurante, c'était un instrument aveugle au défaut qu'il devait montrer. Le défaut n'est pas dans ce que la page dit. Il est dans ce qui arrive à l'écran, et l'écran est la seule surface où le compositeur, la découpe et la page sont déjà additionnés.

**Alors on a mesuré l'image que Victor a filmée, et elle porte deux choses dont une seule est un défaut.** La tache blanche ronde posée sur le coin bas droit de l'écran or est **le pointeur de la souris**, la main fermée que la page demande sur le logo pendant qu'on le tient. Victor l'avait déjà dit d'une capture précédente, et c'est aussi pourquoi aucune photo de la fenêtre ne l'a jamais montrée : une copie de fenêtre ne prend pas le pointeur. Cette tache-là a coûté une session entière à courir après.

**Le défaut est un liseré pâle le long du bord gauche, dehors, avec du noir pur au-delà**, et il suit toute la silhouette gauche du dessin, les deux écrans et l'arrondi entre eux compris. Sur une ligne au milieu de l'écran or : noir jusqu'à 1,5,10, puis 117,122,129, puis **203,209,216**, puis 115,121,129, puis le contour du dessin à 9,13,20. Large de deux pixels, dehors, collé au dessin.

**Et la même marge sur les trois autres bords est noire** : 5,8,15 en haut, 6,9,15 à droite, 8,11,15 en bas, sur la même image. La page rendue telle quelle dans un navigateur, au même agrandissement et en thème clair, n'a ce liseré nulle part : il ne vient donc pas de ce qu'elle dessine.

Cette marge est celle que la page prend au-delà de ce qu'elle peint pour que la découpe ne morde jamais dans le bord lissé du dessin. C'est **le seul endroit de cette fenêtre que la page ne peint pas**, et le commentaire qui l'installe affirme qu'elle ne coûte rien depuis que la fenêtre est transparente. La mesure dit le contraire, et à gauche seulement. Le pourquoi du « à gauche seulement » n'est pas su, et on ne l'invente pas : c'est le seul bord qui bouge, la fenêtre étant accrochée par son coin haut droit et ne grandissant que vers la gauche.

**Décision : l'instrument copie l'écran.** Au lieu de demander à la fenêtre de se redessiner, on recopie le rectangle de l'écran au coin haut droit de cette fenêtre. Ce qui en revient est exactement ce que l'oeil voit, découpe et compositeur compris, donc le liseré y sera, en vraie taille, à côté des chiffres de la découpe que le journal écrit déjà. Le reste ne bouge pas : mêmes deux moments, mêmes huit photos en anneau, même endroit.

L'image de Victor est gardée dans le dépôt à `docs/testing/captures/bouton-flottant-liseret-gauche.png`, avec sa mesure. C'est la deuxième pièce à conviction rangée là, et pour la même raison que la première : elle coûte une manipulation à refaire.

**Et l'instrument, recopiant l'écran, a rendu deux réponses du premier coup.**

**La première est dans le journal et se lit au pixel près.** En plein survol, la découpe passe de `(1328, 2, 1403, 76)` à `(1326, 2, 1403, 78)` pendant que le dessin passe de 77 à 78 pixels de large. La découpe gagne deux pixels à gauche là où le dessin en gagne un : elle est **posée une image trop tôt**.

Le pourquoi tient en une phrase, et le commentaire qui installe le suivi énonçait déjà la règle sans la tenir : **une mesure prise dans une image n'y est pas encore peinte.** Le navigateur avance l'animation, appelle le suivi, et ne peint qu'ensuite ; la forme envoyée est donc celle de l'image à venir, posée sur un écran qui montre encore la précédente. Tant que le dessin rétrécit ça ne se voit pas, une découpe plus petite ne faisant que cacher des pixels déjà peints. Dès qu'il grandit, elle découvre une bande de fenêtre que la page n'a pas encore peinte, **à gauche**, puisque le logo est accroché par son coin haut droit. Deux pixels, à gauche, pendant une image : c'est le liseré mesuré, et c'est l'éclair au clic, relâcher rendant au logo sa taille donc le faisant grandir.

**Décision : on mesure à chaque image et on pose la mesure de l'image d'avant**, qui est celle que l'écran montre. La découpe ne peut alors plus rien découvrir que la page n'ait déjà peint, ce qui est la règle écrite depuis le début. Le suivi s'arrête toujours sur deux images identiques, donc la forme finale part quand même.

**La seconde réponse est la photo 8, et elle se voit sans rien mesurer.** Le bouton entier y est dessiné **dix-huit pixels à gauche** de sa place, le temps d'une image, juste après la première ouverture du menu. Le journal donne la cause : la fenêtre passe de 1405 à 1423 pixels de large à cet instant précis. Elle est accrochée par son coin haut droit, donc l'élargir déplace son bord gauche, et la vue web garde le temps d'une image son dessin d'avant collé au nouveau bord.

**Ce qui l'élargit est la barre des mesures.** Elle est bâtie à la première lecture, c'est-à-dire à la première ouverture du menu, et c'est elle qui décide de la largeur de la carte. Tout le reste du menu est déjà mesuré au chargement, les raccourcis compris, précisément pour que la fenêtre ait sa taille avant qu'on clique.

**Décision : la barre est posée dès le chargement, remplie de tirets.** C'est déjà ce que la lecture écrit pour un nombre manquant, donc rien de neuf n'est inventé ; la barre a sa largeur définitive avant que le menu s'ouvre, et la fenêtre n'a plus jamais à grandir de la session. Mesuré dans un navigateur : dix-huit pixels avant, zéro après.

**Le saut est parti, le liseré est resté, et l'instrument avait un défaut de plus.** Le journal de la session suivante le confirme sur les deux points : la fenêtre vaut 1423 pixels de large avant que le menu s'ouvre et ne bouge plus, donc plus de saut ; et Victor voit toujours l'éclair.

**Onze photos irréprochables pendant que l'oeil voit un défaut ne veulent pas dire qu'il n'y en a pas, elles veulent dire que la photo est prise trop tôt.** Elle l'était : au bout de `floating_size`, une milliseconde après avoir posé la forme. La forme est remise au système et la fenêtre seulement marquée comme voulant être dessinée ; ni le compositeur ni la page n'ont bougé à cet instant, donc la photo montre l'image d'avant, celle qui est juste.

**Décision : la photo de ce que la découpe a découvert est prise une image plus tard**, au tout début de l'appel suivant, que la page fait à son image suivante. Et seulement quand la découpe **grandit** : une découpe qui rétrécit ne peut que cacher des pixels déjà peints, elle n'a rien à découvrir. Et une seule par série : l'animation du logo fait grandir la découpe à chacune de ses sept images, et sept copies de l'écran par passage de main se paieraient sur la session, ce qui n'est pas un prix à faire payer à un produit pour un instrument.

Le calcul de ce que la forme atteint depuis les deux bords qui ne bougent pas était écrit deux fois à l'identique dans ce fichier ; il l'est une seule, et sert aussi à savoir si la découpe a grandi.

**Et l'appareil braqué au bon instant n'a rien vu non plus.** Vingt-quatre photos, dont six prises exactement une image après un agrandissement de la découpe : toutes donnent la même chose au bord gauche, noir pur, puis le contour à 9,13,22, puis l'or à 239,181,54. Pas un pixel pâle. Ce qui ferme une porte de plus : au moment visé, le produit qui se regarde lui-même voit un bouton irréprochable.

**Ce qui a débloqué la suite est venu d'un autre modèle, appelé en renfort par Victor, et il faut lui rendre deux points sur trois.**

Le point faux d'abord : il affirmait voir dans `bouton-8.bmp` le contour blanc d'un ancien logo dépasser derrière le nouveau. Ce fichier a été relu pixel par pixel et classé en entier : fond noir, contour `#090D16`, or, blanc du dessin, et les lissages entre eux. Rien d'autre. Il n'y a pas de fantôme dans cette image.

**Le premier point juste : `SetLayeredWindowAttributes(…, 255, LWA_ALPHA)` ne veut pas dire « chaque pixel porte son alpha ».** Il règle **une seule opacité pour toute la fenêtre**, la documentation du système est explicite, et l'alpha par pixel de cette fenêtre vient d'ailleurs, du flou-derrière sur région vide que pose la boîte à outils. Le journal de ce produit imprimait donc une phrase fausse depuis le jour où cette ligne a été écrite. **Décision : la phrase est corrigée, l'appel est gardé.** La fenêtre a été mesurée avec et sans, la plaque est partie avec lui, et ce qu'un compositeur fait d'une fenêtre une fois qu'elle est en calque n'est pas quelque chose que les deux documentations tranchent entre elles. Retirer un appel dont on ne comprend pas l'effet parce que son commentaire était mal écrit serait échanger une erreur d'énoncé contre une erreur de code.

**Le second point juste, et c'est celui qui compte : il ne faut pas mieux synchroniser une découpe animée, il faut cesser de l'animer.** Le rendu du navigateur, l'appel vers le coeur et la composition de Windows sont trois files d'attente indépendantes ; le décalage d'une image posé plus haut met les deux premières dans le bon ordre et ne garantit rien sur la troisième. C'est une critique juste de cette correction-là.

**Décision : le bouton ne change plus de taille.** Sa boîte porte en permanence la plus grande des trois tailles et c'est l'image dedans qui grandit et rétrécit. Mesuré dans un navigateur : la boîte du bouton et celle du bloc entier valent le même nombre au centième près au repos, au survol et enfoncé, dans les deux sens d'ouverture. La forme envoyée au coeur ne bouge donc plus pendant l'animation, et le coeur ne redécoupant que quand la forme change, **plus un seul appel de découpe n'est fait entre l'ouverture et la fermeture du menu**. La fenêtre cesse aussi de grandir d'un pixel par image de survol.

Le décalage d'une image est gardé, non pour ce qu'il devait corriger et n'a pas corrigé, mais parce qu'il reste le bon ordre pour les formes qui changent encore, le menu et la barre des mesures. Son commentaire, qui lui attribuait le liseré pâle, est corrigé : cette explication a été démentie par l'essai suivant et une explication fausse laissée dans le code vaut moins que pas d'explication du tout.

**Ce que ça coûte et qu'il faut regarder en premier.** La découpe est celle du plus grand des trois dessins, donc au repos elle dépasse de deux ou trois pixels en bas et à gauche. Ces pixels sont censés ne rien montrer. Si un liseré pâle apparaît désormais **en permanence** au lieu de faire un éclair, c'est la réponse que six photos n'ont pas su donner : la marge est le défaut, et cette moitié-là se défait en un commit.

**Et c'est exactement ce qui s'est passé. « En effet c'est pire ».**

La capture est gardée à `docs/testing/captures/bouton-flottant-marge-non-peinte.png`. Le liseré est passé d'un clignotement de deux pixels au clic à **une bande permanente de quatre pixels** le long de tout le bord gauche et du coin haut gauche. Sur une ligne au milieu du logo, sur fond de bureau brun : `49,39,29`, puis **`215,228,241` quatre fois**, puis `102,110,121`, puis le contour du dessin à `9,13,22`.

**Un pixel de fenêtre que la page n'a pas peint n'est pas vide.** C'est la réponse, et il aura fallu rendre le défaut permanent pour l'obtenir, après avoir couru toute une soirée derrière un éclair d'une image. Sur fond noir la même bande valait `203,209,216`, sur fond brun `215,228,241` : elle n'a pas de couleur à elle, **elle éclaircit ce qu'il y a derrière**. C'est du verre dépoli, celui que la boîte à outils allume en posant un flou-derrière sur région vide pour obtenir la transparence par pixel, et il se voit partout où la page ne peint rien.

**Et ça explique enfin la dernière anomalie**, celle qui rendait toutes les mesures contradictoires : vingt-quatre photos prises par le bouton lui-même, dont six pile au bon instant, montraient un bouton irréprochable pendant que l'oeil voyait le défaut. Ce qu'un compositeur ajoute **au moment de composer** n'est pas dans ce qu'on recopie de l'écran. L'instrument n'était pas mal braqué, il est aveugle à cette classe de défaut, et il fallait le savoir plutôt que de continuer à l'affiner.

**Décision : la découpe ne prend plus un seul pixel au-delà de ce que la page peint.** `MARGE` passe de un à zéro. Les bords restent arrondis vers le dehors, ce qui suffit et ne coûte rien : `Math.floor` d'un bord gauche prend le pixel qui **contient** ce bord, et ce pixel-là est peint, en partie, par le lissage du dessin. Un pixel à moitié peint se voit comme un demi-pixel de dessin ; un pixel pas peint du tout se voit comme du verre. Le premier est le lissage qu'on veut, le second était le défaut.

La crainte qui avait fait ajouter ce pixel était le coin, où un rayon arrondi au pixel pouvait mordre dans le dessin. Le calcul a été rejoué sur les nombres réels des deux machines, ceux que le journal écrit : à `MARGE = 0`, les cinq marges restent positives partout, la plus petite valant cinq centièmes de pixel et celle des coins quinze. La découpe contient donc toujours le dessin entier, sans rien prendre autour.

**Et la boîte du bouton redevient celle du dessin.** La fixer à la plus grande des trois tailles était le geste qui a rendu le défaut permanent ; il a servi à le nommer, il n'a plus de raison d'être. Ce qui reste de cette tentative est le bon ordre entre mesurer et poser, qui vaut pour les formes qui changent encore.

**« Très fortement réduit mais il y en a encore », et cette fois c'est le journal qui a donné la suite.** Débarrassé du pixel de marge, il s'est mis à écrire ses lignes de marges à chaque découpe, avec une marge de coin négative partout, de -0,02 à -0,24. Or **ce signe était à l'envers depuis le jour où cette ligne a été écrite.**

La géométrie tient en une phrase : le point d'un coin arrondi le plus proche du coin de sa boîte est celui à quarante-cinq degrés, et il est en retrait de 0,29 fois le rayon sur chaque axe. **Un rayon plus petit est donc moins en retrait, donc il va plus loin dehors.** Le rayon de la découpe étant arrondi vers le bas, il était le plus petit des deux, donc la découpe dépassait du dessin à chaque coin ; et le journal, qui soustrayait là où il fallait ajouter, appelait ça une marge négative, c'est-à-dire l'inverse exact de ce qui se passait. Vérifié sur un cas du journal : il imprimait -0,24 là où la géométrie donne +0,24.

**Cette erreur de signe est ce qui a fait poser le pixel de marge sur les quatre bords**, celui qui s'est révélé être le défaut lui-même. Une ligne de journal fausse coûte plus cher qu'une ligne de journal absente.

**Décision : le signe est corrigé, et le rayon de la découpe est arrondi vers le haut.** Un coin plus rond rentre dans le dessin au lieu d'en dépasser, ce qui est la même règle que `MARGE` appliquée là où elle manquait. Rejoué sur les vingt-trois morceaux que le journal de NOTEBOOK-VICTOR a écrits : vers le bas, la découpe dépasse du dessin aux vingt-trois coins sur vingt-trois ; vers le haut, à douze, et ce qui reste ne vient plus du rayon mais de la marge du bord, qui est la situation ordinaire d'un pochoir posé sur un dessin dont les bords tombent entre deux pixels. Ce que ça coûte de l'autre côté est un quart de pixel mordu à la pointe du coin.

**Et le seuil de la ligne change de sens avec elle.** Elle ne se dit plus quand une marge devient négative, ce qui est désormais l'état normal du coin, mais **quand une marge atteint un pixel entier**, qui est la seule chose qui ne doit jamais arriver : un pixel entier de marge est un pixel de fenêtre que la page ne peint pas, et on sait maintenant ce qu'on y voit.

**Décision : l'appareil photo du bouton est retiré.** Il a servi une soirée, d'abord en demandant à la fenêtre de se redessiner, ce qui ne montre jamais qu'une page juste, puis en recopiant l'écran. Trente-cinq photos, dont une quinzaine prises pile au bon instant, ont toutes montré un bouton irréprochable pendant que l'oeil voyait le défaut, et on sait maintenant pourquoi : ce qu'un compositeur ajoute au moment de composer n'est pas dans ce qu'on recopie de l'écran. **Un instrument aveugle au défaut qu'il vise n'a rien à faire dans un produit**, surtout au prix d'une copie de trois cent vingt pixels de côté sur le fil qui dessine, à chaque agrandissement de la découpe, c'est-à-dire plusieurs fois par ouverture de menu. Ce qui reste de lui est ce qu'il a appris, écrit ici et dans le protocole, et les deux images qu'il a produites, rangées dans `docs/testing/captures`.

**Et un défaut voisin, rapporté en même temps et qui n'est pas celui-ci : le bouton se téléporte et revient.** Les journaux des quatre derniers builds portent tous le même saut, avant comme après les corrections de ce soir : le coin haut droit de cette fenêtre, qui n'est censé jamais bouger, change une fois par session.

**Deux règles décident où le bouton est accroché et elles ne sont pas d'accord.** Celle du coeur, quand la page redemande une taille, dit « là où il est déjà » et la lit sur la fenêtre elle-même. Celle qui suit l'image, appelée à chaque fois que l'image est posée, dit « le coin de l'image plus le décalage rangé ». Tant que les deux coïncident on ne voit rien ; dès qu'elles divergent, le bouton fait l'aller-retour entre les deux.

**Cette piste était la mauvaise, et le journal suivant a donné la vraie.** Les positions relevées ne sont pas des sauts : cette fenêtre fait la largeur du menu et n'en montre que le logo, donc elle est normalement à moitié hors de l'écran, et un bouton traîné à gauche la met à `-853` sans que rien n'aille mal.

**Le vrai mécanisme est le sens d'ouverture, et il tient en trois lignes.** Le menu s'ouvre vers le bas ou vers le haut selon la place ; le logo, lui, ne doit pas bouger d'un pixel. Il est donc en haut de la fenêtre dans un cas et en bas dans l'autre, et **basculer d'un sens à l'autre déplace la fenêtre de toute sa hauteur moins le logo**, neuf cent douze pixels ici, pour que le logo reste où il est. La page et le coeur ne peuvent pas faire ce demi-tour dans la même image : celle qui redessine la première montre le logo à neuf cents pixels de sa place avant que l'autre ne rattrape. **C'est ça, « il se téléporte et il revient ».**

**Et ce qui déclenchait la bascule était le survol.** Le logo grandit de six pour cent sous la souris, le bloc grandit avec lui, la fenêtre gagne trois pixels de hauteur, et trois pixels suffisent à faire changer la réponse à « est-ce que le menu tient en dessous ». D'où une bascule, donc un saut de neuf cents pixels, à chaque fois qu'une main passe sur le bouton posé près du bord.

**Décision : le bouton garde en permanence la plus grande de ses trois tailles, et c'est le dessin dedans qui respire.** La mise en page ne bouge plus, donc la fenêtre ne change plus de hauteur, donc le sens ne bascule plus tout seul. Mesuré dans un navigateur : le bloc et le bouton donnent le même nombre au centième près au repos, au survol et enfoncé, pendant que le dessin passe de 44 à 46,63 puis 42,67.

**Et la découpe, elle, est prise sur le dessin et non sur la boîte.** C'est l'erreur de la première version de cette idée, qui avait rendu le liseré permanent : la boîte étant plus grande que le dessin, la découpe contenait trois pixels que la page ne peint jamais. Les deux choses sont séparées maintenant, chacune mesurée sur ce qui la concerne.

**Et le décalage d'une image posé plus tôt est retiré.** Il devait empêcher la découpe de courir devant ce que la page peint ; il n'a pas enlevé le liseré, qui venait d'ailleurs, et il retardait d'une image de plus le rattrapage du sens d'ouverture, donc il allongeait le saut. Ce qu'il protégeait est protégé autrement et mieux : la découpe ne prend plus un seul pixel que la page ne peigne pas, ni sur les bords ni dans les coins, donc une découpe posée une image trop tôt ne montre que le lissage du dessin une image trop tôt, ce qui ne se voit pas.

**« Il y en a encore », sur un bouton dont la découpe ne prend pourtant plus rien de trop. La cause est de la virgule flottante, et il a fallu se dédire pour l'attraper.**

Le journal de NOTEBOOK-VICTOR l'écrit noir sur blanc : `découpé (-47, 2, -1, 37) ; marges g 0.50 h 0.50 d 1.00 b 0.25`. Une marge de **1,00 pixel exactement** au bord droit, et `b 1.00` sous la carte du menu. Un pixel entier de marge est précisément ce qui ne doit jamais arriver, et on sait maintenant ce qu'on y voit.

**Le bord en question tombe pourtant pile sur un vrai pixel.** L'écran du fond du logo a son bord droit à 424/440 du dessin ; à 125 % le logo fait 55 pixels réels, et 424/440 x 55 = 53 tout rond. Mais le calcul passe par 44/440, qui n'existe pas en binaire, donc ce bord sort à **-1,9999999999999574** au lieu de -2, et `Math.ceil` réclame là-dessus **une colonne entière** que la page ne peindra jamais. Quatre nombres de journal, tous les quatre sortis d'un seul écart de quatre à la puissance moins quatorze.

**Décision : les bords et le rayon sont calés sur un grain d'un 1024e de pixel avant d'être arrondis.** Le grain est choisi entre deux bornes. Au-dessus du bruit : celui du calcul est de l'ordre de 1e-13, mais `getBoundingClientRect` rend ses nombres en simple précision, donc un bord réellement posé sur le pixel 943 revient à 943,0000305, et jusqu'à 2,4e-4 sur les grandes coordonnées d'un écran 4K ; un millionième de pixel ne rattraperait pas la rangée sous la carte, un 1024e, qui vaut 9,8e-4, est quatre fois au-dessus. En dessous de la vraie géométrie : la mise en page ne connaît pas plus fin que le 64e de pixel de page, ce qui fait 20, 24 et 28 /1024es de pixel réel à 125, 150 et 175 %, donc tous les vrais bords sont déjà des multiples exacts du grain et le calage ne leur fait rien. Une puissance de deux parce qu'elle est exacte en binaire : le calage lui-même n'ajoute pas d'erreur.

**Et il faut dire qu'on s'est dédit.** Cette piste a été trouvée, puis abandonnée, et Victor a été prévenu qu'elle était fausse. Ce qui l'avait « réfutée » était un balayage de trois millions de positions bâti sur une **expression réécrite**, plus propre que celle du code, et dont les erreurs s'annulaient autrement. Le contre-essai a repris l'expression réelle et a **reproduit le journal de Victor chiffre pour chiffre**, les `-1,9999999999999574` et la découpe `(-47, 2, -1, 37)` compris. Une réfutation bâtie sur une expression réécrite ne réfute rien : ce n'est pas le code qu'elle mesure. La leçon est la même que celle des captures d'écran, un cran plus loin.

**Deux mesures sont ajoutées avec, parce qu'il en reste.**

La première : **le journal ne disait jamais rien de la carte du menu.** Sa ligne de marges ne s'écrit qu'à la construction du bouton, où la carte n'existe pas encore, puis seulement si une marge atteint un pixel entier. Or c'est elle qui portait le `b 1.00`, sur le plus long bord du dessin. Elle se dit maintenant **la première fois qu'un morceau apparaît**, et pas seulement à la toute première découpe.

La seconde : **tout ce que la page mesure se compte depuis `clientWidth`**, qui est un entier de pixels de page, tandis que le coeur repose la forme depuis le bord droit réel de la fenêtre, qui est un entier de vrais pixels. Les deux ne tombent au même endroit que si la largeur divisée par l'agrandissement tombe juste ; sinon toute la découpe glisse d'une fraction de pixel, des pixels à demi peints deviennent des pixels pas peints du tout, et un halo devient un trait franc. C'est la seule chose qui expliquerait qu'un même bouton paraisse propre sur une machine et sale sur l'autre. La page envoie donc le bord droit qu'elle peint pour de bon, et le journal écrit l'écart.

**Ce qui reste, et qui demandera un choix.** Le calage enlève environ quatre cents pixels de verre sur les scènes du journal, dont la colonne permanente que Victor voit et la rangée sous la carte du menu. Après lui, le bouton est irréprochable à 125 % au repos et très propre à 150 % ; à 175 % il ne l'est pas encore. Deux chemins restent et ils ne coûtent pas la même chose. Le premier est un **essai de diagnostic** : rendre le défaut permanent une seconde fois avec huit pixels de marge, retirer l'attribut de calque, puis bâtir la fenêtre sans transparence, en mesurant à chaque fois avec un instrument qui voit ce que le compositeur ajoute, Windows.Graphics.Capture ou DXGI, et jamais une recopie d'écran, qui est aveugle à cette classe de défaut. Il dit si ce verre peut être éteint du tout. Le second est un **repli** : une jupe opaque d'un pixel et demi tout autour du dessin, qui ne laisse aucun verre nulle part mais durcit le bord et le rend inégal, c'est-à-dire qui échange le défaut d'aujourd'hui contre celui du tout début.

**Décision : les trois réglages soupçonnés sont éteints un par un, et on regarde.** C'est la première des deux routes ci-dessus, choisie par Victor, et elle est bâtie comme un instrument à part, `trial.rs`, pour qu'elle s'enlève d'un seul geste comme l'appareil photo avant elle.

**Ce qui la rend lisible tient en un mot : le carré.** Le défaut fait deux pixels le long d'un dessin, et huit explications ont été plaidées sur des photographies de ces deux pixels, les huit fausses. La fenêtre est donc découpée, pour l'expérience, sur un **carré de quatre logos de côté** au lieu du dessin. Tout ce qui est dedans et qui n'est pas le logo est de la fenêtre que personne ne peint : deux cents pixels au lieu de deux, et plus personne n'a à plisser les yeux.

**Cinq façons de bâtir la fenêtre, une par session, dans l'ordre, et le journal dit laquelle tourne.** Le bouton tel qu'il est, qui sert de témoin ; le carré ; le carré sans le calque ; le carré sans la transparence ; le carré sans le fond noir. Une session par essai parce que la fenêtre du bouton naît et meurt avec la session : c'est le seul endroit où ces réglages se posent, et les changer sur une fenêtre vivante est justement le genre de manipulation dont le résultat ne prouve rien.

**Un seul réglage change d'un essai à l'autre**, ce qui est toute la différence entre une expérience et une bidouille. Et le nom écrit dans le journal est **calculé à partir des réglages** plutôt qu'écrit à côté d'eux : un nom et une liste d'interrupteurs tenus séparément finissent par décrire la mauvaise session, et la seule valeur de ces cinq lignes est qu'on puisse les croire.

**Ce que chaque réponse voudra dire**, écrit d'avance pour ne pas le décider après coup : un carré pâle au deuxième essai, c'est le défaut reproduit en grand ; un carré qui devient franchement transparent quand on éteint un réglage, c'est le coupable ; un carré qui devient franchement opaque, c'est un réglage qui n'est pas le coupable mais qui est ce qui rend la fenêtre transparente du tout ; et trois essais identiques au deuxième, c'est qu'aucun des trois n'est en cause et que le verre vient d'ailleurs. Ce dernier cas est une réponse lui aussi, et il ferme trois portes d'un coup.

**Et l'expérience a répondu du premier coup, contre ce qui était écrit ici.**

Cinq captures, dans l'ordre, sur PC-VICTOR à 175 % : **rien du tout aux essais 2, 3 et 5**, et un carré **noir et opaque** au quatrième. Le carré du quatrième essai se lit au pixel près : la partie qui déborde sur la fenêtre blanche d'en face fait cent quatre-vingts pixels de large, ce qui est exactement ce que quatre logos donnent une fois la partie posée sur la bande noire retirée. **La découpe en carré a donc bien été appliquée aux quatre essais**, et aux trois qui gardent la transparence elle ne se voit pas.

**Un pixel de fenêtre que la page ne peint pas ne montre rien.** C'est l'inverse de ce que ce journal affirme trois paragraphes plus haut, et c'est mesuré au lieu d'être raisonné : deux cents pixels de fenêtre nue, sur fond noir, invisibles. **La thèse du verre dépoli est fausse**, et avec elle l'explication vendue à Victor après la capture `bouton-flottant-marge-non-peinte.png`. Ce qui restait de cette capture est son fait brut, une bande pâle apparue quand la découpe a été élargie de trois pixels ; ce qui tombe est l'explication qu'on en avait tirée.

**Ce que l'essai ne dit pas encore, et c'est un défaut de sa conduite.** Le bouton était posé sur la **bande noire** que l'image laisse à droite. Sur du noir, une fenêtre opaque au fond noir et une fenêtre transparente donnent le même pixel : les essais 3 et 5, qui éteignent le calque et le fond, ne prouvent donc rien. Le protocole le dit désormais : **le bouton doit être posé sur du clair**. Seul l'essai 2 est concluant tel quel, et c'est celui qui compte.

**Et la page a été mesurée de son côté, dans un navigateur, ce qui ferme la porte suivante.** Le dessin rendu à 125, 150 et 175 %, sur fond noir et sur fond blanc, ligne par ligne au bord gauche et au bord droit : à l'extérieur du dessin, **le fond, exactement, sans un pixel intermédiaire**, puis le lissage du contour, puis le contour à `9,13,22`, puis l'or. Rien de pâle nulle part. Le premier pixel peint tombe à deux pixels du bord de la boîte à 125 %, ce qui est au centième près ce que le dessin annonce, les traits de contour du SVG débordant de quatorze unités sur quatre cent quarante. **La page ne peint donc rien autour du dessin**, et le liseré n'est pas un halo du logo.

**Et la question a changé de nature, parce que Victor a dit quand il voit le défaut : « le liseré n'apparaît que quand je clique sur le FAB ou que je le déplace ».** Jamais au repos. Ce n'est pas un détail, c'est un autre défaut que celui qu'on cherchait depuis deux jours : il ne se montre qu'aux moments où la fenêtre est **redécoupée**. Le protocole disait de ne pas cliquer, donc les cinq captures ne pouvaient pas le montrer, et l'accord entre les cinq ne voulait pas dire ce qu'on en avait tiré.

**Décision : un sixième essai, et c'est peut-être aussi la correction.** La fenêtre est découpée **une seule fois**, sur un rectangle contenant tout ce que la page peut dessiner, et plus jamais pendant que le logo grandit, rétrécit ou voyage. Si le liseré part avec, la découpe répétée est la faute.

**Et cette idée n'est pas un pis-aller, elle découle de la mesure.** Une découpe ne sert plus qu'à laisser passer les clics : ce qu'elle contient et que personne ne peint est invisible, c'est mesuré. Toute la raison qui l'obligeait à épouser le dessin au centième de pixel, la crainte du verre, n'existe plus. Un masque n'a qu'à contenir ce que la page peint. Il reste à le changer entre menu fermé et menu ouvert, sinon le bouton avalerait les clics sur toute la surface du menu replié, mais cela fait deux découpes par session au lieu de plusieurs par image de survol.

**Et l'essai a répondu, et c'est enfin le bon défaut.** Découpée sur un rectangle au lieu du dessin, la chose n'est plus un liseré : c'est **un carré blanc derrière le logo, pendant le clic**. Le liseré n'a donc jamais été un liseré. **C'est toute la fenêtre qui devient blanche le temps d'une découpe**, et une découpe collée au dessin n'en laissait passer qu'un trait de deux pixels. Deux jours à mesurer un trait qui était le bord d'une plaque.

**Et ça referme tout ce qui était contradictoire.** Un pixel non peint est invisible au repos, c'est mesuré ; le défaut ne se montre qu'au clic et au déplacement, c'est dit ; les trente-cinq photos prises par le bouton lui-même ne montraient rien parce qu'aucune n'a été prise pendant une découpe ; et le carré de deux cents pixels du premier essai était invisible parce que rien ne le découpait pendant qu'on le regardait.

**Ce qui reste à trouver est quelle couche peint ce blanc.** Le fond de cette fenêtre est un noir pur, donc ce n'est pas elle. Restent la vue web qu'elle porte, qui est une fenêtre à part avec son propre pinceau de fond, et le calque que Windows tient d'elle. **Décision : les essais changent de cible.** Ils ne portent plus sur ce qui rend la fenêtre transparente, question close, mais sur la seule chose que le produit fait à l'instant précis où le blanc paraît : la découpe et le redessin qui la suit. Une découpe vraiment figée, une par forme de la page ; le redessin en disant cette fois que rien ne doit être effacé ; le redessin sans la vue web ; pas de redessin du tout ; et le calque, la seule des trois anciennes pistes qui n'ait jamais été mesurée sur autre chose que du noir.

**Et l'essai figé de la veille ne figeait rien**, ce qui est à écrire : il prenait la boîte du dessin, et la boîte du dessin suit le logo qui grandit et rétrécit. Il redécoupait donc autant qu'avant. Il a servi quand même, et beaucoup, en montrant le blanc en grand.

**Décision : la ligne de découpe dit aussi le rectangle que le système tient.** Elle ne se disait que quand le nombre de morceaux, le sens, l'acceptation ou la taille de la fenêtre changeaient. Une découpe dont la géométrie bouge sans que son nombre de morceaux bouge ne disait donc **rien du tout**, ce qui est exactement ce qui s'est produit la première fois que la fenêtre a été découpée sur une boîte : quatre ouvertures de menu, pas une ligne. Une ligne qui se tait quand ce qu'elle rapporte a changé vaut moins que pas de ligne.

**Et les six essais ont tous répondu non, ce qui est la réponse.** Sans effacement au redessin : le blanc. Sans redessiner la vue web : le blanc. **Sans redessiner du tout** : le blanc. Sans calque : le blanc. Découpe figée : le blanc, en carré. Le blanc n'est donc ni la découpe, ni le redessin qu'on demande après elle, ni le calque, ni le fond de cette fenêtre, ni un pixel que la page ne peint pas. Cinq pistes éteintes une par une, et il tenait bon.

**Il vient d'ailleurs, et de deux fichiers qu'on peut lire.** `wry` pose un sous-classement sur la fenêtre qui porte la vue web et, **à chaque message de redimensionnement**, il rend à cette vue ses limites, par `ICoreWebView2Controller::SetBounds` puis un `SetWindowPos` sur sa propre fenêtre. `tao`, lui, laisse `DefWindowProc` traiter le changement de position, ce qui envoie ce message de redimensionnement à chaque pose de fenêtre où on n'a pas dit que la taille tenait.

**Or la fenêtre du bouton est reposée cent vingt fois par seconde pendant qu'une main la déplace, toujours à la même taille.** Cent vingt fois par seconde, la vue web se voit donc rendre ses limites et rebâtit sa surface ; et une surface en train d'être bâtie montre le fond de la vue web, qui est blanc, jusqu'à ce que le dessin de la page revienne.

**Tout le reste en découle.** Le blanc au clic et au déplacement et nulle part ailleurs : ce sont les deux seuls moments où cette fenêtre bouge ou change de taille. Rien au repos : Windows n'envoie alors rien, position et taille étant inchangées. Un liseré plutôt qu'une plaque : la découpe collée au dessin n'en laisse voir que la marge, et la découpe figée sur un rectangle en a montré le carré entier. Les trente-cinq photos irréprochables : aucune n'a été prise pendant un déplacement. Et le carré de deux cents pixels resté invisible : rien ne bougeait pendant qu'on le regardait.

**Décision : on dit à Windows ce qui est vrai, à savoir que la taille n'a pas changé.** La fenêtre est posée avec le mot qui le dit dès que sa taille est celle qu'elle a déjà. Ce n'est pas un contournement, c'est la vérité qui manquait : le geste demandait un redimensionnement à chaque pas d'un déplacement qui n'en contient aucun. Ça enlève aussi cent vingt remises de limites par seconde à une vue web pendant qu'on traîne le bouton, ce qui n'était bon pour personne.

**Et l'instrument reste, réduit à deux essais**, pour que la différence se voie sur la même machine à la suite : le bouton corrigé, puis le bouton retaillé à chaque pas comme avant. Il part quand Victor a vu les deux.

**Et ça n'a rien changé non plus : le liseré est là dans les deux essais.** L'explication était pourtant lisible dans les deux bibliothèques, et elle était fausse quand même. Ce qui reste d'elle est gardé pour ce qu'il vaut tout seul : sans ce mot, Windows envoie un redimensionnement à chaque pas d'un déplacement, et la boîte à outils rend à la vue web ses limites à chaque fois, cent vingt fois par seconde, pour une fenêtre dont la taille n'a pas bougé. C'est du travail que personne n'a demandé. Mais le commentaire qui lui attribuait le blanc est réécrit : **une explication fausse laissée dans le code vaut moins que pas d'explication du tout**, et ce fichier l'a payé cinq fois.

**Sept pistes éteintes, sept fois non.** La découpe refaite à chaque image ; la découpe figée pour toute la session ; le redessin sans effacement ; le redessin sans la vue web ; pas de redessin du tout ; le calque ; le message de redimensionnement. Chacune dans une session à elle, chez Victor, et le blanc à chaque fois.

**Et la page est hors de cause, mesurée et non supposée.** Le dessin rendu dans un navigateur à 125 et 175 %, sur fond noir et sur fond blanc, au repos **et arrêté net à sept endroits de son animation de survol** : le pixel le plus clair des quatre pixels qui entourent le dessin vaut `0,0,0` dans tous les cas. La page ne peint rien autour du logo, jamais, même en plein mouvement. Ce qui ferme aussi l'idée d'un halo blanc que produirait le redimensionnement d'une image à transparence, qui était la piste suivante.

**Décision : il ne reste qu'une chose, et c'est le déplacement.** C'est la seule chose que le produit fait pendant qu'un bouton est cliqué ou traîné et qu'il ne fait pas au repos : la fenêtre est posée cent vingt fois par seconde tant qu'une main la tient. Quatre essais, quatre façons de la déplacer, la dernière étant de ne pas la déplacer du tout.

**Et une capture du défaut, demandée en fichier, vaudrait plus que les quatre.** Quatre explications de suite ont été bâties sur une description et les quatre étaient fausses. Personne n'a encore mesuré un seul pixel de ce liseré : ce qui a été mesuré, c'est tout ce qu'il n'est pas.

**Décision : la ligne du bord droit est corrigée, parce qu'elle comparait deux instants.** Elle tenait le bord peint par la page contre la largeur que la fenêtre **allait** prendre, alors que la page mesure toujours dans la fenêtre telle qu'elle **est**. Elle a donc écrit `1344.00 px de fenêtre que la page n'atteint pas` sur un bouton parfaitement placé. Elle dit maintenant les deux nombres, la fin de la page et la fin de la fenêtre, sans rien en conclure, et elle se dit quand la paire change au lieu de se dire quand la taille change, ce qui est le seul moyen de l'obtenir une fois tout posé. Une ligne de journal fausse coûte plus cher qu'une ligne absente, et c'est la cinquième fois que ce fichier l'écrit.

**Et le déplacement non plus, ce qui fait onze.** Le dernier essai clouait la fenêtre sur place, le bouton refusait de suivre la main, et le liseré était toujours là. Onze pistes, onze fois non.

**Décision : la vue web sort du logo.** C'est la seule couche que ces onze essais n'ont jamais éteinte, parce qu'ils portaient tous sur ce que **nous** faisions à la fenêtre et jamais sur ce que le navigateur y faisait. C'est aussi la seule dont le fond à elle est blanc. Victor l'a demandé en ces termes, après avoir tout essayé : « fais moi le FAB en natif pour voir ».

**Et ce qui part avec elle est bien plus qu'un navigateur.** La fenêtre du logo est désormais **habillée par l'image qu'on lui donne** : on remet à Windows un rectangle de pixels portant chacun sa transparence, et c'est toute la fenêtre. Il n'y a plus de forme à découper, la forme étant la transparence ; plus de fond à effacer, puisque rien n'est jamais effacé ; plus de cadre ; et plus de clics à laisser passer, le système les laissant déjà passer partout où l'image est claire. **Quatre des défauts que ce bouton porte depuis sa naissance ne peuvent plus se produire du tout**, et la moitié du code qui les combattait s'en va avec.

**Le dessin est calculé, pas redimensionné.** Chaque pixel est déduit de la géométrie du fichier `zyrdesk.svg`, dont les coordonnées sont reprises telles quelles : un rectangle arrondi sait exactement quelle part de chaque pixel il couvre, et c'est ce qu'est un bord lisse. Il n'y a plus nulle part de pochoir à un bit par pixel, qui était la seule chose qui ait jamais donné un bord en escalier à ce bouton.

**Ce qui reste dans la vue web est le menu**, qui est de la vraie interface et n'a rien à faire dessiné à la main. Il ne se déplace jamais et n'existe que pendant qu'il est ouvert. Sa fenêtre garde la place du logo dans sa mise en page, pour que le menu s'ouvre exactement où il s'ouvrait, mais elle ne peint plus rien dedans : menu fermé, elle ne dessine rien, elle est découpée sur rien, et les clics la traversent en entier.

**Et une seule ancre pour les deux fenêtres**, posées dans le même geste : c'est ce qui les empêche de jamais être en désaccord sur l'endroit où se trouve le bouton.

**Il n'y a pas survécu. « ENFIN CA MARCHE ».**

**C'était donc bien la vue web**, et l'élimination avait raison là où onze raisonnements s'étaient trompés. Ce qui se voyait n'était pas un liseré mais le fond blanc d'un navigateur, laissé une image à l'écran chaque fois qu'il refaisait sa surface, et la découpe collée au dessin n'en laissait passer qu'un trait de deux pixels. Trois jours à mesurer le bord d'une plaque.

**Deux fautes de plus, corrigées le même jour, et elles valent d'être écrites.** La première : une forme vide est une forme, et c'est celle que la fenêtre du menu porte le plus souvent depuis que le logo est ailleurs. Lue comme « rien à faire », elle laissait cette fenêtre sans découpe du tout, ce qui pour une fenêtre ne veut pas dire rien mais tout : quatorze cents pixels de rectangle nu en travers de la session. La seconde : les trois tailles du logo étaient lues comme des fractions de sa taille de repos alors que sa fenêtre est bâtie à la plus grande, si bien qu'il était dessiné six pour cent trop gros et perdait son côté droit sous la souris.

**Et ce que la chasse laisse comme leçon, en une ligne : les mesures ont eu raison, les raisonnements ont eu tort.** Chaque explication bâtie sur une description a été démentie ; chaque chose éteinte une par une a fini par désigner la bonne. Ce qui a coûté le plus cher n'est aucune des douze pistes, c'est le temps passé à en plaider avant d'en éteindre.

**Décision : les explications démenties sortent du code.** Le commentaire qui installait `MARGE` racontait le verre dépoli, celui du grain disait tenir « le liseré que Victor voit », et la ligne de journal des marges annonçait rattraper le défaut. Les trois gestes restent, tous justes, mais pour la raison qui est vraie : une découpe n'a qu'un travail, contenir ce que la page peint et rien de plus, parce que ce qu'elle contient au-delà attrape les clics.

## D102. L'interface sort de la vue web, morceau par morceau, en commençant par le menu du bouton flottant (2026-09-01, pendant M4)

**Demandé par Victor, dans ces termes** : « maintenant qu'on a commencé à faire ça en natif fais moi aussi le menu du fab en natif on va retirer bout par bout le webview ça me fait chier ce webview depuis le début ». Et pour la manière : « pars du principe que tout sera migré en natif donc anticipe si y'a besoin ».

**Pourquoi maintenant et pas plus tard.** L'interface d'aujourd'hui a été faite vite pour qu'il y ait quelque chose à cliquer, et elle sera refaite de toute façon avant la sortie. Un déménagement fait pendant qu'on refait de toute façon coûte le déménagement seul ; fait après, il coûte deux fois l'écran.

**Ce que ça n'est pas.** Ce n'est pas un doute sur la vue web en général : c'est la conclusion de D101, où trois jours ont été passés sur un défaut qui n'appartenait ni au produit ni à Windows mais au navigateur embarqué, et sur une fenêtre où le produit avait besoin de choses qu'un navigateur ne rend pas : la transparence par pixel, un clic qui traverse, une fenêtre qui ne redessine jamais rien qu'on n'ait pas peint.

**Décision : une seule couche de dessin pour tout le produit.** `paint.rs` n'est pas taillée sur le premier écran qui la demande : elle sait remplir, contourner, ombrer, écrire et poser une icône, et le logo n'en emploie que deux gestes. Une couche taillée sur son premier client se rouvre à chaque suivant, et une couche qu'on rouvre est une couche dont personne ne connaît plus les règles.

**Dessinée par le processeur, et c'est voulu.** Victor : « dans ma tête ça résonne par perte de performances ». La carte graphique décode déjà de la vidéo en quatre mille par soixante ; lui ajouter le dessin d'une carte de menu serait mettre un client de plus dans la file la plus longue du produit. Une carte coûte deux ou trois millisecondes de processeur, et seulement quand quelque chose change : à l'ouverture, au passage de la souris d'une ligne à l'autre, à la seconde qui fait bouger les chiffres. Zéro le reste du temps. C'est aussi ce qui évite d'avoir à survivre à la perte d'un appareil graphique, ce qui arrive précisément quand un pilote redémarre, c'est-à-dire au pire moment d'une session.

**Décision : le système de design reste écrit une seule fois, dans `design.css`, et Rust le lit à la compilation.** Deux copies d'une palette, ce sont deux palettes, et la première couleur changée dans l'une est le jour où le produit cesse de se ressembler. La règle s'entretient toute seule : **la palette est exactement ce que le thème clair redit**, et tout ce qu'il ne redit pas devient une constante commune. Le jour où la dernière page s'en va, la source de ces valeurs revient dans Rust et rien d'autre ne bouge.

**Décision : les icônes sont reprises telles quelles, pas redessinées.** Le lecteur de chemins comprend ce dont les icônes du produit se servent et rien de plus : aller à, tracer jusqu'à, à l'horizontale, à la verticale, un arc, refermer. Une lettre inconnue arrête la lecture plutôt que d'être sautée : une icône à moitié dessinée ressemble à un défaut, une icône absente à un oubli, et le second se cherche. Une icône transcrite à la main est une icône qui finit par ne plus être la même.

**Décision : une seule promenade décrit la carte, lue par le dessin et par la souris.** Chaque ligne y reçoit sa place une fois. Une carte dont les lignes sont dessinées à un endroit et cliquées à un autre est une carte qui rend le mauvais menu, et c'est le genre de faute qui n'apparaît qu'à un agrandissement d'écran donné.

**Décision : les combinaisons de touches sont écrites comme elles sont gravées.** Le produit retient la **place** d'une touche et non le signe dessus, parce que la touche à gauche des chiffres porte « ² » en France et « ` » ailleurs. La page refait le chemin en sens inverse en demandant au navigateur ce qu'il sait du clavier ; le menu dessiné le demande à Windows. Écrire `Alt+Backquote` dans un menu serait exact et illisible.

**Ce qui reste dans la vue web à cette étape**, dit dans le journal à chaque ouverture plutôt que masqué : les lignes à interrupteur, le curseur du débit, les deux sous-menus, et la ligne rouge qui porte un refus. Tant qu'elle est là, un refus venu de la carte dessinée ne va qu'au journal : deux endroits pour la même phrase, ce serait deux phrases.

**Et le menu web reste ouvert au clic gauche pendant tout le déménagement**, la carte dessinée s'ouvrant au clic droit. C'est ce qui permet de les comparer côte à côte sur la même machine, ce qui a déjà servi : la carte tombait vingt pixels trop bas et vingt trop à gauche, la fenêtre étant plus grande que la carte de tout ce que l'ombre déborde.

**Deux fautes à écrire, toutes deux du même genre.** Les quatre mesures de la barre ont d'abord été **inventées** au lieu d'être lues dans la page : « Latence, Réseau, Débit, Images » là où le produit dit « Décodage, Encodage, Réseau, Débit ». Et le trait de séparation allait d'un bord à l'autre parce que sa marge latérale n'avait pas été relue : un trait qui traverse coupe la carte en deux au lieu de séparer deux groupes. Les deux fois, la faute est d'avoir écrit de mémoire ce qui était déjà écrit ailleurs.

**Ce que ça dit pour Linux, puisque la question viendra.** La couche de dessin est le seul morceau à réécrire par système : ce qui décrit l'interface, ses lignes, ses icônes, ses couleurs et ses mesures, ne connaît pas Windows. Et tout ce qui entoure ce bouton, la fenêtre qui flotte, les clics qui traversent, la fenêtre du moteur portée dans la nôtre, les raccourcis pris au système, est déjà propre à Windows et l'aurait été avec ou sans navigateur.

## D103. Une icône à moitié dessinée est un défaut qui ne se dit pas, donc elle se dit (2026-09-01, pendant M4)

**Le symptôme, en photo.** L'icône « Masquer ce bouton » du menu dessiné ne ressemblait à rien : un trait en biais et un point. Victor : « l'icône masquer est mal faite, on comprend pas ce que c'est comme logo. »

**La cause, mesurée et non supposée.** Le lecteur de chemins comprenait sept commandes du langage SVG. Les icônes du produit en emploient huit : celle qui manquait est la **courbe de Bézier**, et une seule icône s'en sert, le contour de l'oeil barré. Un passage sur les dix-sept dessins de la page le dit en une ligne : `non lu : Cc`, une fois, sur ce chemin-là et sur aucun autre.

**Ce qui a permis à ce défaut de passer.** Une icône est faite de plusieurs traits, chacun un chemin à part. Celui qui ne se lisait pas disparaissait, **les autres restaient**, et ce qui s'affichait était une icône méconnaissable dont rien nulle part ne disait qu'elle était incomplète. Le commentaire du lecteur promettait pourtant le contraire : « une icône absente à un oubli, et le second se cherche ». La promesse n'était pas tenue.

**Décision : la courbe est ajoutée, et un chemin illisible se dit dans le journal.** Une fois, et retenu comme illisible pour ne pas se redire à chaque image. Les deux vont ensemble : la première moitié répare l'icône d'aujourd'hui, la seconde répare la façon dont on trouvera la prochaine.

**Et ce que ça confirme, une fois de plus dans ce fichier : ce qui n'est pas dit ne se cherche pas.** Trois jours de chasse au liseré blanc tenaient à la même chose.

## D104. Un rôle employé et jamais défini ressemble à un rôle défini (2026-09-01, pendant M4)

**Trouvé en portant les interrupteurs du menu.** La feuille du bouton écrit `color: var(--sur-accent)` sur le côté allumé d'un interrupteur, et **`--sur-accent` n'existe nulle part**. Le navigateur remplace alors par ce qui est hérité, c'est-à-dire la couleur du texte ordinaire : du texte clair sur du bleu clair en thème sombre, du texte sombre sur du bleu foncé en thème clair. Ça se lit mal dans les deux, et rien ne signale une faute.

**Décision : le rôle est créé dans le système de design, pas contourné.** Une couleur d'accent n'est pas un fond de texte tant qu'on n'a pas dit ce qui se lit dessus ; sans ce rôle, chaque écran le devine à sa façon. Défini dans les deux thèmes, il rejoint la palette tout seul, la règle étant que **la palette est exactement ce que le thème clair redit**. La page et le menu dessiné en profitent du même coup, ce qui est le but de n'avoir qu'une source.

## D105. Ce qui vit dans le menu ne vit que pendant qu'on le regarde (2026-09-01, pendant M4)

**Les quatre chiffres.** Le moteur écrit une ligne par seconde dans un fichier ; la carte la lit tant qu'elle est ouverte, et pas une seconde de plus. Des chiffres que personne ne regarde ne valent ni le fichier ni le réveil. La lecture se fait hors du fil qui dessine, et ce fil-là ne reçoit que du texte déjà mis en forme : la mise en forme est ainsi faite une fois par seconde et non une fois par image.

**Le tour de veille porte un numéro**, qui change à chaque ouverture et à chaque fermeture. Sans lui, ouvrir et refermer vite laisserait deux veilles derrière la même carte, et une carte disparue avec sa session en laisserait une pour toute la vie du programme.

**Les trois interrupteurs se relisent, ils ne se retiennent pas.** Le mode de la souris et les touches système sont ce que ce programme croit, parce que c'est lui qui les bascule et que le moteur ne dit jamais où il en est ; le son se demande au mélangeur de Windows, qui le sait et qui est ouvert à tout le monde. Relus à chaque ouverture de la carte et après chaque bascule : un interrupteur qui montre ce qu'il croit plutôt que ce qui est est un interrupteur qu'on ne croit pas deux fois.

**Et la carte reste ouverte quand on bascule**, là où une action la referme. On regarde l'image après avoir basculé, et rouvrir le menu pour la ligne d'à côté ferait deux gestes pour un réglage.

## D106. Une mesure prise dans une boîte démesurée ne vaut rien (2026-09-01, pendant M4)

**Le symptôme, en photo.** Les interrupteurs du menu dessiné étaient écrasés à la largeur de leur seule marge : « Bureau » s'y coupait en « Bur / eau », et la carte était pourtant assez large, avec du vide à gauche d'eux.

**Deux fautes en une, et la même racine.** La première : `ecris` réglait le calage du texte **sur la police partagée**, celle-là même dont les mesures se servent. Une mesure prise juste après un texte aligné à droite était donc prise dans une boîte alignée à droite. La seconde : cette boîte faisait la moitié du plus grand nombre représentable, où un mot de soixante pixels ne pèse plus rien du tout, le calcul ayant perdu à cette échelle-là toute précision.

**Décision : une police par taille, par graisse et **par calage**, réglée à sa fabrication et jamais après.** Ce qui la partage ne la change plus. Et les mesures se prennent dans une boîte large mais finie, assez pour qu'aucun mot n'aille à la ligne et pas plus.

**Et l'écriture d'une ligne se mesure, elle ne se déduit pas.** La barre des mesures était plus tassée que celle de la page : le texte y était empilé sur sa **taille** de caractère quand une page l'empile sur la **hauteur de sa ligne**, laquelle vaut environ quatre tiers de la taille et est décidée par la police. Elle est maintenant demandée à la police, une fois, à l'ouverture.

## D107. La fenêtre suit la carte, ce qu'une vue web ne savait pas faire (2026-09-01, pendant M4)

**Le problème posé par les lignes qui vont et viennent.** Le menu porte trois lignes qui ne sont pas toujours là : l'écran de l'hôte quand la machine d'en face en a plusieurs, la liste des tailles, et « Appliquer » quand ce qui est choisi n'est pas ce qui est à l'écran. La vue web y répondait en bâtissant sa fenêtre à la plus grande taille jamais nécessaire et en ne la réduisant plus jamais, parce que **chaque changement de taille découvrait une bande que la page n'avait pas encore peinte** : c'était le clignotement.

**Décision : la fenêtre est remesurée à chaque dessin et suit ce que la carte demande.** Ça ne peut rien faire clignoter : l'image et la taille sont remises à Windows dans le même geste, donc il n'existe pas d'instant où la fenêtre soit grande sans être peinte. C'est précisément ce qu'une vue web ne sait pas faire, et c'est la deuxième chose que le dessin natif rend possible après la transparence par pixel.

**Elle est accrochée par son bord droit et par celui d'où le menu s'ouvre**, qui sont les deux seuls que personne ne doit voir bouger, et ce sont ceux-là mêmes que la pose calcule : les deux tombent d'accord sans se parler.

**Et les sous-menus s'ouvrent à gauche, dans la même fenêtre.** Pas de deuxième fenêtre : ce qui n'est pas dessiné ne se voit pas et n'attrape aucun clic, donc un panneau fermé ne coûte rien du tout. La fenêtre est mesurée pour le **plus large** des panneaux et non pour celui qui est ouvert, sinon ouvrir une liste déplacerait tout le reste au même instant.

## D108. L'accent du produit est l'or du logo (2026-09-01, pendant M4)

**Demandé par Victor** : « les couleurs y'a du bleu, essaie plutôt de partir sur le thème du logo ZyrDesk, avec ce jaune / blanc / noir ».

**Décision : `--accent` devient l'or de `zyrdesk.svg`, repris au signe près.** Un produit dont la marque dit une couleur et dont l'interface en dit une autre est un produit qui se présente deux fois. Comme tout passe par le système de design, les cinq rôles de la famille changent en un seul endroit et tout le produit suit, l'accueil comme le menu dessiné.

**Le noir du logo est ce qui s'écrit dessus.** Le blanc ne tient pas sur cet or-là. C'est le rôle `--sur-accent` de D104, et il y avait déjà deux endroits qui écrivaient `#ffffff` en dur sur l'accent : ils nomment le rôle maintenant.

**Le thème clair descend l'or jusqu'à se lire sur du blanc.** L'or du logo y est trop clair pour porter du texte, et un accent qu'on ne lit pas n'est plus un accent.

**Et l'attention penche vers l'orange, ce qui n'est pas un détail.** Elle était un jaune ambré, à un cheveu du nouvel accent. Deux jaunes voisins dont l'un appelle le clic et l'autre prévient ne se distinguent plus, et c'est justement celui qui prévient qu'il ne faut pas rater.

## D109. Le menu web s'en va, et avec lui mille sept cents lignes (2026-09-01, pendant M4)

**Demandé par Victor**, une fois les deux menus comparés côte à côte : « je vois pas d'autre raison de garder l'ancien menu, tu peux le supprimer et mettre le nouveau sur le clic gauche ».

**Ce qui part avec la page.** La fenêtre du bouton n'existait que pour porter ce menu. Elle emportait avec elle : la découpe et tout ce qui la mesurait, la disait et la refaisait ; la conversation où la page mesurait son propre dessin et où le coeur redimensionnait la fenêtre autour ; l'attente qu'une page finisse par parler et les trois tentatives quand elle ne parlait pas ; la transparence demandée en deux moitiés ; sept commandes ; et deux notions du sens d'ouverture, ce qu'on voulait et ce que la page avait dessiné, qu'il fallait tenir séparées parce qu'elles étaient en désaccord le temps d'une image. **Mille sept cents lignes de moins pour la même interface.**

**Et un souci de moins qui ne se répare pas, il disparaît.** Le menu ne prend plus le clavier : la carte n'est jamais activée et ne porte aucune page qui prendrait le focus. Toute la mécanique qui rendait le clavier à l'image en refermant le menu n'a plus d'objet.

**Le clic gauche ouvre le menu, et le geste du logo est intact** : un clic simple ouvre, un déplacement déplace, et l'animation de la prise est celle qu'elle a toujours été. Le clic droit qui servait à comparer s'en va avec ce qu'il comparait.

**Le sous-menu perd son titre**, demandé aussi : la ligne qui l'ouvre est en face, son chevron s'est retourné vers lui, et la cliquer à nouveau referme. Un titre qui redit le mot d'à côté prend une ligne pour n'apprendre rien.

**Et la question au loin se repose jusqu'à ce qu'elle soit répondue.** Ce que la machine d'en face sait encoder n'est connu qu'une fois son moteur démarré et le chemin en train de servir la session : posée une seule fois à l'ouverture du bouton, la question tombait toujours avant, et le menu proposait un codec que cette machine-là ne sait pas faire. Le journal du service le montre à la seconde près. Elle est reposée une fois par seconde tant que la réponse manque, et plus du tout ensuite.

## D110. L'accueil sort de la vue web, et il ne reste plus de navigateur nulle part (2026-09-01, pendant M4)

**Demandé par Victor**, une fois la vue web réduite au seul accueil : « si il reste que l'accueil vas y ducoup migre en full natif ».

**Ce qui reste de la boîte à outils.** Une fenêtre, sa boucle d'événements et l'icône de zone de notification. Elle est maintenant construite **nue** : plus aucun navigateur n'est ouvert dans le produit, et son dedans est une toile que ce programme peint, comme le logo et le menu de la session. Les vingt-cinq commandes qui existaient pour qu'une page pose ses questions n'existent plus : ce sont des appels. Les événements qu'une page écoutait sont des appels aussi.

**Ce qui a été gagné en route.** La couche de dessin a appris ce qu'une vraie page demande : une plume qui porte ensemble la taille, la graisse, le calage, la famille et ce qu'un mot fait quand il ne tient pas ; l'espace entre les signes, que le système de design réclame pour les étiquettes en capitales et pour le code d'appairage ; la hauteur d'un bloc replié à une largeur donnée, sans quoi on n'empile pas des paragraphes ; le trait en pointillés de ce qui attend d'être rempli ; et de quoi se verser dans une fenêtre ordinaire, encadrée et opaque, là où une fenêtre à calque reçoit son image et sa place en un seul geste.

**Mesurer et dessiner sont la même marche.** Ce qu'un dialogue prend de haut est ce que ses lignes prennent : la marche se fait une fois muette pour compter, une fois pour poser. Une deuxième arithmétique écrite à côté se répondrait juste jusqu'au premier mot rallongé.

**Les trois champs de saisie sont ceux de Windows**, et c'est le seul endroit du produit qui emprunte un objet du système. Écrire du texte est aussi le seul endroit où le système fait mieux que nous : le curseur, la sélection, le presse-papiers, les claviers qui composent leurs signes. Ils vivent le temps du dialogue qui les porte, dans le cadre que nous dessinons, et la tabulation, Entrée et Échap leur sont reprises pour que le dialogue se comporte comme un dialogue.

**Le thème ne vit plus dans le navigateur.** Le choix vivait dans le magasin de la page, qui s'en va avec elle : il est dans un fichier, à côté de la place du bouton flottant, relu avant que la fenêtre s'ouvre. Et ce que Windows demande est relu par le fil qui le surveille et par personne d'autre : une question au registre par bascule, et non une par image dessinée.

**Le système de design n'a pas bougé.** Il est toujours écrit une seule fois et lu à la compilation. Le fichier garde sa notation, que plus aucun navigateur ne lit : elle écrit deux thèmes côte à côte, et la relire à la compilation est ce qui vérifie que les deux disent bien les mêmes rôles. Recopier quarante valeurs à la main serait exactement ce que tout ce mécanisme existe pour éviter.

**~~Ce que ça coûte~~ réglé le 2026-09-01 par [D111](#d111-la-fenêtre-la-boucle-et-licône-deviennent-les-nôtres-et-il-ne-reste-plus-de-boîte-à-outils-2026-09-01-pendant-m4).** Il était écrit ici que la fenêtre nue vivait derrière la porte « unstable » de la boîte à outils, et que le jour où celle-ci ne fournirait plus que ça, la fenêtre deviendrait la nôtre. Ce jour est le lendemain.

## D111. La fenêtre, la boucle et l'icône deviennent les nôtres, et il ne reste plus de boîte à outils (2026-09-01, pendant M4)

**Demandé par Victor**, à la lecture de ce qui restait : « et tu peux pas aussi migrer ça en natif ? ».

**Ce qui restait** était la fenêtre, sa boucle d'événements et l'icône près de l'horloge. C'est peu de choses en nombre, et c'est la plus importante des trois : **c'est la même fenêtre qui porte l'accueil et l'image d'une session**, et tout ce que `picture` fait de délicat se joue dans les messages qu'elle reçoit. Une couche qui vise autre chose entre nous et ces messages-là est exactement l'endroit où l'on ne veut pas d'intermédiaire.

**La fenêtre.** Bâtie ici, avec sa classe, son cadre, son plancher de taille, son plein écran, son agrandi et son suivi de l'agrandissement d'écran. Ce que `picture` posait devant ses messages continue de s'y poser : un gardien se met devant celle-ci comme il se mettait devant l'autre.

**La boucle.** Le fil principal prend les messages et les rend. Ce qui devait être fait sur ce fil-là passe par une **boîte aux lettres** : une fenêtre qui ne montre rien, dont le seul rôle est de porter du travail. Une fenêtre et non un message au fil lui-même, et ce n'est pas un détail : Windows jette les messages adressés à un fil pendant qu'il déplace une fenêtre, et c'est précisément pendant qu'on la déplace que l'image d'une session doit la suivre.

**L'icône.** Elle est **dessinée**, comme tout le reste du produit, à la taille exacte que la barre demande. Il n'y a donc plus rien à réduire ni à agrandir, et les six images qu'elle embarquait s'en vont : c'est la même marque que celle du bouton flottant et de l'accueil, tracée par le même dessin. Pâlie plutôt que remplacée quand l'ordinateur n'est pas joignable, comme avant.

**Un seul ZyrDesk à la fois** tient maintenant dans un verrou nommé et un message : le second trouve la fenêtre du premier, lui demande de se montrer, et s'arrête.

**Ce que ça enlève.** Trois cent vingt et une caisses dans le verrou du projet, cinq cent soixante-neuf devenues deux cent quarante-huit. Plus aucune dépendance à une couche web, ni au moment de compiler ni au moment de tourner : la CI de Linux n'installe plus rien pour bâtir l'interface. Et le fichier de configuration, les capacités et les schémas que la boîte à outils demandait s'en vont avec elle.

**Ce que ça coûte.** Ce que la boîte à outils faisait dans l'ombre est maintenant écrit et doit être maintenu : la conscience des écrans, dite au démarrage et redite dans le manifeste ; les contrôles modernes du système, sans lesquels le mot en filigrane d'un champ de saisie ne s'affiche pas ; et l'icône du programme, gravée dans la ressource sous le numéro que Windows y cherche. Trois choses, écrites une fois, dans deux fichiers de vingt lignes.

## D112. Chaque programme du produit dit dans le gestionnaire des tâches lequel il est (2026-09-01, pendant M4)

**Le constat, fait par Victor.** Trois lignes dans le gestionnaire des tâches : « ZyrDesk », « ZyrDesk.exe » et « zyrdeskd ». La première est le moteur hôte, la deuxième l'application, la troisième le service, et rien à l'écran ne le dit. Quelqu'un qui ouvre cette liste pour savoir ce qui tourne sur sa machine n'apprend rien, et deux des trois noms sont des noms de fichiers.

**Pourquoi il y en a trois, et pourquoi il en faut trois.** L'application ne peut pas être le service : le service tourne avant qu'une session Windows soit ouverte, et c'est ce qui permet de se connecter à un ordinateur où personne n'est connecté. Le moteur ne peut pas être l'application : c'est un programme d'un autre projet, piloté de l'extérieur, et le faire vivre dans notre processus reviendrait à le forker pour de bon.

**Décision : ce que cette liste affiche est écrit dans chaque programme, et dit lequel il est.** Windows n'y montre pas le nom du fichier mais la description gravée dans l'exécutable. Elle est désormais posée pour les cinq :

| Programme | Ce que la liste affiche |
|---|---|
| `ZyrDesk.exe` | ZyrDesk : Application |
| `zyrdeskd.exe` | ZyrDesk : Service de connexion distante |
| `zyrdesk-host-engine.exe` | ZyrDesk : Moteur de diffusion |
| moteur client | ZyrDesk : Moteur d'affichage |
| `zyr-cli.exe` | ZyrDesk : Outil en ligne de commande |

Tous commencent par le nom du produit, donc la liste les range ensemble et personne n'a à chercher lequel appartient à quoi. Et tous sont écrits sans article : c'est ainsi que se nomment les programmes d'un produit, et l'article n'apprend rien à qui lit la liste.

**Et ce nom est écrit une seule fois par programme**, dans la description de son paquet, d'où la ressource Windows le lit à la compilation. Le nom du moteur hôte est passé par notre script de compilation, le moteur ne portant que ce qu'on lui donne.

**Sans accent, et c'est mesuré et non supposé.** Le compilateur de ressources lit ce nom dans le jeu de caractères du système et non en Unicode, même avec la ligne qui lui demande le contraire : essayé, « le service d'accès distant » arrive dans l'exécutable coupé à « le service d'acc ». Et le nom du moteur hôte voyage en plus par une ligne de commande, où une apostrophe casse la compilation, également essayé. Les cinq noms sont donc écrits sans accent et sans apostrophe là où c'est nécessaire.

## D113. Le menu du bouton flottant se pose là où il tient, et le débit se règle au mégabit (2026-09-01, pendant M4)

**Trois constats de Victor, sur la même carte.**

**Un.** Le bouton posé vers le milieu de l'image ouvrait un menu coupé par le bas. [D66](#d66-quatre-reprises-sur-le-bouton-flottant-2026-08-27-pendant-m4) ne connaissait que deux sens, dessous et dessus, et il en manquait un : à mi-hauteur, ni l'un ni l'autre n'a la place, et le choix se faisait alors entre deux sens qui coupent tous les deux.

**Décision : un troisième sens, à gauche du bouton.** La carte y a toute la hauteur de l'image pour elle. Elle part du haut du bouton et glisse vers le haut de ce qu'il faut pour tenir en entier, ce qui est le seul moment où elle ne commence pas exactement au bouton : c'est ce glissement qui la garde entière, et c'est toute la raison d'être de ce sens-là. L'ordre reste dessous, dessus, à côté : c'est l'ordre dans lequel une carte se lit le plus naturellement depuis le bouton qui l'ouvre. Une image trop courte pour la carte quel que soit le sens la garde du côté où il reste le plus de place, comme avant : à côté elle serait coupée aussi, et elle y perdrait en plus de partir du bouton.

**Ce que le logo en sait.** Rien de neuf. Il ne connaît que deux coins, et à côté il garde celui qu'il a quand la carte est dessous : ce sens-là ne le concerne pas, la carte ne partant plus de lui.

**Deux.** Un sous-menu de deux lignes s'ouvrait tout en haut de la carte pendant qu'on cliquait une ligne du bas. Il était aligné sur le bord d'où le menu s'ouvre, ce qui est juste pour la liste des résolutions, trop haute pour partir d'ailleurs, et faux pour toutes les autres.

**Décision : un sous-menu s'ouvre en face de la ligne qui l'ouvre**, sa première valeur sur elle. Il descend ou remonte de ce qu'il faut pour tenir dans sa fenêtre, qui est bâtie assez haute pour le plus grand d'entre eux. La liste des résolutions remonte donc toujours, et c'est le seul cas où le sous-menu ne part pas de sa ligne.

**Trois.** Le curseur du débit sautait de cinq mégabits, puis de dix, puis de vingt : huit crans ronds pour toute l'échelle. C'était une échelle à viser du regard, pas à régler.

**Décision : un cran par mégabit, de 5 à 80 Mb/s.** Les bornes ne bougent pas, l'espacement si. Le curseur est la manière dont on cherche le débit que sa propre liaison porte vraiment, en regardant l'image pendant qu'on le pousse, et un curseur qui saute dix mégabits n'est pas quelque chose avec quoi on cherche. Rien d'autre ne change : ce sont toujours des rangs qui sont poussés et non des nombres, et rien n'est écrit tant que la main tient le pouce.

## D114. Ce que le moteur d'en face ne lit qu'à son démarrage se règle avant d'ouvrir l'image, jamais après (2026-09-01, pendant M4)

**Le constat, relevé par Victor, journaux à l'appui.** Passer « Écran d'en face » en Économe pendant une session coupait la session. Se reconnecter marchait, et le réglage était bien pris en compte.

**Ce qui se passait, à la seconde près.** Appliquer relance l'image : le lecteur s'arrête, une voie s'ouvre vers l'ordinateur d'en face, la cadence lui est demandée, et le lecteur repart. Or cette demande écrit un fichier chez lui, et la veille qui tient son moteur voit ce fichier bouger et **redémarre le moteur**, ce qui emporte le tunnel et donc la voie qu'on vient d'ouvrir. Le lecteur, lancé une seconde plus tôt, se retrouvait à parler à un moteur en train de mourir : `closed by peer: 0`, lu ici comme un refus d'appairage, et la session tombait. La reconnexion d'après marchait pour la seule raison que le moteur avait fini de redémarrer et que la cadence était déjà écrite.

**Ce n'est pas nouveau et ce n'était pas oublié.** [D73](#d73-la-cadence-de-lécran-immobile-se-demande-depuis-le-côté-qui-regarde-2026-08-27-pendant-m4) dit exactement ça : « un moteur qui repart au milieu d'une session est cette session qui s'en va », d'où une demande faite à l'ouverture et jamais au milieu. Elle **était** faite à l'ouverture. Ce qui manquait est que le redémarrage tombe alors au milieu de **cette ouverture-là**.

**L'écran à filmer, lui, avait déjà la réponse.** Il a la même contrainte, il l'a rencontrée avant, et il a été réglé pour de bon : l'ordinateur d'en face **répond** s'il est déjà comme on le demande ou s'il redémarre pour l'être, et celui qui demande lâche la voie, attend, et redemande sur une voie neuve jusqu'à ce que la réponse soit « déjà ». Rien de tout ça n'est deviné depuis une voie qui casse.

**Décision : les deux demandes que le moteur d'en face ne lit qu'à son démarrage sont une seule affaire, réglée avant que l'image s'ouvre.** L'écran à filmer et la cadence de l'écran immobile voyagent maintenant dans la même boucle, sur la même voie, avec la même réponse en deux mots : « déjà » ou « je redémarre ». Une session ordinaire n'y passe qu'une fois, les deux réponses étant « déjà ».

**Et la réponse est pesée contre le moteur qui tourne, pas contre le fichier.** Le fichier est ce que le **prochain** moteur lira : répondre d'après lui dirait « tu l'as » à une session dont le moteur n'a pas encore redémarré. Ce que le moteur en marche a lu à son démarrage voyage donc jusqu'à la porte, comme l'écran filmé le fait déjà.

**Ce que ça donne à l'écran.** L'écran d'ouverture dit « L'ordinateur distant change sa façon d'envoyer un écran immobile, il redémarre… », comme il le dit déjà pour un changement d'écran. Quelques secondes de plus, dites, au lieu d'une session qui tombe.

**Le dialecte change des deux côtés**, celui du tunnel et celui du canal de commande : deux moitiés du produit installées à des dates différentes le disent au lieu de se mécomprendre. Les deux ordinateurs se mettent à jour ensemble.

## D115. La croix annule une ouverture, à n'importe quel moment de l'ouverture (2026-09-01, pendant M4)

**Le constat, de Victor.** Sur l'écran d'ouverture, la croix ne fait rien : « ça met juste en pause la barre de chargement pendant une seconde et c'est tout ».

**Ce qui se passait.** La croix demandait la fin de la session, et cette demande cherche une session à terminer : d'abord auprès du service, ce qui prend la seconde en question, puis dans ce que la fenêtre a écrit quand elle a lancé le lecteur. Pendant une ouverture, il n'y a ni l'un ni l'autre la plupart du temps, et la demande s'arrêtait là, sur une ligne de journal que personne ne lit. Plus loin dans l'ouverture, quand le lecteur venait de partir, elle l'arrêtait bien, mais la fenêtre restait vingt secondes de plus à attendre une image qui n'arriverait jamais.

**Et l'ouverture ne demandait qu'à la fin si on la voulait encore.** La question existait, mais elle n'était posée que pendant les six secondes de veille qui suivent l'image. Tout ce qui précède, qui est là où une ouverture passe son temps (la course aux adresses, un moteur d'en face qui redémarre, deux ordinateurs qu'on présente), ne la posait jamais.

**Décision : la croix pendant une ouverture est une annulation, et elle est dite avant tout le reste.** Elle n'attend plus qu'on lui trouve une session : elle marque l'ouverture comme lâchée, et c'est cette marque que l'ouverture lit **à chacun de ses pas**, du premier au dernier. Ce qui avait été lancé est arrêté en sortant, y compris un lecteur parti une seconde plus tôt, et l'appairage, qui est la plus longue attente de toutes, la lit à chacun de ses tours au lieu de tenir trente secondes.

**Une annulation n'est pas un échec.** Elle revient à l'accueil sans ligne rouge : celui qui l'a demandée n'a rien à apprendre de sa propre demande. Le journal la garde, l'écran non.

## D116. Changer d'écran chez l'hôte ne relance plus rien (2026-09-01, pendant M4)

**La demande de Victor.** « Pour switcher d'écran c'est beaucoup trop long, je ne voudrais pas avoir besoin de recharger la session pour pouvoir switcher, ça devrait être instantané comme Parsec, et vraiment pouvoir switcher entre les deux sans problèmes. »

**Ce que ça coûtait.** Le moteur d'en face lit dans sa configuration quel écran filmer, une fois, à son démarrage. En changer voulait donc dire le redémarrer, ce qui emporte son tunnel, et le tunnel emporte toutes les sessions qui passent dedans : une bascule d'écran coûtait une session qui tombe, un moteur qui repart, un client qui se reconnecte. Une dizaine de secondes, plus l'écran d'ouverture, pour un changement qui devrait être un battement de cils.

**Ce qui existait déjà, et qu'il suffisait de nommer.** La capture du moteur sait changer d'écran là où elle est : un écran choisi à la main, par le raccourci que le client peut envoyer, pose un rang et la capture se réinitialise dessus. C'est exactement le chemin qu'emprunte un changement de bureau, celui de Ctrl+Alt+Suppr, et une session le traverse sans s'en apercevoir. Ce qui manquait n'était pas le mécanisme, c'était de pouvoir demander un écran **par son nom**, qui est ce que le produit connaît.

**Décision : le moteur hôte apprend à filmer un autre écran sans redémarrer, et c'est le produit qui le lui demande.** Le nom demandé prime sur la configuration tant que ce moteur-là vit ; il est cherché à chaque réénumération et attendu pendant qu'un écran change de mode, exactement comme l'écran de la configuration, parce qu'il passe par la même porte. La demande arrive par le serveur de configuration du moteur, sur l'interface locale, avec les identifiants que le produit lui a donnés.

**Le service écrit toujours la note, et il la garde.** Elle est ce que le **prochain** moteur lira : un moteur qui redémarre pour une autre raison revient sur le bon écran. Ce qui change est ce qu'il fait ensuite : il demande au moteur en marche, et la veille qui le tient sait alors que le moteur est là où il doit être, donc elle ne le redémarre pas. Une seule réponse à un seul endroit, partagée entre les deux, faute de quoi ce serait un moteur qui redémarre pour toujours ou un qui ne redémarre jamais.

**Deux chemins finissent encore par un redémarrage, et la réponse le dit** : un moteur d'une compilation antérieure, qui ne sait pas qu'on peut le lui demander, et un ordinateur dont l'écran principal n'a jamais été nommé, c'est-à-dire un qui n'a jamais fini de démarrer un moteur. C'est exactement ce qui se passait avant, donc rien ne casse sur une machine à moitié à jour.

**Du côté qui regarde, il n'y a plus rien à appliquer.** L'écran de l'hôte quitte la liste des réglages qui attendent « Appliquer les changements » : on le choisit, la carte se referme, et l'image est sur l'autre écran. Les autres réglages y restent, parce qu'eux sont dits au moteur à son démarrage.

**Et un raccourci pour ne plus ouvrir le menu du tout.** « Écran suivant de l'hôte » passe d'un écran au suivant et revient au premier après le dernier. Une machine à un seul écran n'a nulle part où aller, et la touche y est simplement muette. Sans combinaison par défaut : c'est un choix, comme les deux autres raccourcis facultatifs.

**Ce que ça ne change pas.** La résolution de la session. Le moteur d'en face redimensionne l'écran qu'il filme dans l'image que la session a demandée, comme il le fait déjà pour un écran plus grand qu'elle : basculer sur un écran de taille différente ne renégocie rien et ne coûte rien. Le pointeur, lui, suit : les encodeurs redisent au moteur les dimensions et la position de l'écran filmé à chaque réinitialisation, donc la souris tombe au bon endroit sur le nouvel écran.

## D117. Tout se règle en direct, et il n'y a plus rien à appliquer (2026-09-02, pendant M4)

**La demande de Victor.** « Ce bouton appliquer en fait il me fait chier, j'aimerais faire exactement comme Parsec, c'est-à-dire tout peut être modifié en direct de la session sans avoir besoin de recharger la session, que ce soit le changement de résolution, de débit, d'encodage, bref la totalité des options disponibles. »

**Ce que ça coûtait.** [D27](#d27-la-taille-le-débit-et-le-codec-sappliquent-en-relançant-limage-2026-08-21-pendant-m4) avait posé une ligne « Appliquer les changements » : la taille, le débit et le codec sont dits au lecteur à son démarrage et jamais après, la cadence de l'écran immobile est dite au moteur d'en face au sien, donc en changer un voulait dire arrêter le lecteur et le relancer, écran d'ouverture compris, et parfois redémarrer le moteur d'en face. Quelques secondes à chaque essai, alors que régler un débit est une chasse : on pousse le curseur en regardant l'image, et une image qui disparaît à chaque cran est une chasse impossible. L'écran de l'hôte avait déjà quitté ce bouton ([D116](#d116-changer-décran-chez-lhôte-ne-relance-plus-rien-2026-09-01-pendant-m4)) ; celui-ci fait quitter tout le reste, et retire le bouton.

**Trois routes, une par nature du réglage.** Le débit et la cadence de l'écran immobile sont l'affaire du moteur d'en face : ils lui sont demandés là où il est, par la porte que D116 a ouverte pour l'écran, et qui prend maintenant les trois. Le codec et la résolution sont l'affaire du lecteur, qui refait son flux dans sa propre fenêtre. La résolution est les deux à la fois : l'ordinateur d'en face est d'abord prié de mettre son écran à la taille voulue, ou de garder le sien, exactement comme à l'ouverture, et ce qu'il répond qu'il affichera est ce que le lecteur est prié de devenir. La fenêtre de ZyrDesk reprend ensuite la forme de l'image.

**Chez le moteur hôte : un débit ou un plancher coûtent un encodeur, jamais une capture.** L'écran filmé passe par une réinitialisation de la capture, comme un changement de bureau. Le débit et le plancher n'ont pas besoin de ça : la boucle d'encodage lit ce qu'on lui demande au moment où elle bâtit un encodeur, avec un numéro de tour, et lâche son encodeur quand le tour a bougé ; le suivant est bâti sur la nouvelle demande. Ni événement à lever, ni à consommer, et deux flux ne peuvent pas se voler le leur. Le débit demandé en cours de route est ajusté comme le débit demandé à l'ouverture, part de la correction d'erreurs et du son retirée : l'ajustement, qui vivait dans le traitement RTSP, vit maintenant chez les encodeurs et sert aux deux lectures, et ce que coûte le son voyage avec la configuration du flux. Un débit est demandé au flux qui tourne ; un flux qui démarre repart de ce qu'il a négocié, qui est la parole la plus fraîche du client. Le plancher, lui, est celui du moteur pour toute sa vie, comme l'écran.

**Chez le moteur client : un fichier suivi, et le flux refait sur place.** Tout ce dont un flux est fait lui arrivait sur sa ligne de commande et n'était lu qu'une fois. Il suit maintenant un fichier, nommé par une option de sa ligne de commande, que ZyrDesk remplace entier à chaque changement et que sa boucle de session relit quatre fois par seconde, sur un rappel d'une minuterie de SDL, parce que la boucle de la boîte à outils n'est pas pompée pendant qu'un flux tourne. Une ligne, `clé=valeur` comme la ligne de statistiques : largeur, hauteur, cadence, débit, codec. Un débit seul ne change rien chez lui, le moteur d'en face ayant été prévenu directement ; il le garde pour le prochain flux qu'il annoncera. Une taille, une cadence ou un codec fait refaire le flux là où il est : le décodeur part sous son verrou, la connexion est arrêtée, l'hôte est interrogé sur ce qu'il fait tourner pour savoir s'il faut lancer ou reprendre, le flux est recalculé depuis les préférences exactement comme au premier démarrage, la connexion repart de la même façon, et le décodeur est rebâti par la boucle sur le chemin qu'elle prend déjà pour un rendu perdu. Même fenêtre, même processus, même session. Une seconde environ d'image figée, contre les secondes et l'écran d'ouverture d'avant. Un flux qui ne peut pas être refait termine la session comme une connexion perdue le ferait : le lecteur sort avec son code d'échec, et ZyrDesk le dit.

**Ce qui reste à relancer, et pourquoi.** Un moteur d'en face qui ne peut pas être prié, parce qu'il est d'une compilation antérieure ou qu'il ne répond plus. Le service d'en face le dit, « déjà » ou « je redémarre » pour la cadence, un refus pour le débit, et ZyrDesk relance alors l'image comme avant. Ce n'est pas un chemin de secours bricolé : c'est l'ancien chemin, laissé entier, et emprunté seulement quand le nouveau ne peut pas l'être.

**Les moteurs restent séparés, et chacun ne porte qu'un point de contact de plus.** Chez Sunshine, une porte, `POST /api/zyr/serve`, et une fonction qui lit trois demandes facultatives ; chez Moonlight, une option, `--follow-settings`, et une classe qui lit un fichier. Rien de ZyrDesk ne vit dans un moteur : l'un ne sait pas qui le prie, l'autre ne sait pas qui écrit le fichier. Les deux correctifs sont un commit chacun sur la branche `zyr/` de leur fork, et ils se rebasent sur une version amont comme les autres : quelques lignes touchées dans le code amont, tout le reste dans des fonctions et des fichiers à nous.

**Ce que ZyrDesk retient d'une session.** Ce que le lecteur affiche, tel qu'il a démarré puis tel qu'on le lui a dit depuis, parce que le lecteur est prié avec la ligne entière à chaque fois : prié d'un débit seul, il lirait une taille qu'on ne lui a jamais donnée. Ce qu'il affiche est ce que l'ordinateur d'en face a répondu qu'il afficherait, et non ce qui avait été demandé, et c'est l'ouverture qui le rend maintenant.

**Les dialectes changent des deux côtés**, le tunnel passe en version 14 et le canal de commande en 27 : le débit se demande au milieu d'une session, ce qu'aucune version d'avant ne savait dire. Les deux ordinateurs et les deux moteurs se mettent à jour ensemble.

**Des essais de logique sont écrits** là où il y a de la logique à casser : la ligne que le lecteur suit et son remplacement entier, les nouveaux messages du tunnel et du canal de commande, le corps de la demande faite au moteur hôte, et le plancher demandé au moteur en marche, qui doit être le nombre même que son fichier de démarrage porte.

## D118. Le serveur est facultatif, et les deux façons de se joindre cohabitent (2026-09-02, avant M5)

**Décision.** ZyrDesk se joint de deux façons, dans le même produit. Sans serveur : réseau local, VPN, adresse publique avec le port UDP 47000 renvoyé, deux machines qui s'écrivent l'une l'autre par empreinte ; aucun compte, aucune infrastructure, et rien de ce qui existe ne change. Avec un serveur : un compte, ses appareils, la présence, des contacts, des partages, la connexion en un clic d'où qu'on soit, et un relais en secours. Un service sans lien de compte ne contient aucun code qui parle au serveur : ce n'est pas un réglage sur « non », c'est une brique absente. Étude complète : [SERVER.md](SERVER.md).

**Comment les deux tiennent ensemble.** Les ordinateurs viennent de plusieurs sources et sont fondus par empreinte, ce que l'accueil fait déjà pour ce qui s'annonce et ce qui est écrit à la main ; le compte est une troisième source, et la carte le dit. Les autorisations s'additionnent : la liste écrite, la confiance au réseau local, et ce que le serveur présente par un ticket signé, dans la même fonction qui décide aujourd'hui. Le chemin le plus court gagne sans demander à personne : vers une machine vue sur le réseau local, le serveur n'est pas consulté. Un serveur injoignable dégrade et ne casse pas.

**Ce que ça remplace.** L'architecture initiale dessinait le broker comme le passage obligé d'une session ([ARCHITECTURE.md](ARCHITECTURE.md) §6) ; le jalon M4 a montré que le réseau local n'en a pas besoin, et Victor demande que personne n'en ait besoin. C'est la contrainte C5 lue jusqu'au bout.

## D119. Le chemin se choisit sous QUIC : quinn reste, l'aiguilleur migre, iroh est écarté (2026-09-02, clôture du réexamen prévu par D13)

**Décision.** La migration du relais vers le direct, et le retour, se font dans une couche à nous, sous la connexion QUIC : une prise virtuelle, l'aiguilleur, qui donne à chaque ordinateur d'en face une adresse fictive et stable, tient la liste des chemins réels vers lui (adresses directes, relais), envoie chaque paquet par le chemin élu et remet chaque paquet reçu comme venant de l'adresse fictive. QUIC ne voit jamais un chemin changer : mêmes clés, même fenêtre de congestion, aucune reconnexion. Le transport reste quinn, et le seul fichier qui le nomme ne bouge pas.

**Ce qui a été vérifié.** quinn 0.11 sait qu'un client change d'adresse locale et que le serveur le suive, et rien d'autre : aucune API pour envoyer à une autre adresse du pair, aucun multichemin (demande ouverte depuis 2019, aucune fusion en 2026), une adresse préférée qui ne se dit qu'à la poignée de main. iroh 1.1.0 (2026-08-25) a le multichemin, la perforation et la découverte d'adresse dans QUIC, et un relais éprouvé ; mais tout cela repose sur noq, son fork de quinn (1.2.0, dix versions depuis février 2026), sur un relais en WebSocket et TCP, et porte des défauts ouverts qui nous regardent : des datagrammes remis en rafales avec des trous de 100 à 800 ms sur un flux audio temps réel (n0-computer/iroh#4309), des paquets de poignée de main jetés sous charge (#4325). Il n'existe pas de « quinn plus la perforation d'iroh ».

**Pourquoi l'aiguilleur.** C'est le mécanisme de Tailscale sous WireGuard, et celui d'iroh lui-même avant 0.96 ; la seule chose qu'iroh lui reprochait, des à-coups à la bascule, venait d'un contrôleur de congestion relancé à chaque changement, et le nôtre ne se relance pas et ne réagit pas aux pertes. Un millier de lignes à nous, testables sans réseau, contre un changement de transport pour une fonction qu'on obtient sans en changer. Le jour où le multichemin QUIC sera standard et noq mûr, l'aiguilleur est précisément l'endroit d'où il pourra entrer.

**Ce que ça coûte.** Une taille de paquet figée à 1200 octets sur les connexions qui passent par l'aiguilleur, découverte de MTU désactivée, pour que tout paquet tienne dans un datagramme du relais : quelques dizaines d'octets par paquet de moins qu'un chemin direct n'en permettrait. Et une estimation d'aller-retour fausse pendant un ou deux échanges après une bascule vers un chemin plus long, qui ne touche que les flux fiables, minuscules.

## D120. Le relais est le nôtre : des paquets opaques entre deux empreintes, en datagrammes QUIC sur UDP 443, en secours seulement (2026-09-02, avant M6)

**Décision.** Le relais reprend le modèle de confiance de DERP et d'iroh, des paquets déjà chiffrés adressés par clé publique, transportés de l'aveugle, et change leur transport : une connexion QUIC extérieure par session et par appareil, en datagrammes, dans laquelle chaque datagramme porte un paquet entier du tunnel, remis tel quel à l'autre bout de la même session. Le premier flux porte un laissez-passer signé par le broker, qui nomme les deux empreintes ; le relais ne transmet qu'entre elles. Il vit dans le même binaire que le broker, se débraye, et le même port UDP répond au miroir qui dit à un appareil son adresse vue de l'extérieur.

**Pourquoi des datagrammes et pas TCP.** DERP et iroh transportent sur une connexion HTTPS passée en WebSocket, ce qui passe le mieux les pare-feu et se comporte le plus mal pour de la vidéo : une perte y bloque tout ce qui suit. Sur des datagrammes, une perte vers le relais est une perte, absorbée comme sur un chemin direct par la correction d'erreurs des moteurs. Le repli TCP sur 443 reste hors périmètre, à la même place dans l'aiguilleur, pour le jour où un réseau qui coupe tout UDP se présentera assez pour être mesuré.

**Pourquoi seulement en secours, et pourquoi d'abord quand même.** Un chemin direct validé gagne toujours sur le relais, quel que soit l'aller-retour ; mais la session part par le relais dès qu'il est prêt tant qu'aucun direct n'est validé, parce qu'on ne fait pas attendre une session pendant qu'on cherche mieux. Dans le cas courant le direct est validé avant la fin de la poignée de main, et le relais n'a rien porté. La branche de relais est gardée chaude toute la session, pour qu'un direct qui meurt ne coûte pas une reconnexion.

**Ce que ça coûte.** Un aller-retour de plus, celui vers le relais, et un chiffrement de plus par paquet sur les deux branches, ce qui est voulu : la couche extérieure authentifie et protège le relais lui-même. Le critère de M6 reste « surcoût d'au plus un aller-retour vers le relais ».

## D121. Le serveur ne parle jamais en clair, et un certificat auto-signé s'épingle (2026-09-02, avant M5)

**Décision.** Le serveur refuse au démarrage tout point d'écoute HTTP sans TLS qui ne soit pas sur une adresse de boucle locale, la seule exception étant un mandataire inverse sur la même machine qui termine TLS ; et le service refuse une adresse de serveur en `http://`. Trois façons d'avoir TLS à l'installation : un mandataire existant avec un certificat valide, un certificat auto-signé généré par le script, un certificat fourni. Un auto-signé s'épingle par l'empreinte de sa clé publique, affichée par le script et confirmée par une personne dans l'application, puis exigée à chaque connexion ; un serveur qui change de clé est refusé avec une phrase qui le dit.

**Ce que ce n'est pas.** Un client qui accepte tout. La signature du certificat est toujours vérifiée, TLS 1.3 seulement, un certificat public passe par la voie ordinaire, et l'épinglage n'intervient que quand cette voie a échoué, pour demander à un humain de comparer deux nombres. C'est la sémantique de SSH et celle de l'appairage des appareils déjà en place. Épingler la clé et non le certificat permet de renouveler le second sans toucher au premier.

**Un détail qui a été vérifié.** Sur Debian, un `openssl req -x509` nu produit une autorité de certification (`CA:TRUE`), ce qui est faux pour un serveur ; le script écrit explicitement les extensions d'une feuille, avec le nom et l'adresse IP en noms alternatifs.

## D122. Un contact n'ouvre rien : les partages sont explicites, nommés, et se retirent (2026-09-02, clôture de O2)

**Décision.** Accepter un contact ne lui donne que de se voir mutuellement dans une liste et de recevoir des partages. Un partage nomme UNE machine, porte des permissions et une expiration facultative, se retire d'un clic, session en cours comprise. Ses propres appareils se joignent sans approbation, parce que c'est le sens d'un compte. Le MVP accorde toutes les permissions et n'en fait respecter qu'une, l'accès ; les autres (clavier, souris, son) sont écrites dans le modèle dès le premier jour et se feront respecter par retenue des entrées dans le tunnel, sans toucher aux moteurs. L'approbation à chaque session, comme la touche Ctrl+F1 de Parsec pour un invité, est une option par partage prévue et absente du MVP, faute d'invite sur l'hôte.

**Ce qu'on garde de Parsec, et ce qu'on fait autrement.** Gardé : la demande symétrique, « un ami n'a rien par défaut », les permissions par relation, l'approbation à la session comme option. Autrement : chez nous le partage nomme une machine, là où Parsec ouvre tous les PC d'un compte dès qu'un ami a une permission. C'est la ligne posée par Victor : un contact ne reçoit pas automatiquement tous les droits.

**Ce que ça clôt.** O2, dont le défaut prévoyait une approbation au premier appairage de chaque paire : entre appareils du même compte elle n'apporte rien que le compte ne garantisse, et entre comptes le partage est cette approbation. Le reste de O2 tient : activation de l'hôte réservée aux administrateurs, TOTP obligatoire à la bêta.

## D123. Le serveur s'installe par un script dans l'esprit de Proxmox-Tools, aux couleurs de ZyrDesk (2026-09-02, avant M5)

**Décision.** `bash install.sh` sur un Debian 12 ou 13, en conteneur LXC non privilégié de Proxmox ou non : bannière, vérifications qui expliquent au lieu d'échouer, questions pré-remplies de ce qui est détecté, récapitulatif, étapes derrière une roue réécrites en `✓` ou `✗`, résumé final avec ce qu'il faut savoir, relance qui met à jour ou reconfigure, désinstallation à deux paliers. Le style est relevé sur les sources des scripts Proxmox-Tools de Victor (panneaux ouverts, glyphes, défauts entre crochets, « oui » tapé en entier avant ce qui ne se défait pas, français si la machine est en français) ; la palette est celle de `design.css` (l'or du logo en accent, ses états vert, orange, rouge), et non l'orange de Proxmox.

**Ce que le script ne fait pas.** Il ne configure pas le mandataire inverse, n'ouvre pas la box, n'installe pas de pare-feu (dans un conteneur non privilégié, c'est Proxmox ou la box qui décident, et `nftables.service` y échoue), ne compile pas sauf sur demande : il télécharge le binaire publié par l'intégration continue et vérifie son empreinte. L'unité systemd n'emploie que ce qui survit à un conteneur non privilégié ; le durcissement fondé sur les montages est un complément activé hors conteneur, parce que le profil AppArmor de Proxmox et le systemd 257 de Debian 13 le refusent.

## D124. Les cartes de l'aiguilleur vivent en 240.0.0.0/4, sa prise parle les deux versions d'IP, et le miroir ne signe rien (2026-09-02, M5 tranche 2)

**Ce qui était prévu.** SERVER.md §4.1 donnait à chaque ordinateur d'en face une adresse de carte dans un préfixe IPv6 privé, et §4.2 laissait la réponse du miroir sans signature sans le dire tout à fait.

**Ce qui a été fait, et pourquoi.** La carte est une adresse IPv4 de `240.0.0.0/4`, tirée de l'empreinte de l'ordinateur : le transport refuse une adresse IPv6 sur une prise qui ne parle qu'IPv4, et il y a des machines où IPv6 est coupé. Une carte IPv4 passe partout, y compris sur la prise à double pile que l'aiguilleur ouvre dès que le système l'accepte, où le transport l'écrit lui-même sous sa forme IPv6 mappée ; ce bloc n'est routé nulle part et ne se pose sur aucune carte réseau, si bien qu'une carte ne peut jamais être prise pour un lieu. Les paquets partis vers une carte avant qu'aucun chemin ne réponde, ceux de la poignée de main, sont gardés, huit au plus, et partent d'un coup au premier écho : QUIC les aurait réémis, mais une seconde plus tard. Le miroir répond sans signer : sa réponse n'est qu'une adresse à essayer, et une adresse mensongère est une sonde de plus qui ne reviendra pas ; signer aurait fait porter la clé du serveur à un port que n'importe qui atteint, pour rien. Quand la box a changé le port en sortant, l'hôte nomme aussi son adresse vue sur son propre port 47000, là où mène un port renvoyé à la main.

**Ce qui reste de la tranche.** Le mappage de port chez l'hôte (UPnP, NAT-PMP, PCP) n'est pas fait : la perforation par sondes couvre les box ordinaires, un port renvoyé à la main couvre le reste, et le mappage viendra en complément, avec sa préférence, plutôt que d'alourdir le MVP d'une pile de dépendances avant d'avoir mesuré ce que la perforation laisse passer.

## D125. La file d'envoi tient une image entière, et le transport est tenu à la version dont la comptabilité est juste (2026-09-02, pendant M5)

**Le relevé, et il vient de l'usage.** Deux sessions d'affilée, sur deux ordinateurs distants différents et deux réseaux différents : sur l'une l'image s'affiche puis meurt au bout de douze secondes, sur l'autre elle ne s'affiche jamais. Le lecteur dit la même chose des deux côtés : `Unrecoverable frame 1: 61+23=84 received < 112 needed`, puis `Waiting for IDR frame` indéfiniment, puis `Control stream received unexpected disconnect event` à douze ou treize secondes. Le journal du service, lui, ne dit rien du tout après l'ouverture de la voie.

**Première cause : la file d'envoi était plus courte qu'une image.** Elle faisait 128 Kio fixes ; une image clé en 1080p à 80 Mb/s en fait 123, et elle sort de l'encodeur d'un bloc que la pompe pousse dans la file bien plus vite que le transport ne le met sur le fil. La file déborde donc à chaque image clé, sur le meilleur des réseaux, et le transport jette les plus anciens paquets, c'est-à-dire le début de l'image en cours. Un quart d'image manquant ne se répare pas : la correction d'erreurs du protocole vidéo couvre quelques paquets, pas trente. Le lecteur demande alors une image clé, qui est coupée à son tour, et l'image ne s'établit jamais. La file est maintenant taillée sur le profil du flux, six images avec un plancher de 256 Kio, au même endroit que la fenêtre de congestion et à partir du même calcul : c'est la même arithmétique, elle ne vit qu'une fois. Sur un chemin qui ne peut vraiment pas prendre le débit, ce que ça met en attente est borné par ces mêmes six images.

**Seconde cause, et c'est elle qui tuait la session : le transport soustrait deux fois.** `quinn-proto` 0.11.17 a déplacé la comptabilité de la file d'envoi dans la file elle-même, sans retirer la soustraction que faisait l'appelant. Chaque paquet jeté pour faire de la place est donc décompté deux fois, la taille de la file passe sous zéro, et le transport se met à émettre depuis une file dont il ne sait plus la longueur, avant de paniquer en plein envoi. La panique tombe dans la tâche qui pilote la connexion : la session meurt d'un coup, à l'autre bout, sans qu'une ligne de journal existe pour le dire. Le produit est tenu à la 0.11.16, la dernière dont la comptabilité est juste, avec un essai qui envoie une rafale plus grosse que la file et vérifie que la connexion y survit. Cet essai échoue en 0.11.17 : le jour où la correction est publiée, il dira lui-même que la version peut être relevée.

**Et, une fois de plus, le silence.** [D86](#d86-une-taille-quon-ne-peut-plus-changer-se-prend-sur-le-plancher-pas-sur-le-plafond-2026-08-28-pendant-m4) posait la règle : ce qui se jette sans le dire se paye en journées. Elle n'était appliquée qu'à moitié. La voie ouverte par l'ordinateur qui regarde n'attendait son tunnel nulle part, à la différence de la porte : une pompe qui meurt y laissait une voie qui ne portait plus rien et n'en disait rien, et la session mourait plusieurs secondes plus tard à l'autre bout, d'un silence. La ronde des voies lit maintenant l'état du tunnel, écrit pourquoi il s'est arrêté, panique comprise, et referme la voie. Les paquets jetés faute de place se comptent en les demandant avant de les remettre, et non en déduisant après coup un écart qui contenait aussi ce qui attendait son tour : la ligne précédente criait au loup dès le premier paquet en attente. Et les deux côtés écrivent, quand une session se termine, tout ce qu'elle a porté : ce qui est entré dans le tunnel, ce qui en est sorti sur le fil, ce qui a été jeté et pour quelle raison, la place restante et l'aller-retour.

## D126. La fenêtre d'envoi se mesure en temps de flux, pas en kilo-octets (2026-09-03, pendant M5)

**Le relevé, et il vient de l'usage.** Une session de onze minutes entre deux machines du même réseau local, à sept millisecondes de route et 15 Mb/s. L'ordinateur regardé a jeté 4331 paquets vidéo faute de place dans sa file d'envoi, dont 835 d'un seul coup ; à la même seconde, celui qui regardait n'a reçu que deux des onze paquets d'une image, n'a pas pu la reconstituer, a demandé une image de reprise en boucle, et la session est morte treize secondes plus tard. Ces chiffres n'existaient pas la veille : ce sont les compteurs de [D125](#d125-la-file-denvoi-tient-une-image-entière-et-le-transport-est-tenu-à-la-version-dont-la-comptabilité-est-juste-2026-09-02-pendant-m5) qui les ont écrits, des deux côtés.

**La cause.** La fenêtre valait `2 x débit x aller-retour + une image`, avec un plancher de 64 Kio. Sur un réseau local, les deux premiers termes ne pèsent presque rien et c'est le plancher qui décide : 64 Kio, soit un trentième de seconde de flux à 15 Mb/s. Or cette fenêtre est ce qui peut être en vol sans réponse, et rien ne part au-delà. Un ordinateur d'en face occupé ailleurs pendant deux dixièmes de seconde (un portable qui compile, un navigateur qui charge) cesse d'accuser réception pendant ce temps, la fenêtre est pleine au bout de trente millisecondes, la file se remplit, et tout le reste est jeté. Le transport jette les plus anciens, c'est-à-dire l'image en cours de sortie : elle arrive en morceaux, ne se reconstitue pas, et l'image suivante attend une image clé.

**Ce qui est fait.** Le plancher devient un temps : une demi-seconde de flux, quel que soit le débit. À 15 Mb/s c'est environ 915 Kio au lieu de 64. Et ça ne coûte rien tant que le chemin va bien : ce qui est en vol est sur le fil, pas en attente quelque part, et le débit reste celui de l'encodeur, que ce contrôleur n'a jamais eu pour rôle de limiter ([D13](#d13-transport--quinn-maintenant-iroh-reconsidéré-à-m6-2026-08-07-clôture-de-o5)). Le nombre fixe était le vrai défaut : 64 Kio ne veut rien dire tant qu'on ne sait pas combien de secondes de vidéo ça représente.

**Ce que le journal dit maintenant.** La fenêtre, en octets, sur la ligne des pertes et dans le résumé de fin de session : une session qui jette des paquets avec une fenêtre pleine est une session dont l'autre bout s'est tu, une qui en jette avec de la place est un chemin qui ne les prend vraiment pas, et rien ne distinguait les deux. S'ajoute une ligne quand plus rien n'arrive pendant plusieurs relevés d'affilée : la voie tient, la connexion tient, la route est aussi courte qu'avant, et pas un paquet ne vient. C'est la forme que prend ici toute panne d'en face, et c'est la seule qui ne se voyait nulle part.

**Confirmation d'hier, au passage.** Le journal de la machine regardée porte, deux fois, `session ended: task ... panicked with message "datagrams.outgoing.payload_bytes desynchronized"`. C'est mot pour mot la panique de quinn-proto 0.11.17 décrite en D125, prise sur le fait sur une troisième machine.

## D127. Sur un aiguilleur, le paquet ne change plus de taille (2026-09-03, M6)

**Le problème naît le jour où il y a deux routes.** QUIC cherche la plus grosse taille de paquet que le chemin porte, en sondant vers le haut ; quand ces gros paquets se mettent à disparaître, il décide que le chemin s'est bouché et retombe au plancher. C'est ce que [D86](#d86-une-taille-quon-ne-peut-plus-changer-se-prend-sur-le-plancher-pas-sur-le-plafond-2026-08-28-pendant-m4) racontait déjà pour la vidéo. Sous un aiguilleur, ce mécanisme devient franchement dangereux : la découverte trouve ce que porte la route du moment, l'aiguilleur bascule sur une autre, et cette autre reçoit des paquets qu'elle ne prend pas. Le transport voit alors des paquets s'évanouir, croit à un chemin bouché, et retombe, en silence, au milieu d'une session, et pour une raison qui n'a rien à voir avec le chemin. Avec le relais, le cas cesse d'être théorique : sa branche porte 1200 octets et pas un de plus.

**Ce qui est fait.** Un point d'accès posé sur un aiguilleur fige sa taille de paquet à 1200 octets, le plancher que QUIC exige de tout chemin, et coupe la découverte. Toute route porte donc tout paquet, par définition, la route relayée comprise. Ça coûte quelques dizaines d'octets par paquet sur les flux fiables, qui ne portent rien de gros ; la vidéo, elle, était déjà taillée sur ce plancher et ne perd rien. La branche vers le relais fait l'inverse et le doit : elle part de 1280 octets, le plancher d'IPv6, et découvre au-dessus, parce qu'il lui faut porter ces 1200 octets plus son enveloppe. Un chemin qui n'y arrive pas rend le relais inutilisable, et le service le dit plutôt que d'essayer.

## D128. Un laissez-passer de relais vaut tant qu'il vit, un ticket vaut une fois (2026-09-03, M6)

**Deux choses signées, deux règles.** Un ticket de session est consommé au premier usage : rejoué, il est refusé, et c'est ce qui empêche de rouvrir une session avec un ticket ramassé au passage. Un laissez-passer de relais ne l'est pas, et ses cinq minutes de validité disaient déjà pourquoi ([SERVER.md](SERVER.md) §3.7, « le temps d'atteindre le relais, avec de la place pour un essai ») : un appareil dont la connexion au relais a lâché (une box qui change de port, un réseau qui hoquette) revient avec le même papier. Le consommer aurait fait de la moindre coupure une session perdue.

**Ce qui protège le laissez-passer n'est pas une mémoire, c'est un certificat.** Il nomme son porteur par empreinte, et le relais ne le lit qu'après avoir vérifié que l'appareil en face présente ce certificat-là : TLS a déjà prouvé qu'il en détient la clé. Un laissez-passer volé sur le canal vivant ne sert donc à personne d'autre. Au passage, le relais n'a plus rien à retenir de qui est passé, ce qui est exactement ce qu'on lui demande.

## D129. Un ordinateur du compte se joint par une rencontre, même quand on le voit sur le réseau local (2026-09-03, pendant M6)

**Le relevé.** Le premier essai du relais entre deux PC côte à côte a échoué là où personne ne regardait. Le direct coupé au pare-feu, la session ne s'est pas ouverte du tout : `racing 3 addresses: 192.168.2.5:47000, 192.168.1.5:47000, 192.168.56.1:47000`, puis trois fois « timed out ». Pas une ligne sur le relais, et pour cause : il n'y en avait pas.

**La cause.** Une carte par ordinateur, et son adresse était celle du réseau local, parce que l'annonce locale l'avait vu. Un ordinateur nommé par une adresse est joint à cette adresse : pas de rencontre, pas d'aiguilleur, pas de relais. Le compte ne servait qu'à colorer la carte. Sur le réseau local ça marchait, et c'était ce qu'on voulait au jalon M5 ; mais une adresse est un chemin unique, sans moyen d'en changer et sans retour possible quand elle cesse de porter, et ça n'est pas resté vrai une fois qu'il y avait mieux à offrir.

**Ce qui est fait.** Un ordinateur du compte se joint par une rencontre dès qu'une rencontre peut être obtenue : le serveur répond, l'autre est en ligne et prêt. La rencontre ne retire rien et ajoute tout : elle donne à l'aiguilleur les adresses que cette machine connaissait déjà de lui, sondées les premières et donc élues les premières sur un réseau local, plus celles que l'autre nomme, plus le relais. Ce qui reste au knock à l'adresse est ce qui n'a pas mieux : un ordinateur d'aucun compte, un serveur injoignable, un ordinateur pas prêt. Le serveur ne porte toujours rien d'une session locale, ce que son compteur dit tout seul.

**Ce que ça coûte.** Un aller-retour vers le serveur avant de frapper, une dizaine de millisecondes chez soi, contre un chemin qui se répare et un relais en secours. Et si le serveur ne répond pas, le comportement d'avant revient tel quel : c'est la même règle qui gouverne les deux, « une rencontre quand elle est possible, l'adresse quand elle ne l'est pas », et pas deux cas écrits séparément.

## D130. La patience d'un aiguilleur se compte du dernier chemin qui a répondu (2026-09-03, pendant M6)

**Le relevé.** Première session tenue de bout en bout par le relais : onze minutes de 1080p60 entre deux lignes différentes, image irréprochable (0,00 % d'images perdues par le réseau, 0,02 % par la gigue, 1 ms de latence réseau moyenne). Puis, à onze minutes, tout s'arrête d'un coup. Les deux côtés écrivent la même ligne à la même seconde : `card 240.…:47000: nobody answered, forgotten`.

**La cause, et elle n'a rien à voir avec le relais.** L'aiguilleur oubliait un ordinateur attendu quand il n'avait plus aucun chemin **et** que l'attente avait plus de deux minutes, ces deux minutes étant comptées depuis l'ouverture de la session. Autrement dit : passé deux minutes, la première seconde où tous les chemins meurent, la session était jetée. La carte disparaissait, et tout ce que le transport confiait ensuite pour cet ordinateur partait à la poubelle en silence, sans retour possible même si le chemin revenait. Ces deux minutes voulaient dire « personne n'a jamais répondu, on arrête d'appeler » ; elles disaient en fait « toute session de plus de deux minutes meurt au premier hoquet ».

**Ce qui est fait.** La patience se compte du dernier chemin qui a répondu. Une session dont tous les chemins meurent est gardée deux minutes de plus, ce qui laisse largement le temps à un relais qui hoquette ou à une box qui lâche sa traduction de revenir. Et le rythme des sondes repart de zéro avec elle : les secondes qui suivent la mort du dernier chemin valent exactement les secondes qui suivent l'ouverture d'une session, donc une sonde toutes les 200 ms pendant cinq secondes, et non une toutes les quinze secondes.

**Et le silence, encore.** Une branche de relais qui casse ne le disait nulle part : la tâche qui la lisait se terminait sans un mot, et l'ordinateur d'en face mourait plusieurs secondes plus tard d'une absence. Elle écrit maintenant qu'elle est partie. C'est la même règle que [D86](#d86-une-taille-quon-ne-peut-plus-changer-se-prend-sur-le-plancher-pas-sur-le-plafond-2026-08-28-pendant-m4) et [D125](#d125-la-file-denvoi-tient-une-image-entière-et-le-transport-est-tenu-à-la-version-dont-la-comptabilité-est-juste-2026-09-02-pendant-m5) posaient déjà, appliquée à la route qui restait muette.

## D131. Le nom d'un relais mène à plusieurs adresses, et on les essaie toutes en même temps (2026-09-03, pendant M6)

**Le relevé, et il vient de l'intégration continue.** L'essai qui vérifie que deux ordinateurs d'un compte se rencontrent et ouvrent leur branche de relais échouait sur les machines de GitHub, Linux et Windows, et passait partout ailleurs. C'est la forme la plus trompeuse qu'un défaut puisse prendre : le journal de l'essai s'arrête sur « présenté par le serveur », et plus rien après. Pas d'erreur, pas de refus, pas de branche.

**La cause.** Le serveur donne son relais par son nom, celui de son adresse publique. L'appareil demandait au système à quoi ce nom correspond, prenait la première adresse rendue et n'essayait que celle-là. Sur ces machines, `localhost` mène d'abord à `::1` puis à `127.0.0.1`, et le relais de l'essai n'écoute qu'en IPv4 : la branche partait vers une adresse où personne ne répond et attendait là les trente secondes de patience du transport, pendant que l'essai, lui, en attendait huit. Ce n'est pas un défaut d'essai. Une machine dont l'IPv6 est configuré et cassé, ce qui court les rues, se voit donner l'adresse IPv6 de tous les noms qu'elle résout et n'atteint rien derrière ; et le relais existe précisément pour les réseaux qui vont mal.

**Ce qui est fait.** Toutes les adresses du nom sont essayées en même temps, et la première branche ouverte gagne ; les autres sont abandonnées là où elles en sont. Les prendre l'une après l'autre aurait coûté la patience entière du transport pour chaque adresse qui ne mène nulle part, et cette attente-là tombe sur les sessions qui n'ont que le relais. Chaque échec s'écrit avec son adresse, si bien que le cas se lit dans le journal au lieu de se deviner.

**Et un essai qui demandait une promesse que personne ne fait.** Le même relevé portait un second échec, sous Windows seulement. L'essai de la rafale de [D125](#d125-la-file-denvoi-tient-une-image-entière-et-le-transport-est-tenu-à-la-version-dont-la-comptabilité-est-juste-2026-09-02-pendant-m5) envoyait un datagramme après avoir fait déborder toutes les files exprès, et attendait qu'il arrive. Or un datagramme a le droit de se perdre, c'est toute la différence avec un flux fiable, et une rafale faite pour tout faire déborder est le meilleur moyen de le perdre. Ce que cet essai doit prouver est que la connexion survit, pas que ce paquet-là arrive : il le demande maintenant à un flux fiable, qui est renvoyé jusqu'à ce qu'il passe.

## D132. Une route qui meurt le dit, et cesse d'être empruntée (2026-09-03, pendant M6)

**Le relevé.** Session relayée entre deux fibres, trente-trois secondes. Image nette, route à sept millisecondes, puis tout s'arrête. À la même seconde, les deux ordinateurs écrivent la même chose : leur file d'envoi déborde, puis plus rien n'arrive de l'autre bout. Le lecteur note `Frames dropped by your network connection: 0.00%` et meurt sur `Control stream received unexpected disconnect event`. Le relais du serveur n'a rien à redire : il a porté 17 Mo et personne n'a approché son quota, qui est à 60 Mb/s. Et les deux aiguilleurs n'écrivent pas une seule ligne pendant toute la panne.

**Trois silences, trouvés en lisant le code et non les journaux, ce qui est bien le problème.**

Le premier : l'aiguilleur abandonne une route après trois sondes sans écho, soit six secondes, et ne le dit nulle part. La seule ligne qu'il écrive jamais à ce sujet arrive deux minutes plus tard, quand il oublie l'ordinateur tout entier. Or le moment où la route meurt est précisément la nouvelle.

Le deuxième, et c'est un vrai défaut : la route élue n'était jamais rendue. L'élection ne choisit rien quand il ne reste aucun chemin, et laissait donc la route morte en place. Tout ce que le transport confiait ensuite partait dans un chemin abandonné, sans un mot et sans retour possible, alors que le mécanisme qui garde les derniers paquets en attendant qu'une route réponde existe déjà et ne servait qu'à l'ouverture d'une session. La route élue est maintenant rendue quand elle est abandonnée : ce qui suit est gardé, et repart entier dès qu'une route répond.

Le troisième : la branche vers le relais répond « porté » ou « pas porté » à chaque paquet, et cette réponse était jetée. Une route relayée est deux routes à la suite, chacune avec sa file, et rien ne disait ce que la première refusait. La branche compte maintenant ce qu'elle porte et ce pour quoi elle n'avait pas de place, en demandant la place avant de confier le paquet, exactement comme la pompe le fait depuis [D125](#d125-la-file-denvoi-tient-une-image-entière-et-le-transport-est-tenu-à-la-version-dont-la-comptabilité-est-juste-2026-09-02-pendant-m5).

**Ce que ça ne fait pas.** Ça ne dit pas pourquoi cette session-là est morte. Ça fait que la prochaine le dira : soit la branche écrit qu'elle n'avait plus de place, et la saturation est du côté de l'ordinateur qui envoie ; soit elle ne dit rien, la route élue est abandonnée avec sa ligne, et la perte est sur le fil. Les deux se ressemblaient trait pour trait, et c'est pour ça qu'on ne tranchait pas.

**L'essai suivant, le soir même, a répondu à moitié.** Deux minutes et demie de session relayée, puis la route s'arrête de porter pendant six secondes : la ligne existe maintenant, `the relay at … stopped answering and is given up`, suivie une seconde plus tard de la même route reprise à sept millisecondes. Aucune ligne de branche saturée, donc les paquets sont bien partis des deux ordinateurs et la perte est sur le fil. L'aiguilleur et le tunnel ont tous les deux survécu à la coupure ; ce sont les moteurs qui ont renoncé, le canal de contrôle du lecteur ayant déclaré l'autre bout mort au bout de huit secondes de silence.

**Et un quatrième silence, au milieu.** Le relais est le seul endroit qui voit les deux moitiés d'une route relayée, et il ne disait rien de ce qu'il voyait : sur les deux ordinateurs, une moitié de route qui lâche et une session qui s'arrête s'écrivent exactement pareil. Il écrit maintenant, quand un côté se remet à parler, combien de temps il s'était tu, et il dit en fin de session ce que chacun des deux a envoyé. C'est ce qui manque pour savoir laquelle des deux lignes cède, et il n'y avait aucun autre endroit d'où le savoir.

## D133. Une carte se rend à la session qui la tient, et à aucune autre (2026-09-03, pendant M6)

**Le relevé, et c'est le relais qui l'a donné.** Quatre sessions mortes dans la soirée, à trente-trois secondes, deux minutes trente, trente-six secondes et vingt-trois secondes, toutes de la même façon : plus rien ne traverse, les deux files débordent, les moteurs renoncent. Les lignes ajoutées le même soir ont tranché en une fois :

```
session h6XMjvdgxgqnS0jc: relayed, 17731 kB carried
  0829cc… (PC-VICTOR) sent 1165 kB,  last heard 587 ms ago,   0 packet(s) could not be handed to it
  1aed56… (PC-SAV)     sent 16566 kB, last heard 10359 ms ago, 0 packet(s) could not be handed to it
```

L'ordinateur regardé n'avait plus rien envoyé au relais depuis dix secondes et demie, pendant que l'autre parlait encore. Le relais n'a rien refusé, rien perdu, et les compteurs du système sur le serveur (`/proc/net/snmp`, `ip -s link`) ne bougent pas d'un paquet sur toute la durée de l'essai. La panne était donc entièrement chez l'ordinateur regardé, qui avait cessé d'émettre, sondes de l'aiguilleur comprises, sans que son propre journal en dise un mot.

**La cause.** Une carte vaut pour un ordinateur, pas pour une session : elle est tirée de l'empreinte, donc deux sessions de suite vers la même machine la partagent. Or l'interface ouvre une vraie session pour chaque question qu'elle pose au loin, ne serait-ce que pour lire un journal, et le tunnel de ces sessions-là ne se referme pas tout de suite : il tient trente secondes avant de renoncer, faute de nouvelles. Le déroulé était donc immanquable. Une session de question s'ouvre et prend la carte. La vraie session s'ouvre dix secondes plus tard et prend la même carte. Trente secondes après la première, son tunnel abandonne, et la porte rendait alors la carte, celle de la session en cours. À partir de cet instant l'aiguilleur ne connaît plus personne derrière cette carte : les sondes ne partent plus, tout ce que le transport confie est jeté en silence, et l'ordinateur d'en face meurt d'une absence.

**Ce qui est fait.** Rendre une carte se fait au nom d'une session, et n'a d'effet que si c'est bien cette session-là qui la tient. Et la porte ne rend plus rien du tout : la carte appartient au compte, qui l'a prise quand le serveur a présenté la session et qui la rend quand le serveur dit qu'elle est finie. Un tunnel qui renonce une demi-minute après son dernier paquet n'est pas ce qui décide de la fin d'une session, et n'avait aucune raison de disposer de quoi que ce soit.

**La leçon, la même que d'habitude.** Trois soirées à chercher dans le réseau ce qui était dans une table en mémoire, parce que la seule chose que faisait le défaut, c'était de se taire. Ce sont les lignes du relais, écrites deux heures plus tôt pour une tout autre hypothèse, qui ont montré du doigt la bonne machine en une seule lecture.

## D134. Le tunnel de l'ordinateur regardé suit le débit de la session, et pas un débit nominal (2026-09-04, pendant M6)

**Le relevé.** Deux journaux de la même session, à quatre-vingts mégabits, la même seconde :

```
PC-SAV     (celui qui regarde) : 5000000 bytes may be out unanswered at once
PC-VICTOR  (celui qu'on regarde) : 1250000 bytes may be out unanswered at once
             1575571 packets into the tunnel, 20729 thrown away for want of room
```

Les deux ordinateurs portaient la même session et ne tenaient pas la même fenêtre. Cinq millions d'octets, c'est une demi-seconde de flux à quatre-vingts mégabits, ce que le contrôleur de congestion est écrit pour tenir. Un million deux cent cinquante mille, c'est une demi-seconde à vingt : le profil par défaut. L'ordinateur qui envoie toute la vidéo tenait donc un huitième de seconde là où il devait en tenir une demie, et jetait vingt mille paquets faute de place.

**La cause.** Le côté client construit son tunnel au moment où la session s'ouvre, et connaît son débit : `Reach` le lui apporte. Le côté hôte n'a pas ce moment-là. Sa porte s'ouvre au démarrage du service, une fois pour toutes, bien avant qu'une session existe, et rien ne la lui décrivait ensuite. Elle prenait donc le profil nominal, quelle que soit la session, et le changement de débit en cours de route ne l'atteignait pas davantage.

**Ce qui est fait.** La forme du flux devient vivante. Le contrôleur ne garde plus un profil figé à la construction de la connexion : il lit, à chaque calcul de fenêtre, ce que la porte est en train de servir. La porte l'apprend de deux endroits, et ce sont les deux seuls qui le savent : le premier mot d'une session, la question des ports, qui porte désormais le débit et la cadence demandés ; et la demande de changement de débit en cours de session, qui existait déjà pour le moteur et prévient maintenant le tunnel avant lui. Quand plus aucune session n'est ouverte, la porte revient à ce avec quoi elle a été construite, pour qu'une session n'hérite jamais de la précédente. La branche de relais de l'ordinateur regardé partage la même forme vivante : c'est elle qui porte la vidéo quand la route est relayée, et elle était fausse pour la même raison.

**La file d'envoi, elle, ne peut pas suivre.** Le transport la fixe à la création de la connexion et ne la rouvre jamais. Elle est donc taillée sur le flux le plus rapide que le produit propose, lu là où la liste des débits est écrite, et sur rien d'autre : trop courte, elle coupe chaque image clé et l'image ne s'établit jamais ; trop longue, elle coûte un mégaoctet et un peu de retard après un arrêt que la session n'aurait pas passé du tout. Le relais du serveur est taillé de la même façon, pour la même raison en plus forte : il porte ce qu'on lui donne et n'a aucune session à lui.

**Ce que ça ne prétend pas être.** Ce n'est pas l'explication du silence d'une seconde qui revient sur l'une des deux machines. C'est ce qui fait que le tunnel tient ce silence-là au lieu de céder au premier hoquet de plus de cent vingt-cinq millisecondes, comme il le faisait depuis le début du côté regardé.

## D135. Une session ne se retrouve jamais sans route, et les deux bouts n'ont pas la même file (2026-09-04, pendant M6)

**Le relevé.** Session à 15 Mb/s, les deux ordinateurs sur la même version. La fenêtre vaut 937 500 octets des deux côtés, soit une demi-seconde à 15 Mb/s : le correctif D134 tient et n'est plus en cause. Ce qui suit l'est.

```
PC-VICTOR (qui regarde) : 38565 packets into the tunnel, 12978 onto the wire,
                          23805 thrown away for want of room
PC-SAV    (qu'on regarde): 55041 packets into the tunnel, 53376 onto the wire,
                          758 thrown away for want of room
```

Soixante-deux pour cent de rejet du côté qui n'envoie que du clavier et de la souris, un et demi du côté qui envoie toute la vidéo. La machine qui n'a rien à envoyer est celle qui étouffe.

**Trois défauts, et le troisième est de la veille.**

**Un.** La file d'envoi est taillée sur le flux le plus rapide que le produit propose, et cette taille était donnée aux deux bouts. Elle est juste pour l'ordinateur regardé : une image part d'un bloc et une file plus courte qu'une image coupe chaque image clé. Elle est fausse pour l'ordinateur qui regarde, qui n'encode rien. Un mégaoctet de paquets de cinquante octets, ce sont des milliers de paquets retenus et des dizaines de secondes de péremption. Et le canal qui les porte est le canal de contrôle du moteur, qui est **fiable** : il numérote et renvoie ce qui n'est pas accusé. Une file qui jette le plus vieux en silence transforme donc chaque perte en renvoi, et le renvoi retombe dans la même file pleine. Une main sur une souris finissait par produire quatre cent paquets par seconde. Les deux bouts d'une session ne sont pas semblables et ne l'ont jamais été : l'un envoie une image, l'autre envoie une main. `Sending` le dit maintenant, et chaque bout est taillé sur ce qu'il envoie, la branche de relais comprise.

**Deux.** L'aiguilleur abandonnait sa dernière route. Le raisonnement écrit était défendable : envoyer sur une route morte perd tout sans un mot, alors que laisser l'élection se vider garde les paquets et les envoie entiers dès qu'une route répond. Il garde huit paquets, soit un centième de seconde d'image, et avale tout le reste en disant au transport que c'est parti. Le 4 septembre, la route est revenue deux secondes après avoir été abandonnée ; entre les deux, l'ordinateur d'en face n'a rien reçu du tout, ni image, ni accusé de réception, et il est mort d'une absence. Une route qui a raté trois sondes n'est pas une route prouvée morte, seulement une qui a cessé de dire qu'elle est vivante. La dernière ne se rend donc plus. En contrepartie l'élection préfère désormais une route qui répond à une route plus courte qui se tait, faute de quoi la route qu'on garde ferait de l'ombre à la route qui va bien.

**Trois.** Le relais ne revenait jamais. `docs/NETWORK.md` promettait « gardé chaud toute la session, un direct qui meurt y revient » ; le code ouvrait une branche, la confiait à l'aiguilleur et rendait la main. Quand elle mourait, la tâche de lecture écrivait une ligne et s'arrêtait, et le laissez-passer était perdu avec la pile de la fonction qui l'avait construit : personne n'aurait pu rouvrir, même en le voulant. C'est ce qui s'est passé le 4 septembre à 10:35:14, un redémarrage du serveur ayant emporté la branche ; quarante secondes plus tard le direct lâchait, et il n'y avait plus rien derrière. La fonction est devenue un gardien : elle tient son laissez-passer, rouvre quand la branche casse, et s'arrête quand l'aiguilleur n'attend plus la carte pour cette session. **Sa limite est connue et n'est pas corrigée ici** : un laissez-passer vit cinq minutes, plus autant de tolérance d'horloge, donc au-delà d'une dizaine de minutes de session la réouverture se fait refuser et le journal l'écrit. Demander un nouveau laissez-passer en cours de session veut dire un message de plus dans le dialecte du serveur, et c'est une tranche à part.

**Et une famine que personne n'avait vue.** La lecture de la prise servait d'abord ce qu'un relais avait apporté, à tous les tours, et ne lisait la vraie prise que lorsque cette file était vide. Sous Windows le transport ne demande qu'un paquet par tour : un relais qui livre régulièrement tenait donc la prise directe fermée, et les sondes qui trouvent une route directe n'étaient jamais lues. Le relais garde son tour de faveur, sauf un sur huit.

**Ce que ça ne dit toujours pas.** Pourquoi les deux prises ont cessé de recevoir en même temps, à 10:35:44 et 10:35:46, sur l'interface VROOT. L'abandon de la route est postérieur de six secondes : c'est une conséquence, pas la cause. La famine de lecture est écartée par les mesures elles-mêmes, un aller-retour de dix millisecondes étant relevé au milieu du silence. Ce qui est corrigé ici, c'est tout ce qui a fait qu'un incident de deux secondes est devenu une session morte.

**La leçon, la même que D133 d'un cran plus bas.** L'endroit le plus grave du transport, celui où un paquet disparaît pendant que le transport le croit parti, était le seul qui n'écrivait rien. Il compte et il le dit, maintenant.

## D136. Le transport ne retient plus rien tant que la connexion vit (2026-09-04, pendant M6)

**Le relevé, et il vient de l'usage.** Une session de vingt-neuf minutes à 80 Mb/s, PC-VICTOR regardant PC-SAV par la route directe de l'interface VROOT, à sept millisecondes. Les deux journaux remis sur une même horloge, celle de PC-SAV avançant de deux secondes : l'écho d'une sonde que PC-VICTOR reçoit à 11:45:57 est le paquet que PC-SAV écrit avoir reçu « à 11:45:59 ».

```
11:45:50  plus rien n'arrive sur la prise, des deux côtés ; les sondes des deux
          aiguilleurs restent sans écho, par la route directe comme par le relais
11:45:53  l'image de PC-SAV arrive de nouveau chez PC-VICTOR, à soixante par
          seconde ; PC-SAV, lui, ne reçoit toujours rien
11:45:56  PC-VICTOR : the path is not taking packets as fast as the engine makes
          them, so the transport is throwing the oldest away, 560 so far,
          937500 bytes may be out unanswered at once
11:45:57  la route directe répond de nouveau à PC-VICTOR, et PC-SAV reçoit ses
          premiers paquets depuis sept secondes
11:46:00  moteur client : Control stream received unexpected disconnect event,
          connexion interrompue, code -1 ; la voie ferme
```

Entre 11:45:53 et 11:46:00, le moteur client demandait quarante fois par seconde l'invalidation des images de référence perdues pendant les trois secondes de silence (`Invalidate reference frame request sent (104974 to 105290)`), et pas une de ces demandes n'est arrivée. Côté regardé, rien n'a été jeté : 3 409 387 paquets confiés au tunnel, autant sur le fil.

**Le silence lui-même n'est pas dans le produit.** Il touche les deux directions à la même seconde, la route directe et la route relayée ensemble ; les sondes de l'aiguilleur, qui partent sur la prise sans passer par le transport, ne reviennent pas davantage ; et aucune des deux machines n'écrit « this computer did not run », donc les deux services ont tourné. Rien dans le produit n'agit à trente minutes de session : le ticket vit une minute, le laissez-passer cinq, le jeton de compte une heure et il ne porte pas la session. C'est le relevé que [D135](#d135-une-session-ne-se-retrouve-jamais-sans-route-et-les-deux-bouts-nont-pas-la-même-file-2026-09-04-pendant-m6) faisait déjà à 10:35:44 sur la même interface, et il est cette fois asymétrique : ce que PC-SAV envoie revient chez PC-VICTOR après trois secondes, ce que PC-VICTOR envoie n'atteint PC-SAV qu'après sept. Ce qui se tait est entre les deux sites, sur le chemin qui entre chez PC-SAV. Le produit ne peut pas dire lequel de ses maillons, et ce n'est pas lui qui le dira.

**Ce que le produit a fait de ce silence, et qui l'a tué.** Trois choses, qui se tiennent.

Un. Le canal de contrôle du moteur client renonce à dix secondes sans accusé de réception : c'est écrit dans le moteur (`enet_peer_timeout(peer, 2, 10000, 10000)`), hors d'atteinte. Le tunnel, lui, tient trente secondes. Toute coupure de plus de dix secondes finit donc la session quoi que fasse le tunnel ; celle-ci en durait sept, et devait être passée.

Deux. Pendant le silence, ce canal renvoie tout ce qui n'est pas accusé à chaque tour de son horloge, toutes les trente millisecondes environ, et le moteur y ajoute une demande d'invalidation par image reçue dès que l'image revient. Ce sont des centaines de paquets par seconde, dont chacun devient un paquet du transport, compté en vol tant que rien ne l'accuse. La fenêtre de l'ordinateur qui regarde valait une demi-seconde du débit demandé, 937 500 octets à 15 Mb/s ([D126](#d126-la-fenêtre-denvoi-se-mesure-en-temps-de-flux-pas-en-kilo-octets-2026-09-03-pendant-m5)) : elle était pleine à 11:45:56.

Trois. Une fenêtre pleine, chez ce transport, ne laisse plus partir que ses propres sondes, dont il double l'espacement à chaque silence : à sept secondes, la suivante est à cinq. Tant qu'une sonde n'est pas partie et revenue, rien de ce qui est en vol n'est déclaré perdu, donc la fenêtre reste pleine, donc rien ne part, accusés de réception de l'image compris. La route est revenue à 11:45:57 ; l'ordinateur qui regarde est resté muet trois secondes de plus, sa file de 32 Kio jetant les renvois du moteur, 1371 en tout, et le moteur a renoncé à 11:46:00, à la dixième seconde exactement.

**Ce qui est fait.** La fenêtre devient ce qu'une connexion peut avoir en vol avant de mourir du même silence : deux fois ce que le flux produit pendant la limite d'inactivité du transport, trente secondes, le facteur deux couvrant ce qui voyage à côté de l'image et n'est pas compté dans son débit. Elle ne se remplit donc jamais tant que la connexion vit, et le transport envoie tout ce qu'on lui confie, sur une route morte comme sur une route vivante : ce qui part sur une route morte est perdu au même titre que ce qui aurait été jeté de la file, et ce qui part sur une route revenue arrive tout de suite. L'ordinateur qui regarde, dont le flux n'en est pas un, prend la fenêtre du flux le plus rapide que le produit propose et non celle du débit demandé, qu'une main sur une souris et un canal qui se renvoie remplissaient en six secondes. La règle de D126 reste vraie et change d'échelle : ce qui a à tenir est une durée de flux, et la durée est celle de la vie d'une connexion, pas celle d'un hoquet.

**Ce que ça ne fait pas.** Une coupure de dix secondes tue encore la session, par les moteurs : le canal de contrôle du moteur client à dix secondes sans accusé, le moteur hôte à dix secondes sans nouvelles du client (`ping_timeout`, un réglage de sa configuration). Reculer ces deux limites est une décision à part, la première demandant un patch au moteur client. Et la cause du silence reste à trouver hors du produit : le journal des événements Windows des deux machines à l'heure de la coupure, carte réseau et adaptateur VROOT compris, les journaux de la box de chaque site, et un ping continu et daté pendant une session, vers l'adresse VROOT d'en face et vers le serveur, diront lequel des maillons se tait.

## D137. Deux interrupteurs d'essai sur le fil : le marquage ECN et le port fixe (2026-09-04, pendant M6)

**Le relevé, sans VPN cette fois.** Les deux ordinateurs en direct par leurs adresses publiques, le serveur n'ayant servi qu'à la rencontre. Deux silences en douze minutes, de quatre puis de dix secondes, des deux côtés à la fois, route directe et relais ensemble ; le relais entend les deux ordinateurs dès qu'ils se tournent vers lui, mais ce que chacun lui confie n'atteint pas l'autre avant plusieurs secondes. Le transport corrigé en [D136](#d136-le-transport-ne-retient-plus-rien-tant-que-la-connexion-vit-2026-09-04-pendant-m6) a passé le premier silence et rien n'a été jeté pendant le second ; le moteur client a renoncé à sa dixième seconde. Le même relevé au débit le plus bas donne les mêmes silences. Et un autre produit, sur les mêmes machines et les mêmes box, n'en voit aucun.

**Ce qu'on ne peut plus dire.** Ni le Proxmox, ni le WireGuard, ni le serveur, ni le débit : tous ont été sortis du chemin ou changés sans que rien ne change. Ce qui reste est entre les deux cartes réseau, et se distingue de l'autre produit par la forme de nos paquets. Deux différences sont à portée d'un essai.

**Ce qui est fait.** Deux interrupteurs dans la fenêtre, sous « Essais réseau », écrits dans `preferences.conf` comme les autres réglages ; basculer l'un d'eux rouvre la porte de l'ordinateur, comme un changement de façon de servir, parce que la porte lit ces deux choix une fois en s'ouvrant. `ecn` : QUIC pose un marquage ECN sur chaque paquet et le lit dans les accusés ; le produit ne se sert pas de la réponse, et certains équipements traitent un paquet marqué à part. Avec `no`, la marque est retirée sous le transport, sur la prise de l'aiguilleur et sur celle de chaque branche de relais ; le transport constate que le chemin ne la porte pas et cesse de la demander, ce qui est sa route ordinaire sur un chemin sans ECN. `fixed_port` : avec `no`, la porte écoute sur un port que le système choisit, que la rencontre par le serveur nomme telle quelle, à la place du 47000 qu'une box renvoie à la main. Ni l'un ni l'autre n'est un réglage : ce sont deux séances à comparer, sur les deux ordinateurs à la fois.

## D138. La patience d'une session est un seul nombre, et les moteurs ne décident plus seuls (2026-09-04, pendant M6)

**Le relevé, et il clôt deux pistes.** Deux séances de plus, le VPN coupé, les deux ordinateurs joints en direct par leurs adresses publiques, chacune avec un des deux interrupteurs de [D137](#d137-deux-interrupteurs-dessai-sur-le-fil--le-marquage-ecn-et-le-port-fixe-2026-09-04-pendant-m6) sur l'autre position : marquage ECN coupé et port 47000 pour la première, marquage rendu et port choisi par le système pour la seconde. Même panne les deux fois. Ni la marque des paquets ni le port fixe n'y sont pour quoi que ce soit, et le débit non plus, le plus bas donnant déjà la même chose la veille.

**Ce que les deux séances ont d'identique, à la seconde près.**

```text
T      le réseau se tait, dans les deux sens, route directe et relais ensemble
T+1    l'ordinateur qui regarde reçoit de nouveau ; celui qu'on regarde, non
T+6    l'ordinateur regardé reçoit de nouveau
T+7    la route directe répond de nouveau aux sondes des deux côtés
T+10   le moteur client : « Control stream received unexpected disconnect event »
```

Séance A : T = 18:42:32, mort à 18:42:42. Séance B : T = 19:14:15, mort à 19:14:25. Le tunnel, lui, n'a rien jeté ni perdu : 95 091 paquets confiés et 95 068 sur le fil pour l'une, 150 200 et 150 200 pour l'autre, la fenêtre de [D136](#d136-le-transport-ne-retient-plus-rien-tant-que-la-connexion-vit-2026-09-04-pendant-m6) ne s'étant jamais approchée de son bord. La route est revenue trois secondes avant la mort.

**La cause, et c'est un nombre.** Trois programmes portent une session et chacun tient sa propre patience : le tunnel trente secondes, le moteur hôte dix (`ping_timeout`), le canal de contrôle du moteur client dix (`enet_peer_timeout(peer, 2, 10000, 10000)`). C'est le plus court qui décide, donc toute coupure de plus de dix secondes finit une session que le tunnel aurait portée, et les deux nombres qui décident sont des nombres que personne n'a choisis pour ce produit. Le concurrent qui traverse le même réseau sans un accroc ne fait rien de plus malin : il pardonne plus longtemps.

**Ce qui est fait.** La patience devient un seul nombre, écrit une fois dans `zyr-proto`, `UNHEARD_LIMIT`, trente secondes : la durée qu'une route entre deux maisons met à revenir quand une box lâche ses traductions, et pas une attente que quelqu'un subit par accident, une session vraiment finie se fermant depuis la fenêtre. Le transport le lit à la place de sa constante. La configuration du moteur hôte le porte, ce qui ne coûte pas un patch, ce moteur ayant déjà la clé. Ce que ça coûte par ailleurs, et c'est assumé : une session dont le premier paquet vidéo n'arrive jamais échoue en trente secondes au lieu de dix.

**Et le moteur client, le même jour.** Son nombre est en dur dans `moonlight-common-c`, une bibliothèque séparée que Moonlight enveloppe et que notre fork prenait chez son projet d'origine : c'est le patch P-M12, et il a demandé un troisième fork. La durée entre dans la configuration du flux, en millisecondes, zéro gardant les dix secondes de toujours pour qui ne dit rien ; le moteur client la reçoit sur une option `--control-timeout`, et ZyrDesk y met `UNHEARD_LIMIT`. Aucun nombre de ZyrDesk n'entre dans un moteur : ce qui y entre est le droit de le choisir.

**Ce que ça ne prétend pas être.** Ce n'est pas la cause du silence, qui est hors du produit et reste à trouver du côté des deux box. C'est ce qui fait qu'un silence de moins d'une demi-minute redevient une image figée qui repart, au lieu d'une session fermée.

## D139. Quand plus rien ne répond, la session reste sur la route qui la porte (2026-09-04, pendant M6)

**Le relevé.** Vingt et une minutes et demie entre un portable en 5G et PC-VICTOR, en direct par IPv6, à 5 Mb/s. Le flux n'a pas faibli : 0,01 % d'images perdues sur le réseau, 38 ms d'aller-retour, 60 images par seconde jusqu'au bout. Puis les deux ordinateurs cessent d'entendre à deux secondes d'intervalle, sur la route directe et à travers le relais en même temps, et le moteur client rend la session dix secondes plus tard. Le troisième chemin réseau, après les deux fibres de [D138](#d138-la-patience-dune-session-est-un-seul-nombre-et-les-moteurs-ne-décident-plus-seuls-2026-09-04-pendant-m6), à donner exactement la même panne ; le réseau local, lui, tient une heure trente-quatre sans un accroc.

**Le défaut trouvé dedans, et il est à nous.** Pendant ces dix secondes, l'aiguilleur a fait l'aller-retour :

```text
T+2    le direct rate une sonde            -> la session passe au relais
T+4    le relais en rate une à son tour    -> la session revient au direct
T+6    le direct est abandonné             -> la session repasse au relais
```

`best` cherche d'abord une route qui répond ; quand aucune ne répond, elle retombe sur les autres, et là un chemin direct l'emporte sur le relais quel que soit son état. Une seule sonde ratée par le relais suffisait donc à rendre la session à la route qui venait d'être déclarée mourante. Quatre secondes de va-et-vient sur les dix que le moteur accordait alors, sans qu'aucune des deux routes ne porte quoi que ce soit.

**Ce qui est fait.** L'élection garde la route en place tant qu'aucune autre ne répond. Les deux règles d'avant sont intactes : un chemin direct validé prend la session au relais dès qu'il répond, et un chemin direct qui meurt la rend au relais dès qu'un autre répond. Ce qui disparaît est le choix entre deux routes également muettes, qui n'est pas un choix.

**Ce que ça ne prétend toujours pas être.** Le silence lui-même reste hors du produit : trois liaisons Internet différentes, trois pannes identiques, et le réseau local jamais. Ce qui est à nous est de le traverser, et c'est [D138](#d138-la-patience-dune-session-est-un-seul-nombre-et-les-moteurs-ne-décident-plus-seuls-2026-09-04-pendant-m6) plus celle-ci : une demi-minute de patience, et pas une seconde perdue à balancer entre deux routes mortes.

## D140. La quatrième patience, celle que personne n'avait vue (2026-09-04, pendant M6)

**Le relevé.** Première séance avec les trente secondes de [D138](#d138-la-patience-dune-session-est-un-seul-nombre-et-les-moteurs-ne-décident-plus-seuls-2026-09-04-pendant-m6) et l'élection de [D139](#d139-quand-plus-rien-ne-répond-la-session-reste-sur-la-route-qui-la-porte-2026-09-04-pendant-m6) des deux côtés. Huit minutes de flux propre, puis :

```text
22:29:46   le réseau se tait, des deux côtés
22:29:51   le moteur hôte : « CLIENT DISCONNECTED »
22:29:55   les deux routes répondent de nouveau, direct et relais
22:30:16   le moteur client rend la session, trente secondes après le silence
```

Les trente secondes ont donc tenu, et l'élection n'a plus fait de va-et-vient. Mais la route est revenue neuf secondes après le silence, et la session est morte quand même : le moteur hôte avait raccroché **cinq secondes** après le début du silence, et le moteur client a mis les vingt-cinq secondes restantes à s'apercevoir qu'il parlait à un mort.

**La cause.** Une session porte quatre patiences, pas trois. Le tunnel, le moteur hôte par sa clé `ping_timeout`, le canal de contrôle du moteur client par [P-M12](../patches/MANIFEST.md), et le pair du même canal **côté hôte**, qui n'a jamais été touché. Sunshine n'appelle nulle part `enet_peer_timeout` : ce pair garde les valeurs d'origine de sa bibliothèque, cinq secondes, et `ping_timeout` ne le concerne pas, cette clé ne gouvernant que les gardes de plus haut niveau du moteur. Cinq secondes étant la plus courte des quatre, c'était la seule qui décidait jamais quoi que ce soit, y compris pendant tous les relevés d'avant.

**Ce qui est fait.** [P-S7](../patches/MANIFEST.md) : à la connexion du pair, le moteur hôte lui donne `ping_timeout` pour patience, ce que ZyrDesk met déjà à `UNHEARD_LIMIT`. Aucun nombre de ZyrDesk n'entre dans le moteur, comme pour P-M12 : ce canal lit le réglage que le moteur porte déjà pour toutes ses autres attentes, au lieu de garder seul un nombre que personne n'a choisi pour ce produit.

**Ce qu'on sait maintenant du silence lui-même.** Il dure neuf secondes et la route revient. C'est la première fois qu'on peut l'affirmer, parce que c'est la première fois qu'un des quatre compteurs a laissé le temps de le voir.

## D141. Une branche de relais qui ne tient pas n'est pas redemandée trente fois par seconde (2026-09-04, pendant M6)

**Le relevé.** Une séance depuis un portable dont les paquets sortent tour à tour par deux adresses publiques, `92.184.103.192` et `92.184.103.56`. Aucune branche de relais ne survit à sa propre poignée de main : la connexion change d'adresse source sous elle et meurt. Le journal du portable, sur deux secondes :

```
22:21:58  the relay ... took the pass after 63 ms
22:21:58  the branch to the relay ... is gone, and this session still wants one
22:21:58  the relay ... took the pass after 89 ms
22:21:58  the branch to the relay ... is gone, and this session still wants one
          ... une trentaine de fois
```

Et le serveur, pour cette seule session, enregistre une trentaine d'entrées au relais, plusieurs `aborted by peer during the handshake`, et un `presented no pass`.

**La cause, et elle est dans le gardien de [D135](#d135-une-session-ne-se-retrouve-jamais-sans-route-et-les-deux-bouts-nont-pas-la-même-file-2026-09-04-pendant-m6).** La pause de deux secondes ne couvrait que le cas où la branche ne s'ouvre pas. Une branche qui s'ouvre puis meurt aussitôt renvoyait la boucle en tête sans une pause, et rien ne bornait le nombre d'essais. Le gardien qui devait garder le secours chaud le brûlait : un relais porte un nombre fixe de sessions, et chaque essai en prenait une place.

**Ce qui est fait.** La pause vaut pour tous les cas et grandit avec les échecs : chaque branche qui meurt jeune attend deux fois plus que la précédente, jusqu'à une demi-minute, et une branche qui a tenu remet la pause à deux secondes. La ligne du journal dit maintenant combien de temps la branche a tenu et quand la suivante sera demandée, ce qui distingue en une lecture un relais redémarré d'un chemin qui ne portera jamais de branche.

**Ce que ça ne change pas.** Le silence de neuf secondes est ailleurs, et cette séance ne l'éclaire pas : elle a été menée sur un binaire d'avant [D140](#d140-la-quatrième-patience-celle-que-personne-navait-vue-2026-09-04-pendant-m6), et son moteur hôte a raccroché cinq secondes après le silence, comme avant P-S7. Le relevé de D140 reste donc à faire.

## D142. Une sonde qui n'est jamais partie ne se lit plus comme une sonde sans réponse (2026-09-04, pendant M6)

**Le relevé, et c'est une objection.** Neuf secondes de silence, à la seconde près, sur un VPN entre deux maisons, sur deux fibres jointes en direct par leurs adresses publiques, sur une liaison 5G, et jamais sur le réseau local. Une panne de réseau ne dure pas neuf secondes à chaque fois : neuf secondes toujours, c'est un compteur, et un compteur vit dans du code.

**Ce que le produit ne pouvait pas répondre.** Toute la conclusion « le silence est hors du produit » repose sur une seule observation, répétée à chaque séance : les sondes de l'aiguilleur partent et rien ne revient. Or l'aiguilleur les envoie ainsi :

```rust
fn send_to(&self, destination: SocketAddr, contents: &[u8]) {
    let _ = self.socket.try_send(&Transmit { ... });
}
```

Toute erreur du système est jetée sans un mot. Une sonde que la prise a refusée et une sonde que personne n'a renvoyée produisent donc exactement la même suite de lignes, et c'est toujours la seconde qui est écrite : « stopped answering and is given up ». Le chemin du relais avait le même trou, `send_by` ignorant ce que `Branch::send` rend, et une branche disparue n'y écrivant rien du tout.

Autrement dit, il n'existait aucun endroit dans le produit capable de distinguer « le fil s'est tu » de « cette machine a cessé de parler ». Les deux relevés se lisaient pareil, et un seul des deux était nommé.

**Ce qui est fait.** Ce qui ne part pas est compté et dit : les paquets que la prise refuse, ceux qu'une branche de relais n'a pas la place de prendre, et ceux qui n'avaient plus de branche pour partir. La ligne est écrite au moment où ça arrive, à côté de celle qui dit que plus rien n'arrive, et elle nomme ce que le journal ne savait pas nommer.

**Ce que ça permet, et c'est le seul point.** À la prochaine séance qui se tait, une des deux lignes sera là et pas l'autre. Si la prise refusait, la panne est chez nous et le compteur de neuf secondes est le nôtre. Si elle ne refusait rien, alors nos paquets sont bien partis, et le silence est vraiment sur le fil. Cette question est ouverte depuis cinq séances et rien dans le produit ne pouvait la trancher.

## D143. Une sonde jamais partie ne compte plus contre la route (2026-09-05, pendant M6)

**Le relevé, et c'est le premier bon.** Trois heures et treize minutes entre un portable et PC-SAV, en direct par les adresses publiques. Elle ne s'est pas arrêtée : elle a été fermée depuis le menu flottant. Sur toute sa durée, cinquante millions de paquets confiés au tunnel côté regardé, autant sur le fil, **zéro jeté faute de place**, et deux cent vingt-sept mille dans l'autre sens, zéro jeté aussi. Une dizaine de silences d'environ une seconde l'ont traversée sans que rien ne cède : la route passe au relais, revient, et la session continue. Ce que [D136](#d136-le-transport-ne-retient-plus-rien-tant-que-la-connexion-vit-2026-09-04-pendant-m6) à [D141](#d141-une-branche-de-relais-qui-ne-tient-pas-nest-pas-redemandée-trente-fois-par-seconde-2026-09-04-pendant-m6) visaient est atteint.

**Et le compteur de [D142](#d142-une-sonde-qui-nest-jamais-partie-ne-se-lit-plus-comme-une-sonde-sans-réponse-2026-09-04-pendant-m6) a répondu à la question qu'il existait pour poser.** Vingt-trois fois en trois heures, la prise de PC-SAV a refusé un paquet à nous. Et chacune de ces lignes est suivie, deux secondes plus tard, de la même autre :

```
00:57:57  1 packet(s) of this computer's own did not leave it, 12 in all
00:57:59  card ...: 90.112.28.241:65371 did not answer a probe
01:02:44  1 packet(s) of this computer's own did not leave it, 14 in all
01:02:46  card ...: 90.112.28.241:65371 did not answer a probe
01:38:24  1 packet(s) of this computer's own did not leave it, 17 in all
01:38:26  card ...: 90.112.28.241:65371 did not answer a probe
02:00:31  1 packet(s) of this computer's own did not leave it, 21 in all
02:00:33  card ...: 90.112.28.241:65371 did not answer a probe
```

La sonde restée sans réponse était la sonde jamais partie. Quatre des treize changements de route de cette séance viennent de là, et le journal les nommait tous « la route a cessé de répondre ». Le doute était fondé : une part du silence était bien la nôtre.

**Ce qui est fait.** Une route porte maintenant, à côté de sa dernière sonde, si cette sonde a quitté la machine. Le tour de surveillance ne compte un manque que sur une sonde réellement partie ; celle que la prise a refusée n'est ni un manque ni une réponse, et la route est resondée au tour suivant comme si de rien n'était. La reprise est écrite là où le prochain tour la lit, après l'envoi et hors du verrou.

**Ce que ça ne dit toujours pas.** L'autre famille de silences reste entière : ceux où la prise ne refuse rien et où plus rien n'arrive pendant une seconde, sur les deux machines à la fois. Ceux-là sont dehors, et cette séance les a tous traversés sans dommage. Il reste à savoir pourquoi ils existent, et cette question n'a plus d'urgence : elle ne coûte plus une session.

## D144. Ce que l'ordinateur atteint dehors est mesuré par le produit, et plus à la main (2026-09-05, pendant M6)

**Le relevé, et il a fallu deux fenêtres de commande pour l'avoir.** Une séance de six minutes entre un portable en Wi-Fi et PC-SAV, avec un `ping 8.8.8.8` lancé à la main de chaque côté. Le portable perd deux pings d'affilée, noyés à la ligne 260 de 416 ; PC-SAV n'en perd aucun sur 254. Et le service écrit, au même moment, des deux côtés :

```
02:47:34  [portable] plus un paquet reçu depuis 1049 ms
02:47:35  [PC-SAV]   plus un paquet reçu depuis 1000 ms
```

Une seule coupure dans la séance, deux pings perdus sur une seule des deux machines, même durée. Le portable a perdu Internet deux secondes ; PC-SAV allait bien et a simplement cessé d'entendre quelqu'un qui n'était plus là. C'est la première fois qu'une des questions ouvertes depuis six séances se ferme, et c'est une mesure prise hors du produit qui l'a fermée.

**Pourquoi le produit ne pouvait pas la prendre.** Un silence a trois causes qui s'écrivent pareil : l'ordinateur d'en face s'est tu, la route entre les deux ne porte plus, ou la liaison de cet ordinateur-ci s'est absentée. Le produit dit beaucoup des deux premières. De la troisième il ne peut rien dire, et pas faute de compteurs : toutes ses mesures voyagent par le lien en question, donc un lien absent emporte la mesure avec lui. [D142](#d142-une-sonde-qui-nest-jamais-partie-ne-se-lit-plus-comme-une-sonde-sans-réponse-2026-09-04-pendant-m6) avait ouvert la moitié de la question, celle des paquets que la prise refuse ; l'autre moitié demande un témoin qui ne dépende de rien de nous.

**Ce qui est fait.** Une mesure de plus, à côté de la session, sur une prise à elle, vers un ordinateur qui n'a rien à voir avec ZyrDesk : une question au résolveur public `8.8.8.8`, une fois par seconde, dont la réponse ou l'absence de réponse est écrite dans `logs/reach.log`. Tenue seulement pendant qu'une session est ouverte, des deux côtés, puisque hors session il n'y a rien à expliquer. Une question et pas un écho, parce qu'un écho demande une prise brute et le droit de l'ouvrir, là où celle-ci ne demande rien et répond à la même chose.

Et le journal du service, lui, ne reçoit que les deux moments qui comptent : celui où cet ordinateur cesse d'atteindre Internet, et celui où il y revient. C'est la ligne qui manquait, et elle dira désormais d'elle-même ce qu'il a fallu deux fenêtres de commande et une lecture de quatre cents lignes pour établir.

**Ce que ça coûte.** Trente-six octets par seconde et un fichier qui se coupe tout seul, comme les autres journaux du produit.

**Et il se vide avec les autres.** Vider le journal depuis la fenêtre, ou le demander à l'ordinateur d'en face, vide aussi ce relevé : la table de ce qui est vidé cesse d'être la table de ce qui est copié, parce que ce fichier a besoin d'être dans la première et n'a rien à faire dans la seconde. Sans quoi on relirait trois semaines de relevé en face d'une séance de cinq minutes, ce que vider le journal avant un essai existe précisément pour éviter.

## D145. Le silence était le Wi-Fi du portable, et le produit le dit maintenant tout seul (2026-09-05, pendant M6)

**Le relevé, et c'est le dernier de cette série.** Six heures et vingt et une minutes entre un portable en Wi-Fi et PC-SAV. Elle ne s'est pas arrêtée : elle a été fermée depuis le menu flottant. Cent trois millions de paquets confiés au tunnel côté regardé, autant sur le fil, **zéro jeté**, et quatre cent trente-six mille dans l'autre sens, zéro jeté aussi.

**La mesure de [D144](#d144-ce-que-lordinateur-atteint-dehors-est-mesuré-par-le-produit-et-plus-à-la-main-2026-09-05-pendant-m6) a répondu à la première séance.** Neuf fois, le portable a cessé de recevoir. Neuf fois sur neuf, il avait cessé d'atteindre Internet à la même seconde :

```
07:49:31  plus un paquet reçu depuis 1059 ms
07:49:32  cet ordinateur n'atteint plus 8.8.8.8:53
07:49:36  cet ordinateur atteint de nouveau 8.8.8.8:53
```

Et ainsi à 08:28, 08:30, 08:40, 08:55, 09:04, 09:22, 09:24 et 09:37. Deux pertes de plus, à 08:50:49 et 08:51:18, ont été si brèves qu'aucun silence de session ne les a suivies.

**Le journal de PC-SAV, lui, ne porte pas une seule de ces lignes.** Cette machine n'a jamais perdu Internet de toute la séance. Ses propres silences arrivent chaque fois une à deux secondes après ceux du portable : elle cessait d'entendre quelqu'un qui n'était plus sur les ondes.

**Ce que ça clôt.** [D136](#d136-le-transport-ne-retient-plus-rien-tant-que-la-connexion-vit-2026-09-04-pendant-m6) à [D143](#d143-une-sonde-jamais-partie-ne-compte-plus-contre-la-route-2026-09-05-pendant-m6) ont toutes fini sur la même réserve : « le silence reste hors du produit et reste à trouver ». Il est trouvé, et il n'y avait rien à trouver dans le code : une liaison Wi-Fi qui s'absente quelques secondes toutes les cinq à quinze minutes, ce qu'une carte Wi-Fi fait en cherchant ses canaux ou en changeant de borne. Le produit ne pouvait pas le dire, faute d'un témoin indépendant de lui ; il en a un depuis hier soir, et la première séance a suffi.

**Ce que ça ne clôt pas, et c'est le vrai résultat.** Rien de tout cela n'a coûté la session. Neuf coupures traversées, six heures vingt, et c'est la personne qui a décidé de la fin. Une semaine plus tôt, la première de ces neuf coupures aurait suffi.

## D146. « Rien n'est revenu » couvrait quatre pannes, dont deux qui ne sont pas Internet (2026-09-05, pendant M6)

**L'objection, et elle est juste.** [D145](#d145-le-silence-était-le-wi-fi-du-portable-et-le-produit-le-dit-maintenant-tout-seul-2026-09-05-pendant-m6) a nommé le Wi-Fi du portable. C'est faux : la session locale passe par la même carte, la même box, et n'a jamais vu une seule de ces coupures, avec l'aiguilleur et ses sondes en marche puisqu'une session entre deux ordinateurs du compte passe toujours par le serveur, même sur le même réseau. Si la radio s'absentait, le local s'absenterait avec elle.

Et la charge n'y est pour rien non plus : le même relevé au débit le plus bas donne les mêmes silences (D138), et la séance en 5G à 5 Mb/s aussi (D139). Trois accès Internet, trois liens physiques, tous les débits : la panne est là. Le réseau local : jamais.

**Le défaut trouvé, et il est dans la mesure elle-même.** `ask_once` rendait « rien » pour quatre pannes qui n'ont rien à voir : la prise que le système refuse d'ouvrir, la table de routage sans issue, la prise qui refuse le paquet, et la question partie sans réponse. Les quatre s'écrivaient « rien n'est revenu », et le journal en concluait « la liaison de cet ordinateur est partie ». Les deux premières ne sont pas Internet du tout : ce sont cet ordinateur-ci, et les nommer ainsi est exactement l'erreur que [D142](#d142-une-sonde-qui-nest-jamais-partie-ne-se-lit-plus-comme-une-sonde-sans-réponse-2026-09-04-pendant-m6) existe pour empêcher, un étage plus haut.

Une mesure censée départager « le fil s'est tu » de « cette machine a cessé de parler » les confondait donc dans son propre compte rendu, et la conclusion de D145 s'appuie dessus.

**Ce qui est fait.** Trois réponses au lieu de deux : elle est revenue, elle est partie sans revenir, ou elle n'est jamais partie et le système dit pourquoi. Le journal du service nomme la troisième pour ce qu'elle est.

**Ce qu'il reste à mesurer, et personne ne l'a fait.** Ce relevé a un jour ; toutes les séances locales lui sont antérieures. On ne sait donc pas si cet ordinateur perd Internet pendant une séance locale. S'il le perd sans que la séance en souffre, les coupures sont un bruit de fond permanent et le local y est simplement insensible : c'est dehors, et D145 avait raison sur le fond en se trompant de coupable. S'il ne le perd pas, alors ouvrir une session à travers Internet fait perdre Internet à la machine, et il faudra chercher chez nous.

## D147. Les coupures sont sur l'accès partagé, en amont des deux machines (2026-09-05, clôture de la réserve ouverte depuis D136)

**Le relevé, et c'est exactement celui que [D146](#d146--rien-nest-revenu--couvrait-quatre-pannes-dont-deux-qui-ne-sont-pas-internet-2026-09-05-pendant-m6) réclamait.** Vingt-huit minutes entre le portable en Wi-Fi et PC-VICTOR **en Ethernet**, sur le même réseau local, par le serveur et l'aiguilleur comme toute séance entre deux ordinateurs du compte. Elle ne s'est pas arrêtée : elle a été fermée depuis le menu flottant.

**Les deux machines ont perdu Internet, aux mêmes secondes, trois fois.**

```
           perdu       revenu
portable   10:13:17    10:13:22
PC-VICTOR  10:13:17    10:13:22
portable   10:19:45    10:19:50
PC-VICTOR  10:19:45    10:19:50
portable   10:33:07    10:33:11
PC-VICTOR  10:33:06    10:33:10
```

**Et la séance n'en a rien vu.** 31 371 paquets confiés au tunnel, 31 371 sur le fil, zéro jeté faute de place, zéro trop gros ; 8 148 607 remis au moteur, zéro perdu en chemin ; aller-retour 2 ms ; et le moteur client dit `Frames dropped by your network connection: 0.00%`. Aucun silence, aucun changement de route, rien.

**Ce que ça tranche.** Des deux branches que D146 laissait ouvertes, c'est la première : les coupures sont un bruit de fond permanent de l'accès à Internet, toutes les six à quinze minutes, présent que ZyrDesk traverse Internet ou non. Le réseau local y est insensible parce qu'il ne passe pas par le morceau qui tombe. Ouvrir une session ne fait rien perdre à personne.

**Et ça corrige D145 sur le coupable.** PC-VICTOR est branché par câble et perd l'accès à la même seconde que le portable en radio. Ce n'est donc ni une carte Wi-Fi, ni une machine : c'est ce que les deux partagent en amont, la box et ce qu'il y a derrière. L'objection de Victor était juste sur le raisonnement comme sur la conclusion.

**Ce que ça clôt.** [D136](#d136-le-transport-ne-retient-plus-rien-tant-que-la-connexion-vit-2026-09-04-pendant-m6) à D146 finissent toutes sur la même réserve : « le silence reste hors du produit et reste à trouver ». Il est trouvé et il est situé, hors de portée du code. Quatorze séances y auront été passées, et pas une ligne n'était à corriger de ce côté-là.

**Ce qui reste, et c'est le vrai travail.** Le produit ne peut pas empêcher ces coupures : il doit les traverser. C'est ce qu'il fait depuis [D143](#d143-une-sonde-jamais-partie-ne-compte-plus-contre-la-route-2026-09-05-pendant-m6), trois heures treize avec une dizaine de silences, puis six heures vingt et une avec neuf, sans qu'aucune séance ne cède. La série des neuf secondes appartient au passé du produit, pas à son présent.

## D148. Une carte porte une seconde porte, qui ne connaît que ce réseau (2026-09-05, pendant M6)

**Ce que [D147](#d147-les-coupures-sont-sur-laccès-partagé-en-amont-des-deux-machines-2026-09-05-clôture-de-la-réserve-ouverte-depuis-d136) laisse sur la table.** Les coupures sont dehors, la séance locale les traverse sans les voir, et pourtant ouvrir cette séance locale demande quelque chose au serveur. `where_to_knock` cherche un rendez-vous dès que l'ordinateur visé est un appareil du compte, même annoncé sur ce réseau, même à deux mètres. La raison est bonne : un rendez-vous apporte plus de routes qu'une adresse, et l'aiguilleur sonde les adresses locales en premier, si bien que la séance reste locale. Mais son ouverture, elle, sort de la maison, et [NETWORK.md](NETWORK.md) §5 écrivait le contraire depuis le premier jour : « en réseau local, le serveur n'est même pas consulté ». C'était vrai quand il n'y avait pas de compte, et faux depuis qu'il y en a un.

**Ce qui est fait.** La carte d'un ordinateur que ce réseau annonce porte une maison à côté de l'icône du journal. Elle ouvre la même séance par une seule voie : les adresses d'ici, une route, aucun relais, et le compte pas même interrogé. Le mot qui apparaît au survol dit laquelle des deux voies la main est en train de choisir, à la place qui lui était déjà réservée sur la carte.

Le choix voyage jusqu'au service dans la demande elle-même, comme un champ ajouté après coup se lit dans ce dialecte : absent, il vaut « la meilleure voie », ce que demandait toute fenêtre d'avant. Une voie locale demandée pour un ordinateur que ce réseau n'annonce pas est refusée en toutes lettres, plutôt que de laisser une route du serveur échouer à se résoudre et raconter autre chose.

**Ce que ça garantit, et c'est le seul point.** Une séance ouverte par cette porte ne peut pas être expliquée par le serveur, par le relais, par le compte, ni par ce qu'il y a après la box. Ce qu'elle fait, elle le fait avec ce réseau et rien d'autre. C'est la mesure que [D146](#d146--rien-nest-revenu--couvrait-quatre-pannes-dont-deux-qui-ne-sont-pas-internet-2026-09-05-pendant-m6) réclamait, rendue disponible d'un clic au lieu de dépendre d'un compte détaché ou d'un serveur injoignable.

**Ce que ça ne fait pas.** Elle ne juge pas les adresses. Elles viennent de ce que ce réseau a annoncé ou de ce que quelqu'un a écrit ; inventer ici une règle sur celles qui seraient assez proches serait une seconde promesse que personne n'a demandée. La promesse tenue est celle qui compte : rien hors de cette machine n'est consulté pour savoir où frapper.

## D149. Le journal dit sur quel port cet ordinateur attend vraiment (2026-09-05, pendant M6)

**Ce qu'une panne a montré.** Une session par la maison de [D148](#d148-une-carte-porte-une-seconde-porte-qui-ne-connaît-que-ce-réseau) échoue : trois adresses essayées, trente secondes, « ne répond pas sur le port 47000 ». En face, rien du tout dans le journal : pas un refus, pas une trace, comme si personne n'avait frappé. Et pourtant les deux machines se voient sur le réseau, s'annoncent, se lisent le journal l'une l'autre par le serveur. La question qui décide est simple, et aucun des deux journaux ne peut y répondre : cet ordinateur écoute-t-il sur 47000 ?

Il peut ne pas y écouter. `fixed_port = no` ([NETWORK.md](NETWORK.md) §8) fait prendre à la porte un port que le système choisit à chaque démarrage, que seule une rencontre par le serveur sait nommer. D'en face, c'est exactement ce qu'on voit : le compte marche, le relais marche, le réseau local ne répond pas. Indiscernable d'un réseau qui jette les paquets, et rien nulle part ne tranche.

**Pourquoi la ligne existait et ne servait à rien.** Le service écrivait bien « tunnel open on ... » au démarrage. Une seule fois. Or le protocole d'essai demande de vider les deux journaux avant chaque essai, ce qui est la bonne méthode et détruit précisément cette ligne-là : au moment où on lit, le journal a perdu ce qu'il fallait pour être lu. Une information écrite une fois au démarrage n'est pas une information disponible.

**Ce qui est fait.** L'en-tête du journal, lui, est relevé à l'instant où on le demande : il porte maintenant une ligne **Tunnel**, à côté de l'accès distant qui dit l'intention. Elle dit le port réellement ouvert, et quand ce n'est pas le nôtre elle nomme l'interrupteur qui en est la cause et ce qu'il coûte. Relevée sur la prise et non sur le réglage : ce qu'une session vient frapper est le port qui est ouvert, et un journal qui rapporterait l'intention se tromperait exactement quand ça compte. Porte fermée se dit aussi, et autrement qu'un port inconnu.

Et l'échec d'une voie locale ne s'arrête plus à « ne répond pas ». Les adresses essayées venaient de ce que ce réseau annonçait à l'instant : la machine est donc là et répond. Ce qui n'a pas répondu est le port du tunnel, et d'ici les trois causes possibles sont indiscernables ; elles sont donc nommées toutes les trois, dans l'ordre, et la dernière renvoie à la ligne Tunnel d'en face, qui est à un clic sur la carte même où l'on vient d'échouer.

**Ce que ça ne fait pas.** L'annonce du réseau local continue de dire 47000 et non le port réel, et la voie locale continue d'y frapper. C'est voulu : cet interrupteur est un interrupteur d'essai, dont tout l'objet est de fermer le port connu pour vérifier que la rencontre par le serveur tient seule (D137). Le faire annoncer son vrai port le viderait de son sens. Ce qui manquait n'était pas de contourner l'interrupteur, c'était de le voir.

## D150. En mode bureau, le curseur est dessiné ici (2026-09-05, pendant M6)

**Le relevé.** « La souris en mode bureau, y'a quand même une latence, en fonction du réseau bien sûr. Y'aurait pas moyen que ce soit le curseur local, comme ça pas de latence du tout même si le réseau est éclaté ? Un peu comme font les logiciels de prise en main à distance. Mais fais attention, touche uniquement au mode bureau, surtout pas au mode jeu. »

**Pourquoi la latence était structurelle.** Le curseur qu'on voyait était celui de l'ordinateur distant, gravé dans l'image par son moteur. Ce n'est pas un curseur en retard : c'est la réponse de la machine d'en face à un mouvement qui a traversé le réseau deux fois et s'est fait encoder au passage. Aucun débit ne raccourcit ça. Sur un bureau, où l'on vise avant de cliquer, ça se paie à chaque geste.

**Ce qui a été vérifié dans les deux moteurs, et non supposé.** Les deux interrupteurs nécessaires existent déjà et sont officiels, donc aucun patch et le plafond de la pile Moonlight reste où il est. Côté client, `Ctrl+Alt+Maj+C` montre le curseur de cet ordinateur-ci sur l'image ; il est éteint par défaut, ce qui est très exactement la panne décrite. Côté hôte, `Ctrl+Alt+Maj+N` arrête de graver le curseur dans le flux, et la documentation de Sunshine recommande elle-même ce raccourci pour le bureau à distance. La lettre N n'est aucune de celles que le moteur client garde pour lui, donc elle traverse jusqu'à l'hôte : les deux bouts se demandent par le même moyen.

**Le mode jeu est protégé par le moteur, pas seulement par nous.** Le moteur client refuse net le curseur local hors du mode bureau et écrit son refus. Un jeu lit du mouvement et non une place, dessine son propre curseur, et un second dessiné ici resterait planté au milieu de l'image. Les deux bouts sont donc rendus en repassant en mode jeu, par le même suiveur qui les a posés.

**Ce qui a été choisi, et ce que ça coûte.** Le curseur d'en face est caché plutôt que gardé : un seul curseur à l'écran, le sien, sans latence. Le prix est réel et assumé : le protocole ne transporte aucune forme de curseur, elle n'existe que dessinée dans l'image. On garde donc la flèche simple partout, sans barre verticale sur un champ de texte, sans flèches de redimensionnement sur un bord, sans sablier quand la machine d'en face réfléchit.

**Le point fragile, nommé.** L'interrupteur de l'hôte est global à son moteur, qui vit aussi longtemps que son service, et il ne se lit pas : il se bascule à l'aveugle. Il est donc rendu avant la fin de session, à travers le lecteur tant qu'il en existe un. Une session qui meurt sans passer par là, machine qui plante ou réseau qui tombe, laisse ce moteur sans curseur jusqu'à ce que son service le relance. Ce que ça coûte se voit tout de suite, deux curseurs ou aucun sur une session suivante vers une autre machine, et se répare par l'interrupteur. C'est le meilleur atteignable avec une bascule qui ne se lit pas, et c'est écrit ici pour que ça ne se redécouvre pas.

## D151. La forme du curseur voyage à côté de l'image (2026-09-05, pendant M6)

**Le relevé.** « Ça, ça ne me convient pas, il ne faut pas que ça change le comportement. Tous les logiciels n'ont pas ce problème, donc tu te débrouilles, même s'il faut patcher les moteurs, mais je veux que ça fonctionne nickel. » Puis, pour lever toute ambiguïté : « Je ne veux pas voir le curseur distant, je veux que ce soit le curseur local mais qui réagisse à tout, genre rond de chargement, texte. »

**Ce que [D150](#d150-en-mode-bureau-le-curseur-est-dessiné-ici-2026-09-05-pendant-m6) avait laissé sur la table.** Le curseur suivait enfin la main sans réseau au milieu, et il était devenu une flèche quoi qu'il survole. Or un bureau dit ce qu'un clic va faire par la forme du curseur et par presque rien d'autre : champ de texte, lien, bord de fenêtre, machine occupée se ressemblaient tous. Pour un produit de prise en main à distance, ce n'était pas un détail d'apparence.

**Pourquoi ce n'était pas un interrupteur oublié.** Le protocole que parlent les moteurs ne transporte aucune forme de curseur, nulle part : celle de l'hôte n'existe que dessinée dans l'image par son moteur. Il n'y avait donc rien à allumer, il fallait la faire voyager. C'est exactement ce qui distingue les logiciels de prise en main : ils ont chacun leur canal pour ça. ZyrDesk en a un aussi, entre les deux services, et il porte déjà le journal, les écrans et le débit.

**La route écartée, et pourquoi.** La route juste au sens du protocole serait un message de plus dans le canal de contrôle des moteurs : événementiel, sans interrogation répétée, et capable de porter une image pour un curseur qu'un programme a dessiné lui-même. Elle exige de patcher `moonlight-common-c`, qui est un submodule imbriqué pointant sur l'amont : il faudrait un troisième fork. Ce n'est pas une décision de code mais de dépôt, et elle n'a pas été prise à la place de Victor.

**La route retenue, en quatre pièces.** L'hôte lit son curseur ; la forme voyage sur le canal de ZyrDesk, version 16 du dialecte ; le client l'écrit dans un fichier ; le moteur client la pose sur son propre curseur. Un seul patch moteur, [P-M13](../patches/MANIFEST.md), et dans le mécanisme qu'un patch existant avait déjà ouvert : la pile ne grandit pas d'une idée, seulement d'un fichier suivi.

**Où l'hôte lit, et pourquoi c'est là toute la difficulté.** Un service siège dans une session sans écran, sans clavier et sans souris : l'y interroger répond sur un bureau que personne ne regarde. La réponse vit sur le bureau qui a l'entrée, lequel change quand la machine se verrouille ou demande un mot de passe. Un fil se tient donc dessus et le suit, et il ne s'y tient que pendant qu'on lui demande quelque chose : une machine que personne ne regarde ne lit rien.

**Un mot et jamais une image.** L'ordinateur qui regarde possède déjà les douze formes, dessinées par son propre système, à sa taille et à son agrandissement. Une image arriverait aux mesures de la machine d'en face et serait fausse sur un écran qui grossit autrement. Le prix est nommé : un curseur qu'un programme dessine lui-même ne ressemble à aucune des douze et rend la flèche, ce que le système fait aussi de son côté.

**Et c'est instrumenté aux deux bouts, exprès.** Cinq endroits et deux machines : chaque côté écrit une ligne en fin de session qui répond aux deux seules questions qu'un curseur resté en flèche pose, à savoir si quoi que ce soit a été lu ou reçu, et si autre chose qu'une flèche est passé. Une ligne par forme en ferait vingt par seconde et ne répondrait à ni l'une ni l'autre.

## D152. Le curseur d'en face réapparaissait pendant qu'on déplace une fenêtre, et c'est Windows qui le dessine (2026-09-06, pendant M6)

**Le relevé.** « Ça marche ! Y'a juste un petit bug : quand je drag and drop une fenêtre sur l'hôte, j'ai du coup le curseur distant qui apparaît pendant le déplacement. »

**Ce que Windows fait, et qui n'est pas une panne.** Pendant qu'une fenêtre est déplacée ou redimensionnée, Windows arrête de laisser la carte graphique porter le curseur et le compose lui-même avec la fenêtre, pour que les deux bougent ensemble et qu'aucun ne soit une image en retard sur l'autre. C'est une optimisation volontaire du gestionnaire de fenêtres, documentée comme telle.

**Pourquoi aucun réglage ne pouvait le retirer.** L'interface de capture de Windows le dit noir sur blanc : ou bien le curseur est déjà dessiné dans l'image du bureau, ou bien il est fourni à part. Quand il est dessiné dedans, elle répond qu'il n'y a pas de curseur séparé, et il est dans les pixels avant que le moteur ne les reçoive. L'interrupteur de [D150](#d150-en-mode-bureau-le-curseur-est-dessiné-ici-2026-09-05-pendant-m6) n'avait donc plus rien à éteindre : il empêche le moteur d'en ajouter un, il ne peut pas en enlever un déjà là. Ce n'est pas non plus une affaire de méthode de capture : l'autre méthode que sait faire le moteur hôte ne filme pas les demandes d'autorisation de Windows, ce qui coûterait bien plus cher que ce que ça réparerait.

**La route écartée, et pourquoi.** Éteindre le curseur de l'hôte à la source, en remplaçant ses curseurs système par des transparents le temps de la session, marcherait quelle que soit la façon dont Windows compose. C'est un changement global sur la machine d'en face, à remettre en état après coup et même après une coupure de courant, qui écraserait au passage le jeu de curseurs personnalisé de qui en a un, et qui laisserait quand même passer les curseurs qu'un programme dessine pour lui-même. Beaucoup de machinerie et de risque pour couvrir un cas de plus.

**La route retenue.** Quand Windows dessine le curseur lui-même, l'hôte le dit, et l'ordinateur qui regarde range le sien. Un mot de plus dans le vocabulaire des formes, `theirs`, qui n'est pas une forme mais l'absence de forme, et le moteur client donne alors à son curseur une apparence vide. Il y a donc toujours exactement un curseur à l'écran : celui d'ici la plupart du temps, celui d'en face pendant qu'une fenêtre est déplacée, lequel bouge de toute façon avec la fenêtre qu'il traîne. Une forme vide et non un masquage : montrer ou non le curseur appartient au mode de souris du moteur, et y toucher depuis le suiveur laisserait les deux en désaccord au premier changement.

**Le prix, nommé.** Pendant le déplacement d'une fenêtre, la latence du curseur revient, puisque c'est celui d'en face qu'on voit. La bascule coûte à peu près un aller-retour à chaque bout du déplacement, donc sur un réseau mauvais il reste un bref instant à deux curseurs au début et à la fin. Et un programme qui dessine son propre curseur en dehors de ce cas n'est toujours pas couvert : ni la capture ni la lecture ne savent le nommer.

**Un effet de bord réparé au passage.** Cesser de suivre le curseur effaçait le fichier, ce qui ne dit rien à un moteur encore en marche : il restait sous la dernière forme reçue. C'était un sablier sur une machine qui ne fait rien ; avec le nouveau mot, ç'aurait été un écran sans curseur du tout. La flèche ordinaire est maintenant écrite au lieu d'effacer.

## D153. Les trois interrupteurs du curseur sont un seul changement (2026-09-06, pendant M6)

**Le relevé.** « La souris en mode jeu, il n'y a plus de curseur. »

**Le trou, mesuré dans le journal.** À 09:07:13 le menu met « Souris » sur « Jeu » et jette `Ctrl+Alt+Maj+M` ; la paire qui va avec, celle des deux curseurs, n'est partie qu'à 09:07:32. Dix-neuf secondes. Entre les deux, le moteur d'ici avait déjà cessé de dessiner son curseur, le mode jeu le cachant lui-même, et l'ordinateur d'en face ne dessinait toujours pas le sien : aucun curseur nulle part. La veille qui pose ces deux interrupteurs s'abstient tant que le menu est ouvert, et c'est du menu qu'on change de mode.

**Le second défaut, dans le même échange.** Le moteur client ne prend l'interrupteur du curseur d'ici qu'en mode bureau, et le refuse en mode jeu en le disant dans son propre journal : « Cursor can only be shown in remote desktop mouse mode ». ZyrDesk le jetait quand même en passant en jeu et l'écrivait comme fait. Au retour au bureau il l'aurait jeté une seconde fois, accepté cette fois, et aurait donc éteint le curseur au lieu de l'allumer : plus de curseur en mode bureau non plus.

**Ce qui a été fait.** Les trois touches sont un seul changement d'état et partent ensemble, au moment où le mode change, et non à la prochaine ronde de la veille. Et l'interrupteur d'ici ne se demande plus que dans un sens : on l'allume, on ne l'éteint jamais. Le mode jeu cache ce curseur tout seul et le moteur remet les choses en place au retour ; le demander là-bas ne changeait rien à l'écran et faisait seulement croire à cette fenêtre le contraire de la vérité.

**Et la garde du menu est remontée là où elle sert.** Elle existe pour la veille, qui tourne toute seule pendant qu'une main lit le menu : jeter un de ces interrupteurs donnerait le clavier à l'image. Elle n'a rien à faire dans un changement demandé exprès, qui jette déjà une touche à l'image de toute façon.

## D154. Une sonde a la forme du paquet qu'elle promet (2026-09-06, pendant M6)

**Le relevé.** « La connexion ne marche pas » entre PC-VICTOR et PC-SAV, par le compte. Le tunnel s'ouvre, les premières questions passent, puis plus rien : cinquante-six secondes de noir et « Unreachable ».

**Ce que les deux journaux disent ensemble.** Les deux machines quittent le relais pour une route directe en IPv4 dans la première seconde. Après ça, PC-SAV répond à la question de l'écran et envoie son journal de dix-sept mille caractères ; rien de tout ça n'arrive à PC-VICTOR, qui attend trente secondes. Et pendant ces trente secondes, PC-VICTOR reçoit cinquante-sept paquets, dont cinquante-quatre sont ses propres sondes. La route directe n'a donc jamais manqué une sonde, et n'a rien porté d'autre.

**Le défaut, et il est structurel.** L'aiguilleur change la route sous une connexion sans que la connexion le sache : c'est tout l'intérêt, la session ne se rétablit pas quand la route change. Le prix est que plus rien au-dessus ne mesure la nouvelle route, et que la sonde est la seule chose qui dise qu'elle marche. Or la sonde n'avait pas la forme de ce qui allait la suivre : plus petite que les paquets du tunnel, et sans la marque de congestion que ceux-ci portent. Elle prouvait qu'un petit paquet nu passe. Une route qui laisse passer ça et jette le reste, parce qu'elle rétrécit plus bas que le plancher de QUIC ou parce qu'une boîte du chemin jette les paquets marqués, prenait donc la session et ne lui portait rien, en répondant à toutes les sondes qu'on lui envoyait.

**Ce qui a été fait.** Une sonde et son écho sont maintenant de la taille du plancher de QUIC, qui est la taille de tous les paquets de ce transport, et ils portent la même marque que le trafic, ôtée avec lui quand l'interrupteur d'essai le demande. Le remplissage est à l'intérieur de ce qui est signé, pour que personne sur le chemin ne puisse grossir ni maigrir nos datagrammes. Le reste existait déjà et n'a pas bougé : une route qui cesse de répondre rend la session au relais tout de suite.

**Ce que ça change au fil.** La sonde n'a plus la même forme qu'avant : deux ordinateurs dont l'un est resté sur une version antérieure ne se reconnaîtront plus. Le produit se met à jour des deux côtés à la fois, c'est ainsi qu'il est essayé, et l'empreinte de version est écrite dans chaque fenêtre pour que ça se voie.

## D155. Un code d'appairage cesse d'être proposé dès qu'un autre le remplace (2026-09-06, pendant M6)

**Le relevé.** « Ça marche, mais il a échoué la première fois, et honnêtement ça m'arrive régulièrement ce genre de bug. »

**Ce que le journal de la fenêtre dit en une ligne.** « session non ouverte : appairage refusé : Incorrect PIN ». Ce n'était pas le réseau : le tunnel était ouvert, les questions étaient passées, l'écran d'en face avait répondu. C'est le code d'appairage qui n'a pas correspondu, et la tentative suivante, deux secondes plus tard, a marché du premier coup.

**Le défaut, et pourquoi il est intermittent.** Le moteur hôte ne prend un code que pendant qu'un client en attend un, et il ne dit pas lequel il a pris. Comme les deux bouts démarrent à peu près en même temps et dans un ordre qui n'est garanti par rien, le code est proposé en boucle pendant dix secondes, ce qui couvre l'attente. Mais cette insistance ne s'arrêtait pas quand la tentative était abandonnée : une session ratée laissait son code se proposer tout seul pendant dix secondes, et la tentative suivante, qui commence dans la seconde, se voyait servir l'ancien code. Elle échouait alors sur un code qu'elle n'avait pas choisi. Une fois de temps en temps, sans rien laisser derrière qui le dise. C'est la troisième panne de cette famille sur ces deux machines, après [D62](#d62-fermer-une-session-pendant-quelle-souvre-ne-relance-aucun-appairage-2026-08-27-pendant-m4) et [D78](#d78-un-appairage-abandonné-bloquait-tous-les-suivants-2026-08-27-pendant-m4), et elles ont toutes la même racine : une tentative abandonnée qui laisse quelque chose derrière elle.

**Ce qui a été fait.** Un code remis annule celui d'avant, dans la boucle comme dans le fil qui insiste : seul le dernier code proposé est encore proposé. Et le journal dit maintenant au bout de combien de temps le moteur l'a pris, ce qui sépare « il n'écoutait pas encore » de « il n'a jamais écouté », deux pannes qu'on ne distinguait pas après coup.

**Ce qui reste ouvert, et qui est nommé ici pour ne pas être oublié.** Dans la même trace, les routes changent sans arrêt : la directe manque une sonde, on passe en IPv6, l'IPv6 en manque une, on passe au relais, le relais en manque une, et tout ça pendant que la session, elle, passe très bien. Une sonde fait maintenant la taille d'un vrai paquet ([D154](#d154-une-sonde-a-la-forme-du-paquet-quelle-promet-2026-09-06-pendant-m6)) et se perd donc comme un vrai paquet quand le lien est chargé, alors qu'une seule sonde manquée suffit à changer de route. Rien n'est touché là-dessus avant d'avoir mesuré : le choix de route est la pièce la plus dangereuse du produit, et la corriger sur une intuition serait pire que le défaut.

## D156. Un curseur à l'écran à chaque instant, et jamais zéro (2026-09-06, pendant M6)

**Le relevé.** « Je suis en mode souris bureau et je n'ai plus du tout de curseur sur la session ; il apparaît sur le bouton flottant et dans son menu, mais pas dans l'image. »

**Les deux lignes du journal, à la même seconde.** « curseur dessiné ici refusé : Ctrl+Alt+Maj+C est déjà pris par un autre programme », puis « l'ordinateur distant ne dessine plus son curseur dans l'image ». Le premier interrupteur a été refusé, le second est parti quand même : celui d'ici n'a jamais été allumé et celui d'en face a été éteint. Le bouton flottant, lui, est une fenêtre de ZyrDesk et Windows y dessine le curseur comme partout ailleurs, ce qui est exactement ce que le relevé décrit.

**Pourquoi le refus est légitime.** Les deux interrupteurs vivent dans les moteurs et le seul chemin vers eux est une combinaison de touches injectée dans l'image. Une combinaison qu'un autre programme de cette machine a réservée pour lui est avalée avant d'atteindre le moteur, et rien de cela ne remonte comme une erreur : ZyrDesk la réclame lui-même une fraction de seconde pour savoir si elle est libre, et refuse de taper dans le vide. Ce refus est juste. Ce qui ne l'était pas, c'est ce qui venait après.

**La règle, écrite une fois pour toutes.** Il y a un curseur à l'écran à chaque instant, et jamais zéro. Celui d'en face n'est retiré qu'une fois celui d'ici réellement dessiné, et il est rendu que celui d'ici l'ait été ou non. C'est de l'ordre et rien d'autre, parce que chaque interrupteur part seul et peut être refusé. La règle est isolée dans une fonction que rien n'empêche de relire, et un essai la fige.

**Ce qui reste à faire, et qui est la vraie sortie.** Tant que le curseur local dépend d'une combinaison qu'un autre programme peut voler, il manquera de temps en temps sur une machine ou une autre. Le moteur client suit déjà un fichier pour la forme du curseur ([D151](#d151-la-forme-du-curseur-voyage-à-côté-de-limage-2026-09-05-pendant-m6)) : lui faire montrer ce curseur du seul fait qu'on lui demande de suivre ce fichier retirerait la touche du chemin. Un patch moteur de plus, à faire quand il sera décidé.

## D157. Le curseur des deux bouts cesse de passer par des touches (2026-09-06, pendant M6)

**Le relevé.** « En mode souris bureau je veux que ce soit le curseur local et que le curseur distant soit masqué, c'est tout. Hier ça marchait, donc je ne sais pas. Si il faut patcher les moteurs ce n'est pas un problème, mais je veux que ça marche. »

**Trois pannes, une seule racine.** En une matinée : le curseur d'ici refusé parce qu'un autre programme de la machine tenait `Ctrl+Alt+Maj+C` et avalait la frappe sans que rien ne le dise ([D156](#d156-un-curseur-à-lécran-à-chaque-instant-et-jamais-zéro-2026-09-06-pendant-m6)) ; un trou de dix-neuf secondes sans curseur au passage en mode jeu, la paire de frappes étant partie bien après le changement ([D153](#d153-les-trois-interrupteurs-du-curseur-sont-un-seul-changement-2026-09-06-pendant-m6)) ; et un curseur en retard, donc celui de l'hôte, l'interrupteur d'en face ayant été basculé dans le mauvais sens. Les trois viennent du même endroit : les deux interrupteurs du curseur étaient pilotés par des combinaisons de touches injectées dans l'image. N'importe quel programme peut en réserver une pour lui, et une bascule ne se lit jamais, donc on ne sait pas où elle en est.

**Ce qui a été fait, des deux côtés.** Le curseur d'ici est montré du seul fait qu'on demande au moteur client de suivre le fichier de formes : c'est ce fichier qui existe pour ce curseur, et personne ne peut le voler. Le curseur d'en face devient une valeur qu'on énonce, `draw_the_pointer`, dans la porte que le moteur hôte offre déjà à une session en marche. Énoncée : redemander ce qui est déjà le cas ne demande rien, et une session qui s'ouvre en disant ce qu'elle veut a raison quoi qu'ait laissé la précédente. Plus rien à remettre en état à la fin d'une session, donc plus rien à oublier.

**Deux patchs moteurs, et ils sont dans les clous.** Celui du moteur hôte est très exactement la deuxième des trois portes qu'ouvre la règle des patchs, « exposer un interrupteur » : l'interrupteur existait, seul le chemin vers lui manquait, et la demande est déjà ouverte chez eux. Le plafond de Sunshine passe donc de six à sept. Celui du moteur client s'ajoute dans le mécanisme que P-M11 avait ouvert et ne fait pas bouger son plafond.

**Ce que ça retire, et c'est le vrai gain.** Deux combinaisons de touches disparaissent du produit, avec l'état que cette fenêtre gardait pour deviner où en étaient les interrupteurs d'en face. Il ne reste rien à désynchroniser.

**Et dite dès l'ouverture, pas seulement par la veille.** Deux curseurs pendant les six premières secondes de chaque session : le journal donne la ligne exacte, « curseur d'en face non réglé : aucune session en cours ». La fenêtre ne peut nommer la voie qu'une fois le service convaincu que la session existe, ce qui arrive plusieurs secondes après que l'image est à l'écran ; jusque-là elle n'avait rien à nommer et ne pouvait rien dire. Or l'ouverture, elle, tient la voie en main depuis le début : c'est elle qui l'a demandée. Le curseur d'en face est donc réglé là, dans la même respiration que les enceintes et l'écran, avant même que le lecteur ne démarre. La veille continue derrière, pour les changements de mode.

**Corrigé le jour même : une valeur qu'on énonce se redit.** Le mode jeu s'est retrouvé sans curseur du tout, parce que la fenêtre ne parlait à l'ordinateur d'en face que lorsque sa propre idée changeait. Or elle n'a pas d'idée juste au départ : ce que ce moteur-là a été laissé en train de faire par la session d'avant ne se lit pas d'ici. Une session qui s'ouvrait déjà en mode jeu était d'accord avec sa propre croyance, ne disait rien, et regardait un moteur qui avait cessé de dessiner. C'est très exactement le défaut que la valeur énoncée devait tuer, et la moitié de la correction manquait : elle est maintenant dite à chaque tour de la veille, une fois par seconde, et le journal des deux bouts ne l'écrit que lorsqu'elle change.

## D158. Le mode jeu n'avait jamais marché, et la cause est celle du clavier (2026-09-06, pendant M6)

**Le relevé.** « Toujours pas de curseur en mode jeu. » Puis, une fois la question posée dans le bon sens : sur l'écran de l'ordinateur d'en face, en mode jeu, **son curseur ne bouge pas du tout**, et cliquer d'abord dans l'image ne change rien. Ce n'était donc jamais une histoire de curseur : le curseur ne bougeait pas parce que la souris ne partait pas. « Honnêtement, la souris en mode jeu je ne l'ai pratiquement jamais testée, et je crois que ça date depuis un moment. »

**La cause, lue dans le code des deux bouts.** Un jeu se joue au mouvement et non à l'endroit, donc le moteur client demande à sa bibliothèque d'affichage le mode souris relatif, et elle demande au système le mouvement propre de la souris sur le canal brut que Windows tient pour ça. Sa boucle de messages jette tout paquet de ce canal qui arrive à une fenêtre dont elle croit qu'elle n'a pas le clavier, et ce qu'elle croit se lit à une seule chose : sa fenêtre est-elle celle que le système appelle le premier plan. Or l'image est portée dans notre fenêtre pour toute la session, donc elle est un enfant, et le système donne le premier plan au chef de famille et jamais à un membre. La réponse est non du premier instant à la fin, et rien ne peut la rendre vraie : lui donner le focus n'y change rien, la bibliothèque ne regarde pas le focus. **La totalité des mouvements d'un mode jeu était jetée à l'intérieur de la bibliothèque, avant que rien ne quitte l'ordinateur.**

**C'est exactement le défaut de [D43](#d43-les-touches-du-système-ont-un-seul-propriétaire-et-ce-peut-être-le-moteur-2026-08-24-pendant-m4), un étage plus bas.** Le clavier se décidait au même endroit et pour la même raison, ce qui a coûté P-M10 et [../docs/CLAVIER.md](CLAVIER.md). La souris n'avait jamais été regardée : le mode bureau, lui, passe par les messages ordinaires, qui vont à la fenêtre sous la main quel que soit le premier plan, donc il marchait et masquait entièrement l'autre.

**Ce qui a été fait, en deux moitiés qui ne sont pas au même endroit.** Le mouvement est lu par le moteur, au seul endroit où les messages de sa fenêtre passent avant la bibliothèque, celui que P-M10 avait posé, avec le drapeau que Windows offre pour ce cas précis : l'entrée demandée en nommant la fenêtre, livrée même quand cette fenêtre n'est pas devant. Et seulement ce que la bibliothèque s'apprête à jeter, pour qu'un Moonlight ordinaire ne joue pas au double de la vitesse de la main. C'est P-M14, et le plafond du moteur client passe de onze à douze.

**L'autre moitié ne pouvait pas y être.** Le mode relatif enferme aussi le pointeur de l'ordinateur qui regarde sur un point de l'image, sans quoi, caché et libre, il s'en va derrière la main qui joue : ce qu'il survole prend les clics, et sur un bureau à deux écrans il quitte simplement l'image. La bibliothèque décide ça de la même réponse et ne l'a donc jamais fait non plus. Mais le système ne laisse enfermer le pointeur qu'au programme du premier plan, et ce programme, c'est ZyrDesk. La cage est donc posée par ZyrDesk, redite à chaque tour de la veille parce que c'est une chose partagée de tout le bureau, et rendue dès que la souris cesse d'être celle d'un jeu, que le menu s'ouvre ou que la session s'arrête.

**Corrigé le jour même, sur relevé : deux pointeurs d'une seule main, et un menu inatteignable.** Le mouvement lu est celui de l'appareil et ne doit rien à l'endroit où se trouve le pointeur. En fenêtré, une main descendue sur la barre des tâches de l'ordinateur qui regarde y emmenait son pointeur **et** continuait de conduire celui d'en face. Et le bouton flottant était injoignable : ouvrir son menu essayait de sortir la session du mode jeu en tapant la combinaison du moteur dans l'image, ce qui demande de lui donner le clavier d'abord, refusé quatre fois de suite sur la séance qui l'a montré (« le focus a été refusé à l'image », « pointeur non rendu »). Cette mécanique changeait en plus un mode que personne n'avait demandé à changer. Elle est retirée : le moteur ne lit le mouvement que tant que la fenêtre sous le pointeur est la sienne, donc une main sur le bouton flottant, sur son menu ou sur la barre des tâches ne conduit plus rien, et ouvrir le menu n'a plus qu'à ouvrir la cage. Le mode de la souris reste où il est, et l'entrée qui en change est dans ce menu, comme avant.

**Et les clics, trouvés au relevé suivant.** « En mode jeu je ne peux pas cliquer mais j'ai bien ma souris. » En mode souris relatif la bibliothèque d'affichage ignore volontairement les messages de fenêtre qu'envoie un clic : elle compte les recevoir sur le canal brut, à côté du mouvement, et c'est précisément le canal qu'elle jette pour une fenêtre dont elle croit qu'elle n'a pas le clavier. Personne ne lisait donc les boutons, et le premier correctif n'avait lu que le mouvement. Ils sont lus au même endroit et rendus au moteur sous forme de ses propres événements, pour que l'inversion des boutons et l'attente accordée au premier clic d'un bureau aient encore lieu. Et le pointeur est posé sur le bouton flottant quand son menu s'ouvre en mode jeu : un jeu cache le pointeur au-dessus de l'image et seulement là, donc un pointeur libéré au milieu de l'image devait la traverser sans être vu pour atteindre la seule sortie d'une session.

**Ce que ça dit sur la suite.** L'interrupteur « pointeur tenu dans l'image » que la veille jette au moteur en plein écran est atteint par le même mal et n'a donc jamais rien tenu non plus : il est demandé à un moteur qui ne peut pas répondre. Il n'a pas été touché ici, le mode bureau marchant et n'ayant pas à bouger dans la même fournée, mais il est du ressort de ZyrDesk pour la même raison et par le même moyen.

## D159. Le service oubliait qui le contrôlait, à l'instant même où il le lisait (2026-09-06, pendant M6)

**Le relevé.** En regardant, depuis l'ordinateur qui contrôle, l'écran d'accueil de l'ordinateur contrôlé : cet ordinateur-là apparaît bien dans « Mes ordinateurs », mais rien ne dit que c'est lui, en ce moment, qui tient la main. « Je devrais pouvoir l'éjecter directement depuis la liste des ordinateurs, comme sur Parsec. »

**Ce qui manquait n'était pas un bouton, mais une mémoire.** Le service compte bien les sessions qui entrent (`Gateway::Sessions`, un compteur nu) et sait très précisément qui se connecte, puisque c'est une empreinte de certificat qui l'a fait entrer : mais cette empreinte n'était lue qu'à l'instant de la poignée de main, pour décider d'accepter ou de refuser, et jetée aussitôt après. Rien, nulle part dans le service, ne retenait ensuite qui était derrière ce compteur. Impossible d'y répondre depuis l'écran : ce que l'écran demande, le service ne le savait déjà plus.

**Réglé sur le même principe que l'autre sens.** Le service tient déjà, pour les sessions qu'il ouvre lui-même vers d'autres ordinateurs, un registre partagé qui garde leur identité tant qu'elles durent (`crates/zyrdeskd/src/ways.rs`). Un second registre du même genre, à l'envers, retient maintenant qui se connecte à celui-ci : son empreinte, son adresse, depuis quand, et la connexion elle-même, seulement pour pouvoir la fermer (`crates/zyrdeskd/src/incoming.rs`). Écrit à l'instant même où la connexion est acceptée, là où l'empreinte se lisait déjà et se jetait, et effacé de lui-même quand la session se termine, quelle qu'en soit la raison.

**Éjecter n'est rien de plus que fermer.** Rien n'est demandé à l'ordinateur d'en face, et rien ne pourrait l'être : couper la parole à un canal ne se prévient pas dessus. C'est la porte qui referme sa propre connexion, exactement comme le fait déjà, sans le vouloir, un changement du marquage ECN ou du port fixe, sauf que ceux-là ferment tout ce qui est ouvert, et celui-ci vise un seul ordinateur sans toucher aux autres.

**Sur l'écran, l'inverse de la carte « Session en cours ».** Une vignette dont l'empreinte correspond à un ordinateur connecté porte désormais un mot en permanence, « Vous contrôle actuellement », et un bouton pour couper, sans confirmation demandée : un aller-retour de plus n'aurait protégé personne d'autre qu'un clic déjà volontaire. Ce qui manque encore, et qui n'était pas demandé : un ordinateur qui se connecte sans être déjà connu (par un code d'appairage ou un partage, jamais vu ni sur ce réseau ni sur ce compte) n'a pas de vignette à porter ce mot, et reste donc invisible à cet écran-là comme il l'était avant.

**Rien de nouveau entre les deux ordinateurs.** Tout ceci vit entre cette fenêtre et son propre service, sur la même machine : c'est le dialecte local qui monte de vingt-huit à vingt-neuf, pas celui du tunnel entre les deux ordinateurs. Aucune version ne doit correspondre à l'autre bout d'une session pour que ça marche.

## D160. Une session éjectée attendait le silence du moteur pour s'en apercevoir (2026-09-06, pendant M6)

**Le relevé.** « Quand j'ai fait la croix pour interrompre, ça marche, mais côté client ça fige et ça met du temps avant de réellement sortir, genre il pense que c'est un plantage de l'hôte en me disant que la session s'est arrêtée sur une erreur, alors que non, c'est juste moi qui l'ai kick. » : trouvé en testant, juste après coup, la fonction même que [D159](#d159-le-service-oubliait-qui-le-contrôlait-à-linstant-même-où-il-le-lisait-2026-09-06-pendant-m6) venait d'ajouter.

**Ce que la fermeture volontaire fait, et que l'éjection ne faisait pas.** Fermer par la croix pose d'abord un drapeau local (« c'est voulu »), avant même de parler au réseau, puis arrête elle-même le lecteur si l'ordinateur d'en face ne répond pas à temps. L'attente bloquante sur ce lecteur se débloque alors tout de suite, lit le drapeau, et revient à l'accueil sans un mot d'erreur. L'éjection, elle, ne posait ce drapeau nulle part et n'arrêtait rien : elle ferme seulement la connexion, côté service. Le seul moyen que le lecteur avait de s'en apercevoir restait le sien propre, un canal de contrôle à lui qui ne se déclare muet qu'après trente secondes de silence. Vu d'ici, ça ressemblait donc exactement à une panne.

**Où se lit la disparition, et où elle ne se lisait pas encore.** La veille du bouton flottant demande une fois par seconde au service ce qu'il tient pour vrai, mais une session qui vient de commencer n'y est pas tout de suite : le temps que le service l'inscrive, la fenêtre se fie à ce qu'elle a écrit elle-même en démarrant le lecteur, tant que ce lecteur répond encore. Cette place de secours, faite pour les premières secondes, ne s'efface jamais d'elle-même : une voie disparue du service en cours de route s'y retrouvait donc tout autant qu'une voie qui n'y est pas encore montée, les deux se lisant comme « le lecteur tourne toujours », et la veille ne regardait que ça.

**Corrigé en retenant, une fois, si le service avait fini par la confirmer.** La veille garde maintenant en mémoire si la voie qu'elle suit a, ne serait-ce qu'une fois, été vue par le service. Une voie qui l'a été et qui ne l'est plus, alors que le lecteur croit toujours tourner, ne peut plus vouloir dire autre chose qu'une session terminée d'ailleurs : une éjection, ou l'un des réglages qui ferment déjà tout aujourd'hui (marquage ECN, port fixe, hébergement désactivé). La veille pose alors elle-même le drapeau « c'est voulu » et arrête le lecteur, exactement comme le fait la croix de la fenêtre : le même chemin, pris un instant plus tôt par quelqu'un d'autre. Une voie qui n'a jamais été confirmée ne déclenche rien, ce qui laisse intacte la place de secours des premières secondes ; et un lecteur qui s'arrête tout seul pour une vraie raison locale, la voie restant alors inscrite au service jusqu'au bout, continue de le dire comme avant.

**Le délai passe de trente secondes à une.** Rien de neuf n'a été inventé entre les deux ordinateurs : c'est la même mécanique locale que la fermeture volontaire, prise un instant plus tôt par la veille plutôt que par une main sur la croix.

## D161. Le menu du bouton flottant ne connaissait qu'un seul bord de l'écran (2026-09-06, pendant M6)

**Le relevé.** « Quand on met le fab à gauche de la fenêtre et qu'on l'ouvre, ça l'ouvre hors de l'écran au lieu de s'adapter à droite. »

**Ce qui manquait, lu dans le dessin de la carte.** Le bouton peut être glissé n'importe où sur l'image, mais son menu ne l'a jamais su que pour le sens vertical : au-dessus ou en dessous du bouton selon la place, avec un troisième recours à côté quand ni l'un ni l'autre ne tient. Horizontalement, la carte, son panneau de réglages et jusqu'à la fenêtre elle-même se collaient toujours au même bord, le droit : celui du bouton d'où ils partent d'habitude, posé une fois pour toutes dans le code plutôt que décidé. Un bouton assez proche du bord gauche de l'image envoyait donc la carte hors de l'écran, aussi loin que ce bord était proche.

**Corrigé du même geste que le sens vertical, en plus de lui plutôt qu'à sa place.** Une seconde question, indépendante de la première : la fenêtre a-t-elle la place de partir de son bord droit comme d'habitude, ou lui faut-il partir de son bord gauche à la place ? Décidée par le bouton, au même instant et pour la même raison que le sens vertical, et redécidée à chaque tour de la veille et à chaque pas d'un geste qui le déplace : le menu suit donc la question sans qu'il faille jamais le refermer pour la lui reposer.

**Trois choses en dépendaient, et pas seulement la carte.** Son panneau de réglages, qui s'ouvre maintenant du côté où la carte n'est pas partie plutôt que toujours à sa gauche, sans quoi il se serait retrouvé coincé entre le bouton et une carte déjà collée à l'écran. Le chevron d'une ligne qui ouvre un panneau, qui pointe désormais vers l'endroit où ce panneau ouvre réellement plutôt que toujours vers la gauche. Et le réancrage de la fenêtre quand son contenu change de hauteur, qui gardait jusque-là son bord droit immobile quel que soit le bord d'où elle était réellement partie.

## D162. Le menu qui change de bord se dessinait pour l'ancien, un instant (2026-09-07, pendant M6)

**Le relevé.** « Quand il commence à s'inverser de sens, il clignote, genre il se téléporte et revient en un flash. » Et, au passage : « fais en sorte que quand on le passe à gauche de l'écran que le logo du fab s'oriente vers la droite, comme en vue miroir. »

**Le clignotement, lu à côté d'un mal déjà guéri ailleurs.** La fenêtre du menu se déplace depuis le fil qui suit la main, cent fois par seconde sous un geste, sans jamais attendre le fil qui la dessine : lui demander ça à chaque pas coûterait le retard même que ce détour évite. Ce qu'elle oubliait de faire, en changeant de bord, c'est de redemander à ce fil-là de redessiner sa toile : la fenêtre sautait tout de suite à sa nouvelle place, avec l'image de l'ancienne encore collée dessus, le temps qu'un dessin arrive d'ailleurs pour la corriger. Le logo du bouton connaît déjà ce mal et le traite depuis toujours pour son propre sens vertical : il redemande un dessin au fil qui possède sa fenêtre, mais seulement quand ce sens change, et jamais à chaque pas. Le menu ne le faisait pour aucun des deux bords, vertical ou horizontal, et c'est le second qui se voit : une carte entière glissant de tout son travers plutôt que d'une marge.

**Corrigé du même geste pour les deux bords.** La pose de la fenêtre compare maintenant ce qu'elle vient de décider à ce qu'elle tenait avant, pour le sens vertical et pour celui-ci ; et un changement de l'un ou de l'autre redemande un dessin, porté au fil qui le doit.

**Et le logo, qui ne disait jamais de quel côté il regardait.** Sa propre fenêtre suit déjà le sens vertical du menu par le coin qu'elle garde, mais son dessin restait toujours le même dessin, où que le menu s'ouvre. Il porte maintenant le même bord que la carte : retourné de gauche à droite quand elle part de la gauche, à l'endroit sinon, dessiné par la même marque qu'ailleurs dans le produit à qui il suffit de le lui demander.

## D163. Le tunnel tient, mais son tout premier mot au moteur ne disait jamais s'il était entendu (2026-09-07, pendant M6)

**Le relevé.** Les deux journaux d'une même session ratée, envoyés ensemble pour la première fois : côté client, « connexion impossible : timed out » après une trentaine de secondes ; côté hôte, le même silence. Entre les deux, pourtant, le tunnel s'était ouvert, avait choisi sa route, et avait déjà fait passer plusieurs réglages avec succès : rétablir un écran figé, faire rejouer les enceintes, dire au bureau distant de garder son propre écran, et même répondre à une question sur la forme du curseur sept secondes après l'ouverture.

**Ce que ça écarte, avec certitude cette fois.** Le tunnel lui-même n'est pas en cause : l'authentification des deux ordinateurs tient, ses échanges de contrôle marchent, et le changement de route qu'on voit dans le journal ne le perturbe en rien, c'est un mécanisme conçu exprès pour rester invisible à l'étage du transport, qui présente toujours à quinn la même adresse stable quelle que soit la vraie route choisie derrière. Un chiffre qui semblait énorme dans le journal (« 375 000 000 octets en attente ») n'en est pas un non plus : c'est un plafond calculé d'avance sur le débit demandé, identique dès la première milliseconde d'une session, pas une mesure de ce qui s'est réellement passé.

**Ce qui reste, précisément.** Un seul échange ne passe jamais : la toute première question du lecteur au moteur distant (« quel jeu peux-tu me proposer », en langage GameStream), qui voyage sur le même tunnel et par le même mécanisme que les réglages qui, eux, réussissent. Ni le tunnel ni le journal ne disaient jusqu'ici où, entre les deux ordinateurs, ce mot précis se perdait.

**Corrigé, mais seulement d'un journal qui manquait.** Chaque question de ce genre dit maintenant d'elle-même ce qu'elle traverse : qu'elle est reçue, vers quel port local elle cherche à joindre le moteur, si ce moteur répond ou refuse, et comment le passage s'est terminé. Ce n'est pas un correctif : personne ne sait encore ce qu'il faudrait corriger. C'est ce qui manquait pour le savoir la prochaine fois que ça arrive.

## D164. Le menu collé à gauche tombait un peu plus loin que son bouton (2026-09-07, pendant M6)

**Le relevé.** « Quand je le colle à gauche de l'écran, la modale du menu du fab ne se colle pas à l'écran à gauche, alors que si je le mets collé à droite ça fonctionne. »

**Un debord compté une fois de trop.** La fenêtre du menu est plus grande que la carte qu'elle montre, de l'ombre qui déborde tout autour, et le coin que Windows reçoit pour la poser porte pour cette raison un debord de plus qu'un calcul nu n'en donnerait, connu depuis toujours pour le bord droit. [D161](#d161-le-menu-du-bouton-flottant-ne-connaissait-quun-seul-bord-de-lécran-2026-09-06-pendant-m6) a repris ce même debord tel quel pour le nouveau bord gauche, sans voir qu'il s'ajoutait alors à un second : celui que la carte porte elle-même du côté où elle est collée à sa propre fenêtre, quand elle part de la gauche plutôt que de la droite. Les deux ne se répondaient pas, et la carte tombait deux fois cette marge plus loin que le bouton au lieu de zéro fois, ce qui, à l'œil, ressemble à un menu qui refuse de se coller à l'écran comme le fait déjà le bouton.

**Corrigé en retirant ce second debord là où il ne l'était pas.** Rien ne change au bord droit, qui n'a jamais porté ce problème.

## D165. L'aiguilleur choisissait une route sans jamais savoir si elle portait quoi que ce soit (2026-09-07, pendant M6)

**Le relevé.** Trois connexions envoyées coup sur coup, journaux des deux ordinateurs à chaque fois. Le premier montre une route élue qui a répondu à ses propres sondes sans faillir une seule fois pendant toute la durée de la session, une trentaine de secondes, avant que la voie ne se ferme d'elle-même : « way 1 closed, 0 packets into the tunnel, 0 of them onto the wire ». Le deuxième montre l'autre issue de la même route qui ne répond qu'à ses sondes : le client abandonne au bout de quinze secondes (« no way to PC-SAV : PC-SAV n'a répondu ni en direct ni par le relais en 15 secondes »), et l'hôte voit sa connexion rompue « aborted by peer : the application or application protocol caused the connection to be closed during the handshake », le mot que laisse une poignée de main qui n'a jamais pu se terminer. Le troisième finissait par réussir, mais seulement après un nouvel essai bien plus lent que d'habitude : « ça me le fait souvent aussi quand je réessaye, et ça a fini par se connecter. » C'est ce troisième journal, où le mot ajouté par [D163](#d163-le-tunnel-tient-mais-son-tout-premier-mot-au-moteur-ne-disait-jamais-sil-était-entendu-2026-09-07-pendant-m6) apparaît enfin en abondance, qui a montré où regarder : la session avait fini par passer, longtemps après avoir choisi une première route.

**Ce qu'une sonde prouve, et ce qu'elle ne prouve pas.** L'aiguilleur qui choisit la route entre deux ordinateurs (`crates/zyr-transport/src/junction.rs`) le fait en s'envoyant à lui-même, chaque seconde, un petit signal de test, et en retenant celles de ses routes qui répondent. C'est tout ce qu'il regarde : jamais si la vraie conversation, la session elle-même, progresse réellement sur la route choisie. Une route peut donc répondre parfaitement à ces sondes tout en bloquant, plus loin sur le trajet, le passage de la session elle-même : rien ne le voyait, et rien ne s'en dégageait jamais tout seul, la route continuant de répondre aux sondes indéfiniment. Et dans l'autre sens, une route qui vient tout juste de faire ses preuves avec la session pouvait perdre sa place au profit d'une autre route, jamais essayée, pour la seule raison qu'elle répondait un rien plus vite à une sonde.

**Ce que ça explique.** Les trois relevés à la fois : une route qui semble bonne et qui, pourtant, ne mène nulle part, sans que rien ne le remarque ; le premier échange réel qui reste bloqué dessus sans limite de temps propre, puisqu'il attend une route que rien ne vient jamais corriger ; et la lenteur du second essai, la session ayant fini par réussir seulement une fois qu'une autre route, par hasard, a fini par être retenue à la place.

**Corrigé en donnant à l'élection une mémoire de ce qui a vraiment servi.** Chaque route retient maintenant si du vrai trafic, pas une sonde, l'a traversée au moins une fois : la preuve qu'une sonde seule ne pouvait jamais apporter. Une route en service depuis vingt secondes qui n'a toujours rien porté de réel perd le bénéfice du doute que sa sonde lui donnait, et cède la place à la meilleure des autres routes qui répondent, plutôt que d'être gardée indéfiniment sur la seule foi d'un écho (ce délai valait quatre secondes à l'écriture de cette décision ; voir [D166](#d166-le-délai-de-la-preuve-coupait-des-connexions-qui-auraient-fini-par-réussir-2026-09-07-pendant-m6), qui l'a corrigé le jour même). À l'inverse, une route que du trafic réel a déjà traversée n'est plus délogée par une inconnue de la même sorte tant que celle-ci n'a rien prouvé à son tour, quelle que soit sa mesure : la preuve l'emporte sur une sonde plus rapide. Rien de tout cela ne touche à la règle déjà en place entre le direct et le relais, le second cédant toujours la place au premier dès qu'il répond, preuve ou non : cette règle-là ne s'appuyait déjà sur aucune marge.

## D166. Le délai de la preuve coupait des connexions qui auraient fini par réussir (2026-09-07, pendant M6)

**Le relevé, le jour même de D165.** « Bon ben là je peux même plus me connecter. » Le journal montre une carte dont la route élue change presque toutes les quatre secondes, indéfiniment, sans qu'aucune ne porte jamais rien de réel, jusqu'à l'abandon au bout de quinze secondes : exactement le délai que [D165](#d165-laiguilleur-choisissait-une-route-sans-jamais-savoir-si-elle-portait-quoi-que-ce-soit-2026-09-07-pendant-m6) venait de poser.

**Le mal que le remède portait en lui.** Quatre secondes suffisent à repérer une route qui répond aux sondes sans jamais rien porter, mais une connexion qui s'ouvre pour la première fois n'a pas encore prouvé quoi que ce soit non plus, pour la raison la plus ordinaire : sa poignée de main n'a pas fini. Le mécanisme ne distinguait pas les deux cas et traitait la seconde comme la première : une route à peine élue, à qui la poignée de main demandait encore quelques secondes, se voyait retirée pour une autre qui n'avait rien mesuré, laquelle repartait de zéro et se faisait retirer à son tour avant d'avoir eu sa chance. Une connexion qui aurait fini par réussir, un peu lentement, n'avait plus la moindre chance d'y arriver.

**Corrigé en ne coupant jamais la course qu'une connexion mène déjà toute seule.** Ouvrir une session tente ses routes pendant quinze secondes avant d'abandonner, ailleurs dans ce produit : un délai plus court que cette patience-là entre nécessairement en collision avec elle, une fois sur une route à peine élue. Porté à vingt secondes, le mécanisme ne peut plus se déclencher avant que cette course ait de toute façon fini, gagnée ou perdue ; il ne reste actif que là où D165 en avait besoin, une session déjà ouverte depuis longtemps et dont la route en service ne porte plus rien.

## D167. Une seule sonde perdue suffisait à faire changer de route (2026-09-07, pendant M6)

**Le relevé.** Dans le journal de [D166](#d166-le-délai-de-la-preuve-coupait-des-connexions-qui-auraient-fini-par-réussir-2026-09-07-pendant-m6), la première tentative de connexion échouait encore, sans que ce soit cette fois le nouveau délai en cause : chaque bascule de route y suivait une ligne « did not answer a probe » ou « stopped answering and is given up », des mécanismes bien plus anciens que la session en cours. « Oui mais peu importe qu'elle date d'avant, faut régler le problème. »

**Une règle qui ne se répondait pas à elle-même.** Ce fichier tient depuis toujours qu'une route qui rate une sonde n'est pas une route morte : il en faut trois d'affilée, une constante nommée en toutes lettres (`MISSES_TO_DIE`), avant qu'une route ne soit abandonnée. Mais la marge qui garde la route en service face à une autre, un peu plus rapide ou pas encore prouvée, ne demandait pas ce même compte : elle exigeait zéro sonde ratée, pas moins de trois. La première sonde perdue, même sur la route la plus rapide et déjà éprouvée, lui faisait donc perdre sa place aussitôt, avant même que la règle des trois n'ait eu son mot à dire. Sur un lien qui perd un paquet de temps en temps, ce qui décrit un réseau ordinaire bien plus qu'un réseau en panne, la session changeait alors de route à chaque perte.

**Corrigé en alignant la marge sur la règle qu'elle était censée suivre.** La route en service garde sa marge (hystérésis ou preuve) tant qu'elle n'a pas atteint les trois sondes ratées qui la feraient de toute façon abandonner ailleurs dans ce fichier, et non plus dès la première.

## D168. La preuve d'une route ne survivait pas à sa propre disparition (2026-09-07, pendant M6)

**Le relevé.** « Et aller retour la session qui crash. » Une session ouverte depuis plus de quatre minutes, du vrai trafic qui passait sans souci, puis une vraie coupure d'internet de six secondes du côté du client (« this computer no longer reaches 8.8.8.8:53 »), suivie d'un rétablissement confirmé une poignée de secondes plus tard. Le lecteur vidéo montre les signes classiques d'une reprise après un trou de réseau, une resynchronisation d'image en cours. Puis, 20093 ms pile après la route revenue, l'aiguilleur en change encore une fois pour une route jamais essayée, et la session s'écroule pour de bon une dizaine de secondes plus tard.

**Ce que 20093 ms voulait dire.** Le nombre est celui de `PROVEN_WITHIN` à la seconde près : le mécanisme de [D165](#d165-laiguilleur-choisissait-une-route-sans-jamais-savoir-si-elle-portait-quoi-que-ce-soit-2026-09-07-pendant-m6) a bien fait ce qu'il devait faire, seulement il ne devait pas le faire ici. La route qui a fini par disparaître avait pourtant transporté du vrai trafic pendant plus de quatre minutes ; mais la coupure lui a valu trois sondes ratées d'affilée, et une route qu'on abandonne perd tout ce qu'elle avait prouvé avec elle. Celle qui a répondu à la même adresse quelques instants plus tard, une fois internet revenu, est une route toute neuve pour ce fichier, avec une preuve remise à zéro. Vingt secondes sans que cette route neuve n'ait encore rien porté de réel, alors que la session peinait justement à reprendre pied après la coupure, et le mécanisme l'a sanctionnée comme s'il s'agissait d'une route qui n'avait jamais rien prouvé depuis le début.

**Ce que la preuve doit retenir, et ce qu'elle ne doit pas oublier.** Une route qui disparaît et revient à la même adresse n'a plus rien à voir, pour ce fichier, avec celle d'avant ; mais les deux ordinateurs, eux, avaient déjà montré qu'ils savent se parler, et cela ne s'efface pas avec une route. Ce que `PROVEN_WITHIN` devait repérer n'a jamais été « cette route précise n'a rien prouvé depuis vingt secondes », mais « ces deux ordinateurs n'ont jamais rien prouvé du tout » : la carte tient maintenant cette mémoire-là séparément, et le mécanisme ne s'applique plus qu'à une carte qui n'a jamais, de toute sa vie, laissé passer le moindre octet réel.

**Ce que ça ne change pas.** Les autres mécanismes, bien plus anciens, restent seuls responsables d'abandonner une route qui rate trois sondes d'affilée ou de préférer une route déjà prouvée à une inconnue : rien de tout cela n'a changé. Une session qui n'a jamais réussi à faire passer le moindre octet réel, comme celle qui a motivé D165, reste repérée exactement pareil.

## D169. Une poignée de main qui traîne bloquait la porte à tout le monde (2026-09-07, pendant M6)

**Le relevé.** « Et bah maintenant je n'ai carrément plus accès. » Après le crash de [D168](#d168-la-preuve-dune-route-ne-survivait-pas-à-sa-propre-disparition-2026-09-07-pendant-m6), chaque nouvelle tentative de connexion échouait au bout de quinze secondes, alors que la route elle-même se réglait en moins d'une seconde à chaque fois : le souci n'était donc plus dans l'aiguilleur. Le journal de PC-SAV, demandé à distance pendant que la session complète refusait toujours de s'ouvrir, a montré la vraie cause : « connection refused: connexion impossible : [...]:47000 : timed out », plusieurs fois de suite, sur des tentatives pourtant toutes neuves.

**Une porte qui n'écoutait plus qu'un coup à la fois.** La boucle qui accueille les ordinateurs qui se présentent (`crates/zyrdeskd/src/gateway.rs`) attendait la poignée de main en entier avant de revenir écouter le prochain coup à la porte, alors que le code du transport a été écrit exprès pour permettre le contraire (`accept_knock`, dans `crates/zyr-transport/src/endpoint.rs`, dont le commentaire dit déjà : « a knock that goes quiet halfway through would otherwise hold up every other for as long as a connection takes to give up »). Une poignée de main qui traîne, pour n'importe quelle raison, tenait donc la porte fermée à toute autre tentative pendant tout ce temps-là, jusqu'à trente secondes ; répétée, elle a tenu PC-SAV injoignable un quart d'heure durant.

**Corrigé en séparant le coup à la porte de la poignée de main qui suit.** La boucle ne retient plus que le premier, instantané par nature ; la seconde, qui peut traîner, se déroule maintenant à part, sans jamais empêcher le coup suivant d'être entendu tout de suite. Une session qui se comptait déjà seulement une fois la connexion établie (`Counted::one`) continue de ne se compter qu'à ce moment-là.

**Ce que ça n'explique pas encore.** Une seconde piste, distincte, a été creusée en même temps : une session déjà ouverte peut rester silencieuse vingt-cinq à trente secondes après une coupure réseau de quelques secondes seulement, alors que la route elle-même s'est déjà rétablie. Elle tient à quinn lui-même : une rafale de pertes pendant la coupure fait grimper son délai de nouvel essai de façon exponentielle, et rien ne le raccourcit quand la route redevient bonne, puisque le changement de route est justement invisible pour lui par construction. Comprise, non corrigée : c'est un changement plus profond, qui reste à décider séparément.

## D170. Une route redevenue bonne ne suffisait pas à réveiller la connexion (2026-09-07, pendant M6)

**Le relevé.** Dans le journal du client, une carte reste sur une seule route élue pendant toute une coupure : « nothing has come from the far computer for several seconds » à 19:47:48, puis deux silences du socket lui-même, chacun repris une seconde ou quelques secondes plus tard (« not one packet has been given to the socket for 1000 ms » suivi de « the socket is being given packets again », à 19:47:49 puis de nouveau à 19:48:05), sans qu'aucune bascule de route n'ait lieu entre les deux : la route élue à 19:47:48 est toujours la même vingt-quatre secondes plus tard. La session s'écroule pourtant : « way 1 towards PC-SAV: the tunnel stopped, connexion impossible : timed out » à 19:48:12, trente secondes tout rond après le dernier paquet réel reçu, la limite d'inactivité de ce transport.

**Ce que ça isole.** La route elle-même allait bien : ses propres sondes recommençaient à être entendues dès 19:47:49, longtemps avant la fin. Ce n'est donc ni [D165](#d165-laiguilleur-choisissait-une-route-sans-jamais-savoir-si-elle-portait-quoi-que-ce-soit-2026-09-07-pendant-m6) ni [D168](#d168-la-preuve-dune-route-ne-survivait-pas-à-sa-propre-disparition-2026-09-07-pendant-m6) : la route en service n'a cette fois jamais été ni punie ni changée. C'est exactement la piste que [D169](#d169-une-poignée-de-main-qui-traîne-bloquait-la-porte-à-tout-le-monde-2026-09-07-pendant-m6) laissait ouverte : la connexion elle-même, au-dessus de la route, n'avait aucune raison de retenter quoi que ce soit avant la fin de son propre délai.

**Ce que quinn fait tout seul, et pourquoi ça ne suffisait pas ici.** Un paquet envoyé et resté sans accusé de réception fait grandir, à chaque nouvelle perte, le délai avant le prochain essai : un aller-retour, puis deux, puis quatre, et ainsi de suite. Ce délai n'a aucune raison de se raccourcir quand la route redevient bonne, puisque le changement de route est invisible pour quinn par construction, exactement comme [D169](#d169-une-poignée-de-main-qui-traîne-bloquait-la-porte-à-tout-le-monde-2026-09-07-pendant-m6) le disait déjà. Le tenir jusqu'au bout finit par réussir sur une coupure assez courte ; sur celle-ci, il n'en a pas eu le temps.

**Corrigé en donnant à la connexion un signal qu'elle n'avait aucun autre moyen d'obtenir.** L'aiguilleur sait, lui, quand sa route élue répond de nouveau après un silence : c'est justement ce que ses propres sondes, indépendantes de la connexion, viennent de vérifier. Dès que ça arrive, la connexion reçoit un petit paquet qui ne demande rien et n'attend rien, envoyé pour la seule raison de forcer un accusé de réception : c'est cet accusé, une fois reçu, qui remet le délai de quinn à zéro sans attendre qu'il y arrive tout seul. Le signal est pris une fois et effacé aussitôt, pour ne pas répéter un retour déjà signalé ; il ne se déclenche que pour la route qui porte vraiment la session, jamais pour une autre qui flanche en arrière-plan sans rien y changer.

**Ce que ça ne change pas.** Ni l'élection elle-même ni la limite d'inactivité de trente secondes n'ont bougé : cette dernière reste le filet de sécurité pour une coupure trop longue pour que quoi que ce soit la rattrape à temps.

## D171. Une première tentative qui échoue laissait la personne recliquer elle-même (2026-09-08, pendant M6)

**Le relevé.** Plusieurs tentatives de connexion vers le même ordinateur, le même soir, échouant chacune de la même façon : le journal montre des trous de silence sur la prise réseau d'un peu plus d'une seconde, revenant sans arrêt pendant les quinze secondes de patience, sur toutes les routes essayées à la fois, direct comme relais. « Bon ben encore des problèmes pour me connecter... et à chaque fois que ça merde c'est après avoir fait la maj. » Un test de ping indépendant, lancé en parallèle d'une tentative qui échouait, n'a montré aucune perte ni aucun délai : la connexion à internet elle-même n'était pas en cause. Et un motif s'est répété toute la soirée, sans exception : une deuxième tentative, juste après une première qui a échoué, réussissait presque toujours du premier coup. « C'est quasiment tout le temps comme ça, la première foire et la deuxième en général fonctionne. »

**Ce que ça isole, et ce que ça n'explique pas.** Le ping resté propre pendant un échec écarte une connexion internet générale en cause ; que toutes les routes se taisent en même temps, direct et relais confondus, pointe plutôt vers quelque chose de propre à cet ordinateur-là au moment de l'essai plutôt que vers le chemin entre les deux. Rien de tout cela n'a pu être confirmé : ni la gestion d'énergie de la carte réseau, ni le pare-feu, ni l'antivirus, désactivés l'un après l'autre sans effet. Le silence dure juste assez longtemps, et revient juste assez souvent, pour user les quinze secondes de patience d'une tentative sans jamais les user deux fois de suite. La vraie cause de ce silence répété reste ouverte.

**Corrigé en ne laissant plus la personne recliquer elle-même.** Une tentative qui échoue en relance maintenant une seconde, tout de suite, avant de dire que ça n'a pas marché : une nouvelle réunion demandée au serveur s'il en fallait une, une nouvelle route sondée depuis rien. Ça ne répare pas ce qui cause le premier échec, seulement le fait de devoir s'y reprendre à la main pour obtenir ce que la deuxième tentative aurait de toute façon donné. Une machine réellement injoignable attend maintenant deux fois quinze secondes avant de le dire, plutôt qu'une seule : le prix pour ne plus jamais avoir à reprendre soi-même une tentative qui aurait fini par marcher.

## D172. Ce qu'un ordinateur distant atteint coûtait une marche jusqu'à lui (2026-09-08, pendant M6)

**Le relevé.** Diagnostiquer les coupures de ce soir a mené jusqu'à `reach.log`, un fichier déjà tenu par chaque ordinateur, à part du journal, qui mesure une fois par seconde si celui-ci atteint encore l'Internet. Comparer les deux relevés, celui de PC-SAV et celui de PC-VICTOR, pour la même minute, demandait jusque-là de marcher jusqu'à l'ordinateur distant pour aller chercher le sien. « Fais en sorte que je puisse aussi le récupérer facilement du PC distant, pour le mettre au même endroit sur le PC local, pour me faciliter les copier-coller. »

**Corrigé en demandant ce relevé par le même chemin que le journal.** Le dialecte du tunnel (version 18) sait désormais demander à un ordinateur ce qu'il a mesuré de son propre accès à Internet, séparément du journal : replié dedans, il noierait la page qu'on relit d'un trait sous une mesure par seconde, ce que le journal évite déjà exprès pour ce même fichier. La question voyage sur la connexion déjà ouverte pour demander le journal, et non sur une nouvelle tentative : sur un réseau qui n'atterrit pas toujours, mieux vaut poser deux questions à un ordinateur déjà joint qu'ouvrir une deuxième fois la voie jusqu'à lui. Ce qui revient s'écrit dans `data\logs\reach-distant.log`, à côté du relevé de cet ordinateur-ci, sans rien demander de plus que ce que demander le journal demandait déjà.

**Ce que ça ne change pas.** La récupération du relevé distant est du mieux possible : un ordinateur qui ne répond qu'au journal, pour une raison ou une autre, rend quand même son journal, et le relevé manque simplement à l'écrit.

## D173. Une carte qui avait fait ses preuves ne les reperdait plus jamais (2026-09-08, pendant M6)

**Le relevé.** `reach.log` et son pendant distant, tout juste livrés par D172, ont montré une session de dix-neuf minutes s'écrouler pour une coupure de six secondes, côté PC-VICTOR seulement (« said nothing in 1000 ms » de 17:49:25 à 17:49:31, PC-SAV n'ayant rien vu). Le journal du service raconte la suite : la route élue depuis dix-neuf minutes est donnée pour morte, celle du relais prend sa place un instant, puis une troisième, à une adresse jamais essayée, s'installe à 17:49:35 et y reste, répondant à chaque sonde. Mais plus une seule image n'y passe : le journal du lecteur montre la dernière avant la coupure, puis rien, jusqu'à ce que son canal de contrôle (ENet, dans le moteur) déclare forfait à 17:50:00, trente secondes tout rond après le dernier octet réel, entraînant tout le reste avec lui, y compris PC-SAV trente secondes plus tard à son tour.

**Ce que ça isole.** Ni le tunnel ni les deux moteurs n'étaient en cause : la patience unique du produit ([D138](#d138-la-patience-dune-session-est-un-seul-nombre-et-les-moteurs-ne-décident-plus-seuls-2026-09-04-pendant-m6)) tenait ses trente secondes des deux côtés, exactement comme prévu, et le réveil de connexion ([D170](#d170-une-route-redevenue-bonne-ne-suffisait-pas-à-réveiller-la-connexion-2026-09-07-pendant-m6)) est bien parti. Le mal était plus haut : la troisième route, celle restée en service jusqu'au bout, n'a jamais rien porté de réel, et rien dans l'aiguilleur n'avait plus le droit de le remarquer.

**Ce que [D168](#d168-la-preuve-dune-route-ne-survivait-pas-à-sa-propre-disparition-2026-09-07-pendant-m6) avait rendu permanent.** Ce fichier retient depuis D168 si une carte a, une fois dans sa vie, laissé passer du vrai trafic (`ever_proven`), pour ne plus jamais reprendre une route à une carte qui a déjà fait ses preuves, quel que soit le temps qu'elle a passé à ne rien porter depuis. C'était juste le soir où D168 a été écrite : la carte venait de prouver du trafic quatre minutes plus tôt. Ce soir, la carte avait fait ses preuves dix-neuf minutes avant une coupure qui, elle, a duré bien plus que les six secondes de la panne elle-même : plus rien de réel n'est jamais revenu, pour une raison que ce fichier ne connaît pas, et l'exemption écrite pour protéger une reprise de quelques secondes a protégé une route morte pendant une demi-heure.

**Corrigé en bornant la grâce plutôt qu'en l'accordant pour toujours.** La carte retient maintenant depuis quand du vrai trafic l'a traversée pour la dernière fois (`proven_since`), et non plus seulement si ça lui est arrivé. Une carte encore dans `PROVEN_WITHIN` de sa dernière preuve reste protégée exactement comme avant, ce qui couvre la coupure de quelques secondes que D168 avait en tête sans y toucher. Passé ce délai, elle est jugée comme n'importe quelle carte qui n'aurait jamais rien prouvé : sa route en service doit avoir, elle aussi, laissé passer du vrai trafic depuis qu'elle est élue, ou céder la place à la meilleure des autres qui répondent. Les deux tests de D168 sont repris avec un vrai écart de quelques secondes entre la preuve et la coupure plutôt que des instants confondus, et un test ajouté rejoue exactement ce soir : une carte prouvée depuis longtemps, une route qui prend la suite sans jamais rien porter, la levée de l'exemption une fois `PROVEN_WITHIN` passé depuis la dernière preuve réelle.

**Ce que ça ne change pas.** Rien de plus court que `PROVEN_WITHIN` ne change de sens : une carte jamais prouvée continue de juger sa route dans le même délai qu'avant, et une route qui a fait ses preuves une fois garde son abri tant qu'elle reste élue, peu importe le temps passé. Ni l'élection ordinaire ni la limite d'inactivité de trente secondes n'ont bougé non plus : cette dernière reste le filet de sécurité pour une coupure trop longue pour que ce mécanisme, ou tout autre, la rattrape à temps.

## D174. Une session qui tombe ne coûte plus la session (2026-09-09, pendant M6)

**Le relevé.** « La session a fait que de se couper aujourd'hui, c'était super chiant. Et dans les mêmes conditions je n'ai pas d'emmerdes avec Parsec, donc faut faire quelque chose, parce que ZyrDesk est franchement incroyable, mais si au final il est inutilisable ça sert à rien. » Les deux relevés de la journée disent le décor sans ambiguïté : PC-SAV perd Internet huit fois entre 13:09 et 16:50, cinq à dix secondes à chaque fois, soit une coupure toutes les vingt-cinq minutes environ ; PC-VICTOR, en face, pas une seule.

**Ce que huit correctifs en quatre jours n'ont pas réglé.** [D165](#d165-laiguilleur-choisissait-une-route-sans-jamais-savoir-si-elle-portait-quoi-que-ce-soit-2026-09-07-pendant-m6) à [D173](#d173-une-carte-qui-avait-fait-ses-preuves-ne-les-reperdait-plus-jamais-2026-09-08-pendant-m6) visent tous la même chose : rendre imperdables les trente secondes de patience que [D138](#d138-la-patience-dune-session-est-un-seul-nombre-et-les-moteurs-ne-décident-plus-seuls-2026-09-04-pendant-m6) donne à une session. Chacun a corrigé un vrai défaut et chacun a rendu ces trente secondes un peu plus solides. Mais c'est une course qui ne se gagne pas : il suffit d'une coupure un peu trop longue, ou d'un enchaînement qu'on n'a pas prévu, et tout est perdu d'un coup. Le produit jouait la session entière sur un seul jet de dés, toutes les vingt-cinq minutes.

**Ce que fait le produit auquel on nous compare.** Parsec ne traverse pas mieux les coupures : il ne les paie pas. Il affiche « reconnexion », refait le lien tout seul, et rend l'écran quelques secondes plus tard. La différence n'est pas dans la solidité du transport, elle est dans ce que coûte un échec.

**Corrigé en reprenant l'image au lieu de rendre la main.** Une session qui s'arrête sans que personne l'ait demandé ne renvoie plus à l'accueil : la fenêtre reste, l'écran d'ouverture revient avec « Connexion perdue, reprise en cours… », et tout le chemin est refait tout seul, comme la personne le refaisait à la main toute la soirée. Une nouvelle réunion au serveur s'il en faut une, des routes sondées depuis rien, un moteur relancé, l'image reposée dans la même fenêtre. Le fil qui conduit la session sait déjà rouvrir l'image sans finir la session, c'est ce que fait un réglage qu'un moteur distant ne peut pas prendre où il est : la reprise emprunte exactement ce chemin-là.

**Ce qui la borne, et pourquoi deux comptes.** Cinq reprises d'affilée, une session qui a tenu une minute remettant le compte à zéro : une session qui retombe aussitôt cinq fois n'est pas un réseau qui hoquette, c'est un réseau qui ne la porte pas en ce moment, et le dire vaut mieux qu'un écran qui ne se pose jamais. Les reprises qui n'arrivent même pas à ouvrir sont comptées à part et seulement deux, parce qu'elles coûtent une demi-minute chacune, le service demandant déjà deux fois de lui-même ([D171](#d171-une-première-tentative-qui-échoue-laissait-la-personne-recliquer-elle-même-2026-09-08-pendant-m6)) : un ordinateur éteint est ainsi annoncé au bout d'une minute et non de trois. Trois secondes d'attente avant chaque essai, parce que l'ordinateur d'en face a son propre ménage à faire quand son client disparaît, et qu'il ne l'apprend parfois qu'une demi-minute plus tard, par sa propre patience.

**Ce qui n'est pas repris.** Une session que l'ordinateur d'en face raccroche proprement, une éjection, un réglage qui ferme les sessions : ce sont des décisions, pas des accidents, et la veille du bouton flottant les traite déjà comme volontaires ([D160](#d160-une-session-éjectée-attendait-le-silence-du-moteur-pour-sen-apercevoir-2026-09-06-pendant-m6)). Une première tentative qui échoue non plus : c'est le clic de la personne, elle regarde, et la réponse lui appartient. Et la croix de la fenêtre pendant une reprise arrête tout à l'instant, sans rien changer au code qui l'écoute déjà.

**Ce que ça ne change pas.** Ni la patience de trente secondes, ni l'élection des routes, ni rien de ce que D165 à D173 ont corrigé : tout cela reste ce qui évite d'avoir à reprendre l'image. Ce qui change est ce qu'il en coûte quand ça n'a pas suffi.

## D175. La résolution du client ne passait pas sur l'hôte dont la dalle est plus petite (2026-09-09, pendant M6)

**Le relevé.** « T'as une idée de pourquoi vers PC-SAV je me suis mis en résolution client mais ça ne fonctionne pas, alors que vers PC-VICTOR ça marche ? » Le portable est en 1920x1200, un format 16:10. Le journal de PC-SAV répond en trois lignes : `\\.\DISPLAY1 offered no 1920x1200 of its own (1920x1080, 1680x1050, ...)`, puis `\\.\DISPLAY1 cannot draw 1920x1200, so it keeps its own size`, puis `this computer is showing 1920x1080`. L'écran de PC-VICTOR est un 4K, où un bureau de 1920x1200 tient largement ; celui de PC-SAV est une dalle 1920x1080, et sa carte graphique refuse de dessiner un bureau plus grand qu'elle.

**Ce que le produit avait déjà pour ça, et pourquoi il ne s'en servait pas.** Un ordinateur dont les écrans ne dessinent rien de plus grand qu'eux-mêmes est filmé sur l'écran que ZyrDesk lui fait pousser, qui prend n'importe quelle taille. PC-SAV le savait déjà : c'est écrit sur son disque depuis une session précédente. Mais le moteur lit quel écran il filme **à son démarrage et jamais ensuite**, et on ne peut le redémarrer que quand personne ne regarde, puisque son redémarrage emporte le tunnel et toutes les sessions avec. La session de ce soir est arrivée deux secondes après une précédente mal terminée, avant que PC-SAV ait eu son moment de calme : elle est donc tombée sur la vraie dalle. Une fois finie, à 19:50:51, le journal montre la bascule qui aurait dû avoir lieu avant : `the engine starts over to film the screen it grew instead`. La première session payait pour le timing, la suivante était correcte, et rien dans l'affichage ne disait pourquoi.

**Corrigé en demandant au moteur qui tourne, au lieu d'attendre le prochain.** Ce moteur a une porte pour changer l'écran qu'il filme là où il est, ouverte par P-S6 et déjà utilisée par le menu pour changer d'écran distant en pleine session. Quand la dalle refuse la taille demandée et que cet ordinateur est connu pour ça, la session réveille l'écran poussé à la taille voulue, y déplace le bureau, et demande au moteur de filmer celui-là où il est. Rien ne redémarre, le tunnel ne bouge pas.

**Trois pas, chacun défait si le suivant ne passe pas.** Le moteur est demandé en dernier, parce qu'il est le seul des trois à pouvoir refuser pour une raison qu'on ne peut pas réparer ici, et parce que son refus est le moins cher à annuler : le bureau revient d'où il vient, l'écran poussé se rendort, et la session est servie à la taille que la dalle sait dessiner, exactement comme avant. Et la note qui dit de quel écran cet ordinateur est servi est écrite avant qu'on demande quoi que ce soit au moteur, puis remise exactement comme elle était en cas de refus : la veille qui tient le moteur compare cette note à ce qu'il filme, et les trouver en désaccord est précisément ce qui la fait redémarrer le moteur, donc couper la session qu'on est en train d'ouvrir.

**Ce que ça change aussi.** La toute première session sur un ordinateur qui n'a jamais rencontré la limite en profite : elle la découvre, l'écrit, et la lit dans la foulée, parce que la note est posée avant que cette session demande son écran. Personne ne paie plus la découverte.

**Ce que ça ne change pas.** Un ordinateur dont le moteur est déjà pointé sur l'écran poussé garde son chemin d'avant, et un ordinateur sans aucun écran branché aussi. Une session qui demande l'écran de l'hôte, et non une taille à elle, ne passe par rien de tout ceci.

## D176. Les gestes du pavé tactile restaient sur l'ordinateur qui regarde (2026-09-10, pendant M6)

**Le relevé.** « Les raccourcis clavier et souris passent bien par le flux, en revanche quand je suis sur mon portable côté client, les raccourcis que je fais au touchpad ne sont pas transmis au flux mais encore à mon PC local. » Trois gestes sont nommés : glisser trois doigts à l'horizontale, qui change de fenêtre comme un Alt+Tab ; taper à trois doigts, qui fait un clic molette ; taper à quatre doigts, qui met en lecture ou en pause. Les trois agissent sur le portable et rien n'en sort.

**Ce que ça isole.** Rien ne les porte. Ce que parlent les moteurs connaît des touches, des boutons et un pointeur, et rien qui ressemble à une main posée à plusieurs doigts ; et Windows répond lui-même à un geste dit « global », dans son shell, avant qu'aucun programme ne se le voie proposer. Il existe une porte officielle pour qu'un programme les reçoive à sa place, `TouchpadGesturesController`, et elle est marquée expérimentale sur un contrat qu'aucun Windows publié ne porte : écrire dessus serait écrire pour une machine que personne n'a.

**Corrigé en lisant le pavé nous-mêmes.** Un pavé tactile de précision est un appareil HID ordinaire, qui raconte où est chaque doigt, et n'importe quel programme peut demander ce flux au système en nommant une fenêtre. ZyrDesk le demande pendant qu'une session est à l'écran, reconnaît lui-même les gestes, et les fait faire sur cet ordinateur-ci exactement comme une main les ferait : le geste à trois doigts posés devient un clic molette, qui part là où le pointeur est posé, donc dans l'image ; le glissement devient un Alt+Tab ; l'appui à quatre doigts devient la touche lecture/pause. Ce sont ensuite les moteurs qui les portent de l'autre côté, par le chemin de tous les jours.

**Ce que ça a demandé aux moteurs, et pourquoi.** Deux choses, toutes deux des trous du moteur client et non des besoins de ZyrDesk ([P-M15](../patches/MANIFEST.md)). Son crochet clavier, celui de P-M10, rendait au système **toute** frappe injectée par un programme : où va une touche se décide pourtant à l'endroit où est le clavier, jamais à qui l'a produite, et un Alt+Tab envoyé par le programme qui porte la fenêtre visait cette fenêtre-là exactement comme un doigt. Rendu, il changeait de fenêtre ici. Et la table qui traduit une touche pour l'ordinateur d'en face parcourt les touches de navigateur, 0xA6 à 0xAC, puis saute à 0xBA : les quatre du milieu sont précédent, suivant, arrêt, lecture/pause, celles que tout portable porte sur sa rangée de fonctions, et elles n'arrivaient nulle part. La touche lecture/pause rejoint au passage le jeu que le crochet reprend à Windows, qui l'emporte plus loin que les autres : il la remet directement à ce qui joue sur cet ordinateur, sans consulter aucune fenêtre.

**Un interrupteur, et un refus honnête.** Le menu du bouton flottant porte une ligne « Pavé tactile », entre « Cet ordinateur » et « La session ». La mettre sur la session est refusé tant que Windows répond encore à ces gestes lui-même, et ce refus est toute l'honnêteté de cet interrupteur : les deux à la fois feraient tout arriver deux fois, une fois de chaque côté, ce qui est pire que rien. Windows ne les lâche que depuis une page de ses propres réglages et aucun appel ne la remplace : les valeurs derrière cette page sont lues une fois, au fond de son entrée, et un programme qui les écrit change ce que la page affiche et rien de ce que le pavé fait. ZyrDesk les lit donc au lieu de les écrire, et ouvre la page à l'endroit où la personne doit agir : Paramètres, Bluetooth et appareils, Pavé tactile, gestes à trois doigts sur « Rien », appuis à quatre doigts sur « Rien ».

**Ce qui dépend encore du clavier.** Le glissement et la lecture/pause voyagent comme un Alt+Tab tapé à la main, par le crochet du moteur, donc seulement quand le clavier appartient à la session : ligne « Clavier », côté « Immersif ». C'est cohérent et non un oubli, un glissement voulant dire « la fenêtre suivante » et l'interrupteur d'à côté disant justement à qui les fenêtres appartiennent. Le clic molette, lui, est un clic et traverse quoi que fasse le clavier.

**Ce que ça ne change pas.** Un doigt, deux doigts et la roue passaient déjà par le flux comme une souris ordinaire et n'ont pas bougé. Le glissement à quatre doigts reste à Windows, qui change de bureau virtuel avec, et personne ne demande de le lui reprendre. Le volume et la coupure du son restent à cet ordinateur-ci : ils parlent de la pièce où la personne est assise, pas de celle qu'elle regarde, et la session a déjà son propre interrupteur de son.

## D177. L'avertissement sur le lien était peint dans l'image, et arrivait après coup (2026-09-11, pendant M6)

**Le relevé.** « Sur Parsec, quand on perd la connexion, on a un petit voyant jaune avec un symbole wifi qui nous dit que la connexion est mauvaise, et il s'affiche toujours au bon moment. Sur ZyrDesk, c'est le message rouge de Moonlight, qui est moche et en surimpression dans le flux, et en plus il a une latence de ouf : on a déjà l'image qui se fige et le message apparaît plusieurs secondes après. » Avec, une deuxième demande : Parsec montre un second voyant à côté du premier quand l'encodage ou le décodage coince sur l'un des deux ordinateurs, et il le faut aussi.

**Ce que ça isole, et c'est deux choses.** Le message est **dessiné dans l'image**, en lettres rouges de trente-six points, dans une couleur et une taille que le moteur choisit : l'image est le bureau de l'ordinateur d'en face, et rien de ce produit n'a à écrire dessus. Et il est **en retard par construction** : il vient d'un état que la bibliothèque de protocole calcule sur une fenêtre de trois secondes, et il est dessiné par le décodeur, c'est-à-dire par la partie du moteur qui n'a précisément rien à faire quand l'image est figée. Le seul endroit qui pouvait le dire est le seul qui s'arrête quand il y a quelque chose à dire.

**Corrigé en le disant nous-mêmes, et en rendant la lecture vive.** Le moteur porte déjà l'interrupteur de cet avertissement sur sa page de réglages ; c'est la ligne de commande qui n'y menait pas, seule de ses dix-sept ([P-M16](../patches/MANIFEST.md)). Une session s'ouvre maintenant en disant non, et ZyrDesk pose deux pastilles dans le coin haut gauche de l'image, à l'opposé de son bouton flottant : l'une pour le lien, l'autre pour l'image. Elles ne se montrent que quand il y a quelque chose à dire, elles ne se cliquent pas, et la fenêtre qui les porte est transparente aux clics, le coin haut gauche appartenant au bureau d'en face.

**Ce qui les rend vives.** La ligne que le moteur écrit pour qui le pilote était une fenêtre d'une seconde, écrite depuis le chemin du décodage. C'est la bonne forme pour des nombres qu'une personne lit et la mauvaise pour la question qu'une session pose à l'instant où elle s'arrête : le fichier devenait simplement vieux, et vieux se lit comme un moteur mort. Il est désormais réécrit cinq fois par seconde depuis un rappel à lui, avec un nombre de plus qui ne se moyenne pas : depuis combien de temps une image n'a pas atteint le décodeur. C'est celui-là qui allume le premier voyant, dans le tiers de seconde qui suit, avant que la main n'ait bougé la souris pour vérifier.

**Ce qui allume quoi.** Le lien : l'image figée depuis plus d'un tiers de seconde, ou deux pour cent d'images perdues en route, ou cinq pour cent arrivées trop tard pour être montrées. L'image : le temps qu'un des deux ordinateurs met par image dépasse le temps disponible, celui d'en face à l'encodage ou celui-ci au décodage. Ce temps disponible est calculé sur la cadence **mesurée** et non sur celle demandée, et c'est ce qui rend le voyant juste sans rien demander à personne : un hôte qui met vingt-cinq millisecondes par image en sert quarante par seconde, donc son encodage est exactement ce qui donne le rythme ; le même hôte à trois millisecondes sur une session à trente images a trente-trois millisecondes devant lui et ne gêne personne. Le temps de rendu, lui, n'est jamais compté : il comprend l'attente du rafraîchissement de l'écran, donc il approche toujours le temps disponible, et un voyant qui le compterait serait allumé toute la session.

**Un voyant qui tient.** Allumé à la lecture qui le dit, éteint seulement quand plus rien ne l'a dit depuis une seconde et demie. Sans ça il clignoterait : les lectures arrivent une douzaine de fois par seconde et un réseau qui va mal va mal par à-coups. Et le journal porte une ligne par allumage avec la raison, une par extinction, jamais une par lecture.

**Et la pastille dit lequel des deux ordinateurs coince.** Elle porte les deux écrans du logo du produit, celui d'en face derrière et celui-ci devant, tous deux posés en sourdine, et rallume celui qui ne suit pas ; les deux quand les deux ne suivent pas, ce qui arrive sur une session trop grande pour les deux machines. C'est le dessin de la marque, donc ça se lit sans légende, et ça tient dans les dix-huit pixels d'une icône là où un mot n'y tiendrait pas. Les deux côtés sont pesés chacun de son côté et non l'un ou l'autre : l'encodage d'en face contre le temps disponible, le décodage d'ici contre le même, et rien n'oblige à n'en nommer qu'un.

**Ce que ça ne change pas.** L'écran d'ouverture qui dit « Connexion perdue, reprise en cours… » reste ce qui parle quand la session est vraiment tombée ([D174](#d174-une-session-qui-tombe-ne-coûte-plus-la-session-2026-09-09-pendant-m6)) : les voyants couvrent ce qui vient avant, l'image qui hoquette et celle qui se fige. La barre de mesures du menu flottant lit le même fichier et montre les quatre nombres à qui veut le détail, et le journal porte la raison en toutes lettres avec les millisecondes.

## D178. Une session rangée dans la barre des tâches n'en ressortait plus (2026-09-11, pendant M6)

**Le relevé.** « Quand le stream est réduit avec le bouton réduire de la barre de titre, et que j'essaie de revenir dessus, la fenêtre est bloquée dans la barre des tâches, elle ne se rouvre pas. Si je fais clic droit, Fermer, ça revient bien au menu principal, donc l'application n'a pas planté. » Arrivé plusieurs fois. Le journal du 11 septembre porte deux lignes écrites au même instant, et c'est tout ce qu'il faut : `barre de titre active : le premier plan est à l'image` et, à la seconde d'après, `cadre de la fenêtre : fenêtre 199x34 en (-32000, -32000), intérieur 0x0`. Le second rectangle est ce que Windows répond pour une fenêtre rangée. Donc, au même moment : la fenêtre est dans la barre des tâches, et le système dit que le premier plan appartient à l'image.

**Ce que ça isole.** L'image du moteur est une fenêtre **possédée** par la nôtre : c'est ce qui la tient devant, la fait descendre avec elle et la retire de la barre des tâches et d'Alt+Tab. Le shell rattache une fenêtre possédée au bouton de celle qui la possède. Et un bouton de la barre des tâches est une bascule : si le groupe tient le premier plan, cliquer dessus **range** au lieu de rouvrir. Une fenêtre rangée dont le premier plan est resté sur l'image cachée est donc une fenêtre dont le bouton ne fait plus rien : il range ce qui est déjà rangé.

**Ce qui l'y maintenait.** Les deux programmes partagent un seul état d'entrée pendant toute une session, ce qui comprend la fenêtre active et le focus ([D43](#d43-le-clavier-narrivait-pas-à-la-session-2026-08-25-pendant-m4)). Et la veille du bouton flottant rendait le clavier à l'image **une fois par seconde, sans regarder si la fenêtre était à l'écran** : donner cet état partagé à une fenêtre que personne ne voit y laisse le premier plan, seconde après seconde, tant que la fenêtre reste en bas. `lay_it_out` pose la même question depuis toujours et y répond déjà : une fenêtre qui n'est pas à l'écran n'est pas une fenêtre sur laquelle poser quoi que ce soit. Le clavier ne la posait pas.

**Corrigé en ne rendant plus le clavier à une image que personne ne voit.** Rien n'est fait tant que la fenêtre est rangée ; remonter remet tout en place de lui-même, la veille le redisant une seconde plus tard. Et le relevé du cadre dit désormais « elle est rangée dans la barre des tâches » au lieu d'écrire un rectangle posé à moins trente-deux mille, qui se lit comme une mesure et n'en est pas une.

**Ce qui reste à prouver, et comment.** Le mécanisme ci-dessus explique tout ce que le relevé montre, mais le relevé ne contient pas le clic qui n'a rien fait : le produit n'écrivait rien sur la descente et la remontée de sa propre fenêtre. Il écrit maintenant deux lignes par aller-retour, avec ce qui tient le premier plan à cet instant. Elles départagent les deux seules explications possibles : si « ressortie de la barre des tâches » n'arrive jamais, le système ne nous a rien demandé et c'est bien la bascule du bouton ; si elle arrive et que la fenêtre reste en bas, c'est nous qui la faisons redescendre.

**Ce que ça ne change pas.** Une session continue de tourner pendant que la fenêtre est rangée, ce qui est voulu : l'ordinateur d'en face reste tenu, et la croix rend son bureau. L'image reste posée dans notre fenêtre et descend avec elle. Et le clavier revient à la session dès que la fenêtre remonte, comme après tout ce qui le lui prend.

## D179. Les deux ordinateurs partagent un presse-papiers (2026-09-11, pendant M6)

**Le besoin.** « Il me faudrait une fonctionnalité pour pouvoir faire copier-coller entre le client et l'hôte, donc presse-papiers partagé, et si possible aussi pour les images, parce que souvent j'ai besoin de copier-coller des trucs et j'ai donc aussi des images dans mon presse-papiers Windows. » C'est la course qu'on s'assoit pour faire : copier une adresse, une commande, une capture d'écran ici, et les coller là-bas.

**Aucun moteur n'est touché, et ce n'est pas un choix.** Le protocole des moteurs n'a pas de canal de presse-papiers, n'en a jamais eu et n'en aura pas : c'est un protocole de jeu, il porte une image, un son et des entrées. Le produit l'avait prévu depuis le premier jour ([ARCHITECTURE.md](ARCHITECTURE.md) §1), et c'est le canal de ZyrDesk dans le tunnel qui le porte, en version 19 de son dialecte.

**Un seul message, les deux sens.** Un presse-papiers est partagé ou il ne l'est pas, et lequel des deux ordinateurs on a copié dessus ne se décide d'aucun côté. Alors la même question porte les deux moitiés : celui qui regarde donne ce qui a été copié chez lui et redemande ce qui a été copié en face. C'est la seule question de ce canal à faire les deux à la fois, et les autres n'en avaient pas besoin : le curseur, les écrans, les codecs se demandent dans un sens.

**Ce qui rend la chose presque gratuite.** Chaque clip porte une empreinte de son contenu, et les deux bouts s'échangent l'empreinte de ce qu'ils tiennent déjà. Un presse-papiers se lit plusieurs fois par seconde et change quelques fois par heure : presque chaque tour est donc une empreinte qui part et un mot qui revient. La même empreinte empêche ce qui arrive de repartir aussitôt d'où il vient, puisque ce qu'on pose sur un presse-papiers s'y relit sous l'empreinte exacte avec laquelle il est arrivé. Et rien n'est jamais dit qui veuille dire « j'ai le presse-papiers vide, vide le tien » : un ordinateur qui ne tient rien se tait.

**Les images passent, et en PNG.** Les deux ordinateurs sont sous Windows, donc une image voyage sous la seule forme que tous leurs programmes connaissent déjà. Beaucoup en posent une eux-mêmes au presse-papiers, un navigateur par exemple, et elle est alors portée exactement telle qu'elle a été trouvée. Une capture d'écran, elle, est remise en pixels bruts, huit millions d'octets pour un grand écran, et c'est l'imagerie de Windows qui en fait un PNG de quelques centaines de milliers d'octets. Rien d'un encodeur n'est embarqué : un PNG fait par le système est un PNG que tous les programmes lisent, et un décodeur écrit ici serait un deuxième à tenir juste. Rendue, une image est posée deux fois, en PNG et en bitmap, et Windows déduit les formes plus anciennes de la seconde tout seul.

**Un plafond, et il est dit.** Cinq millions d'octets. Au-delà, ce que quelqu'un a copié tiendrait l'image de la session plusieurs secondes sur un lien qui doit porter les deux, pour coller quelque chose qu'il a presque sûrement déjà sur l'autre machine. Le journal le dit une fois, avec le poids.

**Où le presse-papiers se touche.** Un presse-papiers appartient à une station de fenêtres ; le service est assis sur une station qui n'en porte aucune, et celle qui en a une appartient à une autre session. C'est exactement l'aveuglement de la forme du curseur ([D151](#d151-la-forme-du-curseur-voyage-à-côté-de-limage-2026-09-05-pendant-m6)) et il a la même réponse : le programme du service est relancé dans la session qui tient l'écran et lit et écrit depuis là, les deux moitiés se passant des fichiers. Le même mécanisme des deux côtés, sur l'ordinateur qui regarde comme sur celui qui est regardé, parce que c'est la même question.

**Ce qui ne tourne que pendant une session.** L'assistant ne vit que tant qu'on lui demande quelque chose, et s'éteint quelques secondes après la dernière question, en emportant ce qu'il avait écrit. Un ordinateur que personne ne regarde garde son presse-papiers pour lui, et n'a même rien qui le lise.

**L'interrupteur, et pourquoi il est allumé.** Une ligne « Presse-papiers » dans le menu du bouton flottant, entre « Chacun le sien » et « Partagé ». Allumé par défaut, contrairement aux trois interrupteurs du dessus : celui-ci n'est pas un goût mais ce à quoi un bureau à distance sert, et une session qui refusait le copier-coller en silence enverrait chercher un réglage. Il reste un interrupteur parce qu'un presse-papiers est une chose privée et qu'on doit pouvoir cesser d'en partager un. La fenêtre n'y fait rien d'autre que l'écrire : le partage est l'affaire des deux services, qui relisent ce réglage à chaque tour de leur veille.

**Ce que ça ne change pas.** Les fichiers ne traversent pas : copier un fichier dans l'explorateur ne met pas le fichier au presse-papiers, il y met un chemin sur une machine où l'autre n'a rien à chercher. Un transfert de fichiers est autre chose, et ce sera autre chose. Le presse-papiers n'est pas partagé avec l'écran de connexion d'un ordinateur, qui n'a pas de session pour en tenir un. Et rien de tout cela ne passe par les moteurs, donc rien n'en dépend : la pile de correctifs reste à quatorze.

## D180. Les fichiers copiés traversent au moment du coller (2026-09-11, pendant M6)

**Le besoin.** « Je voudrais pouvoir aussi transférer n'importe quoi en copier-coller, peu importe la taille du fichier en question, mais qui ne m'interrompe pas le stream, que ça mette genre une barre de chargement dans le FAB. » [D179](#d179-les-deux-ordinateurs-partagent-un-presse-papiers-2026-09-11-pendant-m6) laissait justement les fichiers dehors : un presse-papiers ne porte pas un fichier, il porte le nom d'un fichier qui vit sur une machine où l'autre n'a rien à chercher.

**Quand les octets traversent, et c'est la décision.** Au moment du coller. Rien ne bouge quand on copie : ce qui traverse alors est la liste des noms et des poids, qui pèse quelques centaines d'octets pour cent gigaoctets nommés. Les octets ne partent que lorsque quelqu'un colle quelque part, et pas une seconde avant. Copier un dossier « pour voir » ne coûte donc rien du tout, et c'est ce qui permet de dire « peu importe la taille ».

**Ce qui tient l'image à l'écart, et ce n'est pas un réglage.** Un morceau à la fois, dans chaque sens. Un morceau est demandé, il arrive, le suivant est demandé : un fichier ne peut jamais occuper du lien plus d'un morceau de deux cent cinquante mille octets, quel que soit son poids et quelle que soit la vitesse du lien. Un lien deux fois plus rapide porte le fichier deux fois plus vite et laisse l'image exactement où elle était, parce qu'il n'y a jamais eu de file de morceaux derrière laquelle se ranger. Aucun quota, aucune priorité à régler, aucune fenêtre à accorder : la forme même de l'échange s'en charge.

**Tenir la place des fichiers, et ce que ça coûte.** Windows n'a qu'une façon de porter des fichiers qui ne sont pas encore là, et c'est celle dont se sert tout programme qui propose une pièce jointe sans l'écrire d'abord sur un disque : le presse-papiers porte une liste, et un objet rend le contenu de l'un des fichiers quand quelqu'un finit par le demander. Personne ne le demande avant de coller, et c'est exactement pour ça que se faire demander le contenu **est** le coller. Cet objet-là vit dans le programme qui l'a posé et meurt avec lui, donc l'assistant qui l'a posé ne rentre plus chez lui au bout de ses dix secondes : il reste tant que les fichiers sont au presse-papiers. C'est toute la différence avec l'assistant qui ne fait que lire, et c'est le prix des octets qui ne traversent pas avant d'être voulus.

**Un presse-papiers écrit par l'OLE se lit par l'OLE.** C'est ce qui manquait pour que la chose marche du tout. Quand l'explorateur copie des fichiers, il ne pose pas les noms sur le presse-papiers : il pose un objet, et le presse-papiers ne porte plus qu'un repère nommé « DataObject ». Un programme qui le lit à l'ancienne y voit ce repère et rien d'autre, là où les noms étaient derrière l'objet depuis le début. Alors la question se pose des deux façons : d'abord à l'ancienne, qui coûte un appel ; puis à l'OLE, seulement quand la première n'a rien rendu, celle-là réveillant le programme qui a copié. Et la ligne du journal qui dit pourquoi quelque chose n'a pas traversé nomme désormais les deux, faute de quoi elle décrit un presse-papiers vide qui ne l'est pas.

**Deux choses qu'un programme doit à un presse-papiers qu'il tient pour les autres.** Prendre sa place auprès du système en arrivant, sans quoi rien ne se pose du tout et chaque coller de ce qui aurait été offert échoue avec. Et lire ses messages pendant qu'il attend : la fenêtre que le système lui ouvre pour ça est sur son fil, les questions des autres programmes y arrivent sous forme de messages, et un fil qui ne lit jamais les siens est un coller qui attend une réponse que personne n'écoute. Les deux vont ensemble, et c'est pourquoi chacune des attentes de l'assistant répond au lieu de dormir.

**Il répond sur le fil qui demande.** L'objet se déclare `IAgileObject`, ce que tout ce qu'il tient permet : une liste que personne ne change, un dossier qu'on ne fait que lire. Sans cette déclaration, chaque question de Windows reviendrait au seul fil qui a posé l'objet, et l'attente d'une minute d'octets venus du réseau serait ce fil-là qui attend, avec le presse-papiers et le reste de l'assistant derrière lui.

**Où les octets se posent.** Dans un dossier du produit, sous ses données, et jamais directement là où la personne colle. C'est Windows qui fait cette dernière copie, à partir de ce que le produit lui tend, au moment et à l'endroit que la personne a choisis. Un produit qui écrirait de lui-même dans les Documents de quelqu'un serait un produit qui décide de ce qu'on ne lui a pas demandé. Le dossier s'en va avec la dernière session.

**Un mot dans un fichier, et il sert trois fois.** L'assistant qui tient les fichiers écrit un mot à chaque tour de sa boucle. Le mot dit si quelqu'un a collé, et le service y lit trois choses d'un coup : que le coller a eu lieu et qu'il faut aller chercher les octets ; qu'un assistant est là et qu'il ne faut pas en lancer un second à côté ; et, quand la dernière session s'en va, c'est le service qui enlève ce fichier, ce qui est sa seule façon de dire à l'assistant de lâcher le presse-papiers et de s'arrêter.

**La barre, et où elle est.** Dans la marque elle-même : la vitre de l'écran de devant se remplit comme une barre de chargement. Ni fenêtre de plus, ni second dessin posé à côté du bouton. Cette vitre-là fait vingt pixels sur douze, là où le pourtour du bouton n'en offre que deux, et tout le monde la lit déjà comme un écran. Le service écrit où il en est quand le centième change, l'interface le relit cinq fois par seconde, et le fichier disparaît quand tout est arrivé, ce qui fait disparaître la barre sans que personne ait à dire que c'est fini.

**Ce qui se voit dans l'autre sens.** Rien, sur ce bouton-ci, et c'est juste : quand c'est l'ordinateur d'en face qui colle, l'attente se voit sur son bureau, dans la fenêtre de copie que Windows y ouvre lui-même, et ce bureau-là est justement l'image qu'on regarde.

**Aucun moteur n'est touché, pour la même raison qu'en D179.** Le dialecte du canal de ZyrDesk passe en version 20, avec un verbe qui porte les deux sens comme celui du presse-papiers : un morceau qu'on tend et un morceau qu'on redemande dans la même question. La pile de correctifs reste à quatorze.

**Ce que ça ne change pas.** Ce qu'un autre programme offre en fichiers virtuels, une pièce jointe dans un courrielleur par exemple, ne traverse toujours pas : le produit lit les fichiers copiés dans l'explorateur, qui sont des fichiers sur un disque. Dix mille fichiers au plus par copier, et le journal le dit quand il en manque. Un morceau qui ne s'écrit pas arrête le transfert plutôt que d'être redemandé sans fin, parce que ce qui refuse est un disque et qu'un disque ne change pas d'avis entre deux tours d'une boucle. Et un transfert coupé en route n'est pas repris : ce qui n'est pas arrivé est un coller que personne n'a fini.

## D181. Le journal se trie par étiquette, comme celui d'un téléphone (2026-09-11, pendant M6)

**Le besoin, et il est le mien autant que le sien.** « À chaque fois qu'on veut voir un truc particulier j'ai pas besoin de t'envoyer tout ce tas de merde pour au final 2 lignes qui nous intéressent, sinon ça bouffe ton contexte pour rien. » Une session écrit quatre mille lignes ; six parlent du presse-papiers. Jusqu'ici, lire ces six-là voulait dire envoyer les quatre mille.

**Chaque ligne porte une étiquette.** Entre crochets après la date, le nom de la partie du produit qui l'a écrite. Une par module et pas une de plus : une étiquette qu'il faut aller chercher est une étiquette que personne ne tape.

**Elle se pose là où le module prend son journal, une fois.** `Log::about("clipboard")` rend le même journal, le même fichier et le même verrou, écrivant sous ce mot-là ; tout ce que le module écrit ensuite en hérite. C'est ce qui a permis d'étiqueter trois cents endroits en en touchant trente, et surtout ce qui fait que les étiquettes restent justes : une étiquette choisie à chaque ligne serait trois cents occasions de l'écrire autrement, et un jeu d'étiquettes qui dérive ne vaut rien.

**La langue est celle que tout le monde connaît déjà**, celle du journal d'un téléphone, et délibérément rien de plus : `tag:clipboard` garde ce que cette partie-là a écrit, un mot seul se cherche dans toute la ligne, un moins devant jette au lieu de garder, des guillemets tiennent deux mots ensemble, et plusieurs choses demandées gardent ce qui répond à toutes. Rien n'y est sensible à la casse, personne ne se souvenant de la casse d'une étiquette lue une fois. Et rien ne peut y être faux : ce qui n'est pas une des formes ci-dessus est un mot à chercher dans la ligne, ce qui est la lecture utile d'une faute de frappe.

**Le nom du fichier compte comme une étiquette.** Les moteurs écrivent leur journal à leur façon et ne portent rien ; sans ça le leur ne se demanderait pas du tout. Et demander un fichier entier est une chose assez courante pour ne pas mériter un second mot.

**Le tri se fait à la lecture et jamais sur la page une fois faite.** C'est là toute la différence : seules les cent vingt dernières lignes de chaque fichier arrivent sur une page, et six lignes de presse-papiers ne sont presque jamais parmi les cent vingt dernières d'une session. Alors ce qui est écrit dans la boîte voyage : jusqu'au service par le tube nommé, et jusqu'à l'ordinateur d'en face par le canal de ZyrDesk, dont le dialecte passe en version 21. Le journal distant se trie là-bas, avant d'être coupé. Et quand un tri est demandé, la lecture va chercher bien plus loin dans chaque fichier, ce qui est demandé étant rare par définition.

**La page dit sous quel tri elle a été prise.** Une ligne « Tri » dans l'en-tête. Sans elle, six lignes se liraient comme un produit qui n'a rien à dire plutôt que comme la réponse à une question. Et un fichier où rien ne répond le dit, au lieu de laisser un blanc qui se lit comme un fichier vide.

**La boîte est entre les lignes et les boutons**, là où le journal d'un téléphone la met, et le bouton dit ce qu'il emporte : « Copier tout » quand elle est vide, « Copier le tri » quand elle ne l'est pas. Une boîte vide n'est pas un tri qui ne garde rien, c'est pas de tri du tout, et le bouton copie alors exactement ce qu'il a toujours copié.

**Ce que ça ne change pas.** Rien de ce que le produit écrit n'a changé de contenu : ce sont les mêmes lignes, avec un mot de plus devant. Les moteurs écrivent toujours ce qu'ils veulent comme ils le veulent, et personne ne leur demande rien. La pile de correctifs reste à quatorze.

## D182. Deux voix au journal, et une seule des deux survit à la version finale (2026-09-11, pendant M6)

**Le besoin.** « Est-ce que tu as bien adapté le code pour qu'on puisse avoir deux builds, un de debug avec tout le merdier de log et une release qui n'a pas tout ce merdier ? » Non : [D181](#d181-le-journal-se-trie-par-étiquette-comme-celui-dun-téléphone-2026-09-11-pendant-m6) avait réglé comment **trier** ce qui est écrit, pas **si** ça doit l'être.

**Deux voix et pas plus, et la coupure n'est pas où on l'attend.** Ce n'est pas « les logs » d'un côté et « pas de logs » de l'autre. Un journal est la façon dont ce produit s'explique : le retirer d'une version finale, ce serait ne plus pouvoir diagnostiquer quoi que ce soit sur la machine de quelqu'un, ce qui est exactement ce qu'on passe nos soirées à faire. La coupure est ailleurs : **ce que le produit dit de lui-même** reste partout, et **ce qui compte, mesure ou raconte une plomberie qui a marché** n'existe que dans la version qui chasse.

**Ce qui a changé de voix, et pourquoi ces lignes-là.** Les vingt flux qu'une session ouvre et referme proprement, qui écrivaient trois lignes chacun ; la paire « plus un paquet depuis mille millisecondes » et « ça repart », qui se répète une dizaine de fois pendant que deux ordinateurs se cherchent. Toutes vraies, toutes utiles pendant une chasse, et toutes noyant le reste du temps. Un flux **coupé**, lui, reste : c'est justement ce qu'on ouvre le journal pour trouver.

**Rien n'est assemblé pour rien.** `Log::debug` prend de quoi faire la ligne plutôt que la ligne : hors de la version qui chasse, les mots ne sont jamais mis bout à bout, la fermeture étant abandonnée sans être lue. Une ligne qui coûte un `format!` à chaque tour d'une boucle pour un fichier que personne n'ouvrira jamais reste un coût.

**La voix est écrite sur la ligne, et le tri sait la demander.** Une lettre entre la date et l'étiquette. `level:debug` ne garde que ce qui est là pour une chasse, `-level:debug` jette tout ça, et les deux lettres sont définies à un seul endroit, celui qui écrit, le tri les lisant de là plutôt que de les réécrire de son côté.

**Le transport ne sait pas écrire, mais il sait à quel point il parle.** Cette caisse-là est sous tout le reste et ne tient aucun journal : elle tend ses lignes à qui écoute. Mais elle est la seule à savoir lesquelles des siennes disent ce qui s'est passé et lesquelles ne font que compter, alors elle le dit, et celui qui écoute décide de ce qu'une version garde.

**Et la version se nomme.** Un journal sans aucune ligne de chasse, c'est soit une version qui n'en écrit pas, soit un moment où rien n'est arrivé, et les deux se lisent exactement pareil. Alors la ligne de version le dit : « version de débogage » ou rien. Sans ça, on cherche une soirée durant une ligne qui n'allait jamais être là.

**Ce que ça ne change pas.** `cargo build` et `cargo build --release`, rien d'autre à passer : c'est `debug_assertions`, l'équivalent exact de ce qui sert sur Android, et il n'y a pas de troisième version qui chasserait à moitié. Les moteurs écrivent toujours ce qu'ils veulent comme ils le veulent. La pile de correctifs reste à quatorze.

## D183. La page du journal répond à la boîte de tri, toujours (2026-09-11, pendant M6)

**Ce qui s'est passé.** « J'ai bien mis le tag mais ça ne change rien, y'a toujours tout qui apparaît, et même si je fais Copier le tri il met encore la totale. » Le tri de [D181](#d181-le-journal-se-trie-par-étiquette-comme-celui-dun-téléphone-2026-09-11-pendant-m6) marchait de bout en bout : la boîte, le voyage jusqu'au service, la lecture des fichiers avant la coupe. Personne ne le demandait. Il fallait cliquer « Actualiser », et rien ne le disait.

**Pire que de ne rien faire : avoir l'air de faire.** À la première lettre tapée, le bouton passait de « Copier tout » à « Copier le tri ». Le produit annonçait donc avoir pris le tri en compte, et emportait ensuite la page d'avant. Un bouton qui ment sur ce qu'il fait coûte plus cher qu'un bouton qui ne fait rien, parce qu'on ne va pas vérifier.

**La règle, et elle tient en une phrase.** Ce qui est à l'écran répond à ce qui est écrit dans la boîte. Tout le reste en découle : la page se relit d'elle-même peu après la dernière lettre, et « Copier » emporte la page, donc emporte le tri.

**Trois cents millisecondes, et pas une question par lettre.** L'horloge est reposée à chaque lettre, donc c'est la lettre que personne ne suit qui déclenche la lecture. Sans ce repos, « tag:clipboard » ferait relire quatre fichiers treize fois de suite.

**Celui d'ici se resserre tout seul, celui d'en face se demande.** Relire son propre journal, c'est lire quatre fichiers sur son disque. Relire celui d'une autre machine, c'est une route ouverte jusqu'à elle, parfois un rendez-vous arrangé par le serveur, et des secondes. Une par pause dans la frappe serait payée cher pour rien : là-bas, « Actualiser » ou Entrée lit, et le bouton reste honnête par l'alinéa suivant.

**Le bouton relit si la page est en retard.** Entre un tri collé d'un coup et la page qui se resserre, il y a le repos de l'horloge et l'aller-retour du service, et c'est juste assez pour cliquer entre les deux. La page porte donc le tri auquel elle répond ; s'il ne correspond pas à la boîte, « Copier le tri » relit d'abord et emporte cette réponse-là. C'est la seule façon que le bouton ne mente jamais, y compris pour le journal d'en face.

**Une réponse en retard n'écrase plus une réponse récente.** Chaque question ouvre sa propre conversation avec le service : deux lectures lancées coup sur coup peuvent revenir dans l'autre sens, et la page aurait alors montré la réponse à un tri déjà remplacé sans que rien ne le dise. La page ne prend que la réponse à la dernière question partie.

**Ce que ça ne change pas.** Rien du tri lui-même, ni des étiquettes, ni des deux voix : la langue, le voyage et le tamis de D181 et [D182](#d182-deux-voix-au-journal-et-une-seule-des-deux-survit-à-la-version-finale-2026-09-11-pendant-m6) sont intacts, il n'y manquait que quelqu'un pour les appeler. Le dialecte ne bouge pas. La pile de correctifs reste à quatorze.

## D184. L'assistant du presse-papiers est la personne, pas le service (2026-09-11, pendant M6)

**Le relevé, enfin lisible.** Avec le tri de [D183](#d183-la-page-du-journal-répond-à-la-boîte-de-tri-toujours-2026-09-11-pendant-m6), six lignes au lieu de quatre mille : sur l'ordinateur contrôlé, un copier de fichiers dans l'explorateur donne « rien dessus qui traverse ; il tient DataObject ; derrière l'objet OLE : il n'offre rien ». L'OLE rend bien un objet, cet objet accepte de dire ce qu'il offre, et ce qu'il offre est vide.

**La cause, lue dans notre propre code.** L'assistant qui lit et écrit le presse-papiers était démarré avec le jeton du service recopié dans la session de l'écran : il tournait donc sous le compte système, sur le bureau de la personne. C'était vrai de tous les assistants depuis le début, et pour tous les autres c'est parfaitement juste : lire un bureau, changer une résolution, taper un moteur sur l'épaule, c'est du travail de service.

**Pourquoi le texte et les images marchaient quand même.** Un presse-papiers n'est pas une chose homogène. Du texte et une image y sont posés tels quels, en blocs de mémoire que quiconque a accès à la station de fenêtres peut relire, et le compte système l'a. Des fichiers, jamais : un presse-papiers ne porte pas de fichier, il porte une promesse, et cette promesse est un objet qui vit à l'intérieur du programme qui l'a posée. La lire, c'est un programme qui appelle dans un autre. Windows ne le permet qu'entre deux programmes de la même personne au même niveau, et le service et l'explorateur n'étaient ni l'un ni l'autre.

**Ce qui explique les deux moitiés qui ne marchaient pas, et rien d'autre.** Dans un sens, l'objet de l'explorateur nous revenait creux, d'où les six lignes ci-dessus. Dans l'autre, ce que cet ordinateur offrait au loin ([D180](#d180-les-fichiers-copiés-traversent-au-moment-du-coller-2026-09-11-pendant-m6)) était posé par un programme dans lequel l'explorateur de la personne n'a pas le droit d'appeler, ce qui se voit exactement comme un presse-papiers vide : « y'a rien qui me propose de coller ». Une seule cause, les deux symptômes, et les deux sortes qui marchaient épargnées parce qu'elles ne traversent aucune frontière.

**La correction n'est pas un contournement.** Un assistant qui agit sur le bureau au nom de quelqu'un doit être ce quelqu'un : c'est ce que Windows attend, et c'est ce qui fait que les règles du presse-papiers, qui sont par personne et par niveau, s'appliquent comme elles le doivent. Ce jeton-là est celui de la moitié ordinaire du compte, celle sous laquelle tourne l'explorateur de la personne, administrateur ou non. Les autres assistants ne bougent pas : ils n'agissent au nom de personne.

**Un refus honnête en prime.** Là où personne n'est connecté, il n'y a pas de jeton à obtenir, donc plus d'assistant démarré : un ordinateur à son écran de connexion n'a le presse-papiers de personne, et le journal le dit une fois au lieu de faire lire un bureau vide pendant des heures.

**Et le journal dit désormais sous quel nom il lit.** Une ligne de chasse, donc absente de la version finale ([D182](#d182-deux-voix-au-journal-et-une-seule-des-deux-survit-à-la-version-finale-2026-09-11-pendant-m6)), et le journal n'est même pas ouvert pour elle là-bas. Trois soirées sont parties à chercher ailleurs faute de cette ligne : le compte sous lequel tourne un assistant décide de ce qu'il a le droit de voir, donc il s'écrit.

**Ce que ça ne change pas.** Le dossier de données se résout par le chemin du programme et non par le compte, donc l'assistant lit et écrit exactement les mêmes fichiers qu'avant. Le dialecte ne bouge pas, aucun moteur n'est touché, la pile de correctifs reste à quatorze.

## D185. Deux assistants se recouvrent, un seul parle (2026-09-11, pendant M6)

**Ce que le premier relevé qui marche a montré.** Les fichiers traversent, dans les deux sens, sur les deux machines, de 1,8 Mo à 4,7 Go. Restaient deux lignes fausses dans le journal, et elles venaient de la même chose : un assistant est relancé avant que le précédent ne meure, exprès, pour que la lecture du presse-papiers ne s'arrête jamais entre les deux. Pendant ce recouvrement il y en a deux qui lisent.

**Une ligne qui disait le contraire de la vérité.** Une seconde après « cet ordinateur offre maintenant 1 fichier, et leurs octets traverseront quand quelqu'un collera », l'autre assistant lisait le presse-papiers, y trouvait la promesse que son voisin venait d'y poser, et écrivait « rien dessus qui traverse ». C'est la ligne même qui sert à diagnostiquer un presse-papiers qui ne passe pas : la lire à l'envers, c'est repartir chercher une panne qui n'existe pas. Le service refusait déjà d'en démarrer un pendant qu'une promesse est tenue ; c'est désormais aussi la règle de celui qui tournait déjà quand elle a été posée.

**Et la même chose annoncée deux fois.** Chaque assistant retenait, à son démarrage, ce qui était déjà noté. Dix secondes plus tard ce souvenir était vieux, et les deux annonçaient la même copie. Le souvenir est supprimé : la question se pose au fichier au moment où elle se pose, ce qui est une chose en moins à tenir plutôt qu'une de plus. Deux assistants qui tombent sur le même instant peuvent encore parler tous les deux, ce qui fait une ligne de trop et rien d'autre, ce qu'ils notent étant identique.

**Ce que ça ne change pas.** Rien de ce qui traverse, rien du recouvrement lui-même, qui est ce qui garantit qu'une copie faite entre deux assistants ne soit pas perdue. Le dialecte ne bouge pas et la pile de correctifs reste à quatorze.

## D186. Le coup frappé pour rien, qui est le seul moyen d'entendre l'autre (2026-09-12, pendant M6)

**Le relevé.** « Du client vers le stream ça ne fonctionne pas, j'ai la boîte de dialogue Windows qui s'ouvre pour commencer le transfert mais il reste à 0 %, alors que du stream vers client ça fonctionne. » Et le journal disait déjà l'essentiel : la **liste** des fichiers traverse dans les deux sens, ce sont les **octets** qui n'en ont qu'un.

**La cause, et elle tient dans l'asymétrie du canal.** Le canal ZyrDesk est une question par flux : le client demande, l'hôte répond, jamais l'inverse. Un hôte qui colle ne peut donc dire qu'il veut des octets que **dans une réponse**, et une réponse ne vient qu'à une question. C'est pour ça que la boucle qui porte les morceaux a, depuis le début, une troisième raison de parler en plus de « je colle » et « je dois un morceau » : « des fichiers sont copiés ici, l'autre pourrait vouloir les coller ». Son propre commentaire le disait mot pour mot.

**Ce qu'elle faisait.** Cette troisième raison ouvrait bien la boucle, puis la ligne d'après, pour chaque voie, refusait de parler à une voie à qui l'on n'avait rien à demander ni rien à donner. Le coup frappé à vide, qui est précisément le seul moment où l'autre bout peut ouvrir la bouche, n'était donc jamais frappé. L'hôte collait dans le vide et Windows attendait à zéro pour l'éternité.

**Et pourquoi l'autre sens marchait.** Coller sur le client, c'est le client qui demande. Il avait quelque chose à dire, donc il parlait, donc la conversation avait lieu. La moitié qui marchait et celle qui ne marchait pas étaient la même ligne, lue dans un sens ou dans l'autre.

**La correction.** La raison se lit une fois et pèse aux deux endroits, la boucle et chaque voie, au lieu d'être lue à un endroit et oubliée à l'autre. Un garde qui laisse passer et un second qui renvoie, c'est la forme que prend une panne qui ne ressemble à rien.

**Ce que ça ne change pas.** Rien du dialecte, rien du rythme : le coup à vide se frappe au pas du presse-papiers, quatre fois par seconde, et seulement tant que des fichiers sont posés sur ce presse-papiers-ci. Un morceau à la fois dans chaque sens, comme avant. La pile de correctifs reste à quatorze.

## D187. Un transfert appartient au coller, pas à la session (2026-09-12, pendant M6)

**Le relevé.** Quatre gigaoctets, quatre-vingts pour cent, puis « erreur non spécifiée » dans la fenêtre de copie de Windows. Et le journal, sous `tag:files`, donnait la suite exacte : treize mégaoctets par seconde pendant cinq minutes sans un accroc, puis, sept secondes après la dernière tranche, « ce qui arrivait s'en va avec la session ».

**C'était vrai à la lettre.** Quatre choses tenaient ensemble et s'arrêtaient ensemble : les octets déjà écrits, le dossier qui les reçoit, la place tenue sur le presse-papiers pour les fichiers d'en face, et Windows qui attend sa copie. Toutes les quatre partaient quatre secondes après la dernière question du presse-papiers, c'est-à-dire quatre secondes après que la voie se soit tue. Une liaison qui cligne ferme une voie et en ouvre une autre un instant plus tard ; à ce moment-là tout était déjà jeté.

**Ce qui décide est le dernier morceau reçu.** Pas la session, qui n'est qu'un des moyens par lesquels les octets arrivent. Tant qu'un coller est encore servi, tout ce qui le sert reste en place. Une session qui revient pendant ce temps-là n'est rien de plus que quelqu'un qui redemande, et le coller repart du morceau atteint : le transfert savait déjà reprendre là où il en était, puisqu'il tient pour chaque fichier ce qui en est écrit. Il n'y avait rien à ajouter, seulement quelque chose à cesser de détruire.

**Une seule patience pour les deux bouts.** Celle qu'on fait subir à Windows, lue de là plutôt que réécrite ici. Celui qui tient les octets et celui qui les attend doivent renoncer au même instant : plus court d'un côté, on jette un coller que l'autre sert encore ; plus long, on tient un presse-papiers pour une copie que Windows a déjà abandonnée.

**Ce que ça ne change pas.** Rien du rythme, rien du dialecte, rien de ce qui traverse. Une minute sans un octet reste une minute de trop et le coller s'arrête, en disant où il en était. La pile de correctifs reste à quatorze.

**Ce que ça ne dit toujours pas.** Pourquoi la voie s'est tue à ce moment-là. Le relevé trié sur les fichiers ne porte que les fichiers ; la réponse est sous les étiquettes de la voie et de la session, et c'est le prochain relevé qui la donnera.

## D188. Un mot seul est une étiquette, et la page dit lesquelles elle porte (2026-09-12, pendant M6)

**La demande.** « Retire le fait de devoir mettre `tag:`, juste on met le nom. Et faudrait pouvoir en mettre plusieurs séparés par un espace. Et en fonction des tags disponibles, un bouton pour simplement les cocher. »

**Un mot seul nomme une partie du produit.** C'est neuf demandes sur dix, donc c'est ce qui doit coûter le moins. `tag:clipboard` reste valable et veut dire exactement la même chose : ce qui a été appris pendant des semaines ne doit pas cesser de marcher du jour au lendemain.

**Plusieurs gardent l'une ou l'autre, et c'est forcé.** Une ligne porte une étiquette et jamais deux : les exiger toutes ne garderait rien, ce qui est exactement le contraire de ce que veut quelqu'un qui en tape deux. Tout le reste continue de s'additionner, si bien que `clipboard files -level:debug` est deux sujets à la fois sans les lignes de chasse.

**Ce qu'un mot nu ne peut plus faire, deux choses le font.** Chercher dans le texte se demande entre guillemets ou par `message:`. Et un mot qui porte un deux-points, comme une adresse ou une heure, ne peut pas être le nom d'une partie du produit : il se cherche donc dans la ligne, comme avant. Les guillemets deviennent ainsi ce qui distingue « ce texte » de « ce nom », ce qui est une raison de les taper au lieu d'une décoration.

**Les noms proposés viennent de la page, pas d'une liste.** Une liste tenue dans la fenêtre dériverait au premier module ajouté et proposerait des noms qu'aucune ligne ne porte. Alors c'est la machine qui tient les fichiers qui les relève en les lisant, avant le tri et non après, et qui les écrit dans l'entête de la page. La fenêtre les relit de là. Ça marche pour le journal d'en face sans que rien ne traverse en plus, et une page lue à l'oeil dit elle aussi ce qu'on peut lui demander.

**Une ligne sans nom répond à celui de son fichier.** Les moteurs écrivent leur journal à leur façon et n'en portent aucun ; sans ça, `session` ne serait proposable nulle part alors que c'est tout le journal du moteur client.

**Cochés plutôt que tapés.** Une rangée de noms au-dessus de la boîte, qui se replie toute seule selon la largeur du dialogue. Un clic ajoute le nom à ce qui est déjà écrit ou l'en retire, sans toucher au reste : cocher deux noms garde les deux sujets, et ce qu'on avait tapé à la main à côté reste où il était. Pas de bouton qui ouvre une liste : la liste tient sur deux rangées et un dialogue de plus serait un clic de plus pour rien.

**Et ce sont les lignes du journal qui paient cette place.** Vingt et un noms sur trois rangées ont fait grandir le dialogue jusqu'à lui faire dépasser la fenêtre, et « Copier » avec. La règle du dialogue était déjà écrite dans le code qui aiguille la molette, « le dialogue lui-même tient dans la fenêtre » : la rangée de noms se mesure donc avant que les lignes ne soient posées, et les lignes lui rendent exactement ce qu'elle prend. Jamais en dessous de quoi en lire quelques-unes ; et si un écran très bas déborde malgré tout, la molette sert d'abord à atteindre ce qui dépasse plutôt qu'à faire défiler le texte.

**Une mesure ne répond pas au clic.** Un dialogue est mesuré tout entier avant d'être dessiné, dans un coin qui n'est pas le sien, et cette passe-là inscrivait ses boutons parmi les choses cliquables. Personne ne s'en était aperçu parce que ces places tombaient sur le fond noirci ; y ajouter une rangée qui se mesure à sa vraie place aurait rendu les noms cliquables là où s'affichent les lignes. Ce qui est mesuré n'est pas posé, et ce qui n'est pas posé ne se clique pas.

**Ce que ça ne change pas.** Le dialecte ne bouge pas : l'entête est du texte dans une page qui en était déjà pleine. Une page venue d'une moitié plus ancienne du produit n'annonce aucun nom, la rangée ne s'affiche pas, et tout se tape comme avant. La pile de correctifs reste à quatorze.

## D189. Un refus se lit sur la carte, pas seulement dans le journal (2026-09-12, pendant M6)

**Le relevé.** « J'ai testé les gestes du pavé tactile : quand j'active sur la session, ça m'ouvre simplement les paramètres du pavé tactile de Windows, et c'est tout. Le bouton ne s'active pas, même si je reclique dessus. »

**L'interrupteur avait raison, et se taisait.** Windows répond lui-même aux gestes à trois et quatre doigts, et il ne les lâche que depuis une page de ses réglages, qu'aucun appel ne remplace : allumer l'interrupteur pendant que Windows les garde ferait agir chaque geste deux fois, une fois à chaque bout. Il refuse donc, et ouvre la page où la personne peut les rendre. Ce refus était écrit, en français, avec les sections à régler dans les mots de Windows. Il n'allait nulle part.

**Parce qu'une ligne rouge était restée dans une vue web supprimée.** Le menu du bouton flottant était une page web ; ZyrDesk le dessine lui-même depuis, et la ligne rouge qui portait les refus n'a pas été reprise. Le commentaire de la fonction le disait noir sur blanc, « un refus ne va qu'au journal tant que le menu de la vue web est encore là », et la vue web n'était plus là. Tout refus de ce menu était donc muet, pas seulement celui-ci : c'est simplement le seul qui refuse souvent, parce qu'il est le seul à refuser par conception.

**Une ligne du menu, qui ne coûte rien tant qu'il n'y a rien à dire.** Elle se replie sur la largeur de la carte, se mesure au dessin comme la largeur de la carte l'est déjà, et s'efface d'elle-même après vingt secondes : le temps d'aller lire la page de Windows qui vient de s'ouvrir, puisque c'est là que l'on part en la lisant. Un interrupteur qui ne bascule pas sans dire pourquoi est un interrupteur cassé, même quand il a parfaitement raison.

**Et de quoi chasser, sous une seule étiquette.** Les trois valeurs que Windows garde sont lues dans son registre, hors de tout ce que sa page montre : rien d'autre ne dit si ce qui a été réglé là-bas est bien ce qui est lu ici. Elles s'écrivent donc telles quelles, avec le clic de l'interrupteur, les doigts qui se posent et se lèvent, et chaque geste reconnu. En voix de chasse, donc absentes de la version finale, et sous `touchpad`, y compris pour ce qui se décide dans le menu : une chasse qui demanderait deux étiquettes pour un seul sujet serait une chasse à moitié faite.

## D190. ZyrDesk prend les gestes à Windows lui-même, et les lui rend (2026-09-12, pendant M6)

**Ce qui a été demandé.** « Ce comportement ne me convient pas, je ne veux pas avoir à désactiver sous Windows à chaque fois que je veux décider de faire transférer ces gestes ou non. Je veux uniquement à choisir dans le bouton flottant, et strictement rien d'autre à faire. » Et il a raison : aller régler trois menus déroulants sur une page de Windows chaque fois qu'on change d'avis sur l'endroit où vont ses doigts, c'est faire le travail du produit à sa place.

**Ce que [D189](#d189-un-refus-se-lit-sur-la-carte-pas-seulement-dans-le-journal-2026-09-12-pendant-m6) tenait pour acquis.** Que ces valeurs se lisent et ne s'écrivent pas, parce qu'un programme qui les écrit changerait ce que la page montre sans rien changer à ce que le pavé fait. C'était une affirmation, pas une vérification, et elle décidait de toute l'expérience de cet interrupteur.

**Alors elles s'écrivent.** Ce que la page de Windows écrit, sous les valeurs où elle le garde, suivi du message par lequel le système demande à être prévenu qu'un réglage de la personne a changé. Pris quand la lecture du pavé commence, rendus quand elle s'arrête, quelle qu'en soit la raison : les deux tiennent au même endroit, il n'y a donc aucun chemin par lequel ils resteraient pris.

**Ce que Windows avait est écrit sur disque avant qu'on y touche.** Ce que ceci défait survit au programme : une fenêtre tuée en tenant ces gestes laisserait le pavé de quelqu'un changé sans que rien sur la machine ne dise pourquoi ni ne sache le remettre. Le fichier est écrit d'abord et relu au démarrage suivant, si bien qu'une coupure de courant entre les deux ne peut que rendre ce qui a été pris, jamais l'inverse.

**Et c'est relu après coup.** Ce que le système fait d'un de ses réglages reste son affaire : si Windows n'a pas lâché malgré ce qui vient d'être écrit, tout est remis comme c'était, la page s'ouvre, et le refus est dit. Un interrupteur qui annoncerait avoir réussi sur un geste encore répondu aux deux bouts serait un interrupteur qui ment, et ce refus-là vaut mieux que ce mensonge.

**Le refus dit maintenant toute la page.** Trois valeurs nommées ne suffisaient pas : les noms que Windows écrit changent d'une de ses versions à l'autre, et un refus qui n'en nomme que trois ne se vérifie pas contre la page qu'on vient de régler à la main. La clé est donc lue en entier, chaque valeur avec son nombre, en voix ordinaire parce qu'un refus est ce que le produit dit de lui-même.

## D191. La chasse se décide au démarrage, pas à la compilation (2026-09-12, pendant M6)

**Le relevé.** « Je n'ai toujours pas de tag touchpad. » Et la ligne de version le disait : pas de mention de débogage, donc pas une ligne de chasse écrite. Réponse : « compile sans `--release` ». Réponse à la réponse, et elle ferme le sujet : `cargo build --release`, dans une ligne de commande tapée telle quelle depuis le premier jour.

**[D182](#d182-deux-voix-au-journal-et-une-seule-des-deux-survit-à-la-version-finale-2026-09-11-pendant-m6) reposait sur une supposition que rien dans le code ne pouvait montrer.** Que celui qui chasse dispose d'une compilation de chasse. C'est faux : on compile ce produit d'une seule façon, toujours la même, et une ligne que seule une seconde sorte de compilation écrit est une ligne qui n'est jamais là le soir où on la veut. La chasse coûtait alors une recompilation entière, une réinstallation et un après-midi, c'est-à-dire précisément ce dont personne ne dispose au moment où quelque chose ne marche pas.

**Alors c'est un fichier.** Posé à côté du journal qu'il remplit : présent, cet ordinateur écrit les lignes de chasse ; absent, il ne les écrit pas. Rien à recompiler, rien à passer en argument, le même binaire dans les deux cas, et la ligne de version dit dans lequel des deux états il est.

**Ce que D182 gardait est gardé.** Une ligne de chasse ne prend toujours pas la ligne mais de quoi la faire, donc tant que personne ne chasse les mots ne sont pas assemblés : le coût reste nul, il est simplement décidé une fois au démarrage plutôt qu'une fois à la compilation. Et le tri sait toujours les demander par `level:debug`.

**Une leçon plus large que ce fichier.** Un outil de diagnostic qui demande autre chose que ce que la personne fait déjà n'est pas un outil de diagnostic. Le nôtre demandait une compilation différente ; il n'a donc jamais servi une seule fois, y compris pendant les trois soirées où il aurait tout changé.

**Et la leçon s'appliquait encore deux fois de trop.** D'abord un fichier à poser à la main, ce qui est la même corvée autrement épelée. Puis un bouton dans l'écran du journal, ce qui est encore un geste de plus. « Retire-moi ce bouton qui ne sert à rien, tout le debug tu le fous dans le log que je copierai, point. »

**Il a raison, et la garde entière est retirée.** Tout est écrit, toujours. Ce que les deux voix décident n'est plus si une ligne existe mais comment on la retrouve : le tri les sépare après coup, par la lettre que chaque ligne porte, et `-level:debug` laisse la plomberie de côté sans que rien n'ait eu à être décidé d'avance. Le bruit que D182 voulait éviter est arrêté par le tri, qui n'existait pas encore quand D182 a été écrit. Il n'y a plus ni fichier, ni bouton, ni compilation à part.

**Ce qui est perdu, et c'est peu.** Une ligne de chasse coûte maintenant son `format!` même quand personne ne la lira. Elles sont rares et bornées ; et le prix de l'autre arrangement était trois soirées à chercher une ligne qui n'était jamais écrite.

## D192. Les rapports du pavé s'écrivent tels quels plutôt que d'être supposés (2026-09-12, pendant M6)

**Deux suppositions, deux erreurs.** Les gestes à trois doigts ne sont jamais reconnus. D'abord j'ai cru que ce pavé tenait tous ses doigts dans un seul rapport, et chaque trame était rendue avec un doigt de trop ou de moins. Puis j'ai cru savoir comment il découpe une trame entre plusieurs rapports, et la correction n'a rien changé : le journal montre toujours les mêmes 3, 1, 2, 3 qui se suivent, toujours 774 trames à trois doigts pour zéro geste.

**Une troisième supposition n'a aucune raison d'être meilleure.** Ce qui manque n'est pas une idée de plus sur la façon dont ce matériel parle, c'est ce qu'il dit. Les quarante premiers rapports d'une lecture sont donc recopiés au journal tels quels, en octets, avec à côté ce que l'analyseur du système en tire : le nombre de doigts que le rapport annonce, les emplacements qu'il reconnaît comme posés et où, puis l'état de la trame après coup.

**Écrits avant que la trame soit rendue, pas après.** Un rapport qui ne finit pas une trame ne rend rien, et ce sont précisément ceux-là qui disent comment elle est découpée : ne garder que les trames entières, c'était encore regarder le résultat de la supposition plutôt que la matière.

**Bornés à quarante, et remis à zéro à chaque lecture.** Assez pour une main qui se pose, glisse et se relève ; le pavé en envoie une centaine par seconde, et un journal qui les prendrait tous ne se lirait pas.

**Et la description du pavé, une fois.** Combien d'emplacements de doigt il déclare et sur quelles règles il compte : c'est ce nombre qui décide s'il découpe ses trames ou non, et il n'avait jamais été écrit nulle part.

**Ce que cela coûte et ce que cela vaut.** Quelques dizaines de lignes au début de chaque lecture, sous `touchpad` comme le reste. En face : trois tentatives à l'aveugle, chacune payée d'une compilation, d'une réinstallation et d'une soirée.

## D193. Le pavé envoie un doigt par rapport, et chaque rapport deux fois (2026-09-12, pendant M6)

**Ce que les octets ont dit.** Cinq emplacements de doigt, un rapport de trente octets, et dedans : un identifiant de rapport, cinq contacts de cinq octets, l'instant de la mesure, le nombre de contacts, le bouton. Avec un doigt posé, le premier emplacement est rempli et les quatre autres sont à zéro, le nombre annoncé est un. Et surtout, la moitié des rapports arrivent deux fois, octet pour octet, même instant de mesure compris.

**Ce que cela démontre.** Si ce pavé tenait toute une trame dans un rapport, chacun annoncerait trois et porterait trois contacts, et l'assemblage aurait rendu trois doigts à chaque fois, doublon ou pas. Il rendait 3, puis 1, puis 1. Donc le pavé envoie un contact par rapport, et le doublon casse l'assemblage : le dernier rapport d'une trame, livré une seconde fois alors que la trame est déjà rendue, était pris pour une trame à lui tout seul, d'un doigt, là où ce doigt se trouvait. Un tiers des trames à trois doigts, deux tiers à un seul, exactement ce que le compteur disait : 777 sur 2225.

**Le protocole a de quoi s'en sortir, et il n'était pas lu.** Chaque contact porte un identifiant que le pavé lui garde tant qu'il reste posé. C'est fait pour ça : distinguer les contacts d'une même trame. Le code s'en servait pour reconnaître les emplacements et n'en lisait jamais la valeur. Maintenant une trame ne prend chaque identifiant qu'une fois, et un rapport qui n'annonce rien alors qu'aucune trame n'est ouverte ne compte pas.

**Et la main qui se lève n'était jamais vue.** Pas un seul « zéro doigt » en vingt secondes de relevé, alors que la main s'est levée dix fois. Un appui ne se décide qu'à la levée : aucun appui à trois doigts ne pouvait donc être reconnu, quand bien même le compte aurait été juste. Le pavé nomme un doigt une dernière fois en disant qu'il ne touche plus, et le nombre qu'il annonce le compte encore ; attendre ce nombre en ne comptant que les doigts qui touchent, c'était attendre une trame qui n'arriverait jamais. Ce qui dit que le pavé est vide n'est donc pas le nombre annoncé mais le fait qu'aucun contact ne touche.

**La chasse reste, et vise mieux.** Les rapports bruts sont toujours recopiés, mais plus à partir du premier : à partir du premier qui met plus d'un doigt en jeu. Les quarante premiers d'une lecture étaient ceux d'un curseur qu'on déplace, et ils ont coûté un aller-retour pour ne montrer que ce qu'on savait déjà. Ils partiront quand les gestes marcheront.

## D194. Un balayage fait dix pour cent du pavé, pas vingt (2026-09-12, pendant M6)

**Ce que la correction précédente a vraiment réparé.** L'appui à trois doigts marche. Les trames sont justes, le relevé le montre rapport par rapport : trois contacts annoncés, trois contacts lus, à chaque fois. Mais [D193](#d193-le-pavé-envoie-un-doigt-par-rapport-et-chaque-rapport-deux-fois-2026-09-12-pendant-m6) attribuait le 3 puis 1 puis 1 aux rapports livrés en double, et c'est faux.

**Ce qui se passait vraiment.** Ce pavé tient ses cinq doigts dans un seul rapport, il ne découpe rien du tout. Le 3 puis 1 puis 1 n'était pas une trame coupée en morceaux : c'était la main qui se posait et se relevait plusieurs fois, la levée n'étant jamais rapportée. Sans levée, l'état restait « posé » depuis le tout premier contact, avec un point de départ vieux de plusieurs minutes ; le voir ne plus bouger m'a fait lire une oscillation là où il n'y avait qu'un zéro manquant. Les doublons sont bien réels, et sans conséquence pour un pavé qui ne découpe pas. Ce qui a tout réparé est la levée, rien d'autre.

**Et j'ai pris un symptôme pour une cause, encore.** Trois fois de suite sur ce seul sujet. Ce qui a fini par trancher n'est aucun raisonnement mais les octets recopiés tels quels, qui ont montré en une ligne ce que trois hypothèses n'avaient pas trouvé.

**Ce qui reste, et qui se mesure.** Le glissement ne se déclenchait pas parce qu'il demandait un cinquième de pavé. Quatre balayages à trois doigts vraiment faits ont parcouru 82, 128, 175 et 237 millièmes : le seuil n'en laissait passer aucun. Trois doigts côte à côte prennent déjà un quart de la largeur, ce qui reste à parcourir est court, et demander vingt pour cent était demander un geste que personne ne fait. Le cran passe à un dixième, largement au-dessus de l'immobilité tolérée pour un appui, et un test le tient à la distance mesurée.

**La distance parcourue se note maintenant en deux.** De côté d'une part, de haut en bas de l'autre. Une seule distance disait que la main était allée quelque part sans dire où, et ne permettait pas de distinguer un balayage trop court d'un balayage parti en biais, qui est justement la question quand un geste n'est pas reconnu.

**Les rapports bruts partent.** Ils ont répondu, la question est close, et le journal n'a pas à garder l'échafaudage.

## D195. Le cran d'un balayage se mesure, il ne se choisit pas (2026-09-12, pendant M6)

**Ce que les deux directions séparées ont montré.** Trois touchers à trois doigts dans le relevé. Le premier : 76 millièmes en travers, 11 de haut en bas, un vrai balayage de côté. Les deux autres : 24 en travers pour 250 de haut en bas, et 10 pour 175, c'est-à-dire des gestes verticaux et pas des balayages du tout. Aucun des trois n'a donc jamais approché le cran demandé, et le refus n'a jamais rien eu à voir avec le sens : c'était la distance, dans les trois cas.

**Ce que [D194](#d194-un-balayage-fait-dix-pour-cent-du-pavé-pas-vingt-2026-09-12-pendant-m6) avait mal lu.** Les 82, 128, 175 et 237 millièmes sur lesquels le cran avait été ramené à un dixième étaient une distance unique, le plus grand écart quelle que soit la direction. Trois de ces quatre chiffres étaient donc verticaux, et régler un seuil horizontal dessus revenait à le régler sur des gestes qui n'étaient pas des balayages. Un dixième de pavé était encore au-dessus du seul balayage réel du relevé.

**Le cran est maintenant celui d'un vrai balayage.** Six pour cent du pavé, sous les 76 millièmes mesurés et une fois et demie l'immobilité tolérée pour un appui : en dessous de quatre pour cent c'est un appui, au-dessus de six c'est un balayage, et entre les deux rien ne part. Un test tient cette distance à la valeur mesurée pour qu'elle ne remonte pas toute seule.

**Et la fin d'un toucher s'écrit avec son début.** Le plus grand écart ne dit pas si la main est restée là où elle est allée. Une main qui roule en se posant s'écarte et revient ; une main qui balaye s'écarte et reste. Écrits de la même façon, ces deux-là sont impossibles à distinguer, et c'est exactement la question posée par les 250 millièmes verticaux d'un toucher de deux cents millisecondes.

## D196. Le sélecteur de fenêtres reste ouvert tant que la main glisse (2026-09-12, pendant M6)

**Le geste part, et il ne sert à rien.** Dix glissements reconnus sur le relevé, et ce que la personne voit est un sélecteur de fenêtres qui clignote sans arriver nulle part.

**Pourquoi.** Chaque cran tapait un Alt+Tab entier, touche enfoncée et relâchée. Un Alt+Tab tapé entier va à la dernière fenêtre utilisée ; un deuxième revient d'où l'on vient. Deux crans dans le même balayage font donc un aller-retour, et le sélecteur apparaît et disparaît à chaque fois au lieu de rester ouvert. C'est un geste qui marche mécaniquement et qui ne fait rien de ce qu'on lui demande.

**Alt reste donc enfoncé pour toute la durée du glissement.** Il descend au premier cran, chaque cran suivant n'envoie plus que Tab, et il remonte quand la main s'en va. C'est exactement ce que fait une main qui enchaîne des Tab au clavier, et ce que fait le geste de Windows lui-même : le sélecteur reste ouvert, chaque cran avance le choix, la levée valide.

**Une touche laissée enfoncée est la pire chose que ce programme puisse abandonner derrière lui.** Il n'y a que trois façons de sortir d'un glissement : la main qui part, un quatrième doigt qui arrive, un cinquième. Les trois disent maintenant la fin du glissement, l'arrêt de la lecture du pavé la dit aussi quelle qu'en soit la raison, et la rendre quand elle n'est pas tenue ne coûte rien. Un test tient les trois sorties.

**Et cette fin n'est pas comptée comme un geste.** C'est le même qui se termine : annoncée, elle doublerait chaque glissement dans le compte comme dans le journal. Elle s'écrit en voix de chasse, parce que c'est elle qui rend la touche.

## D197. Le pavé emmène le clavier avec lui (2026-09-12, pendant M6)

**Le geste marche et change la mauvaise fenêtre.** Le balayage est reconnu, le sélecteur reste ouvert, le choix se fait ; sur cet ordinateur-ci et non sur celui d'en face.

**Ce n'était pas un défaut, c'était un autre interrupteur.** Un glissement à trois doigts est un Alt+Tab tapé ici, et Windows garde Alt+Tab pour lui : le seul moment où il traverse est celui où le moteur prend les touches système, c'est-à-dire la ligne « Clavier » sur « Immersif ». Sur « Partagé », l'Alt+Tab reste ici, et c'est exactement ce que cette ligne-là promet. Le code le savait déjà et l'écrivait au journal, sous une étiquette que personne ne lit au moment où il faudrait.

**Une phrase au journal n'est pas un outil.** C'est la même leçon que [D191](#d191-la-chasse-se-décide-au-démarrage-pas-à-la-compilation-2026-09-12-pendant-m6) : un avertissement qui demande d'aller le chercher ailleurs que là où l'on regarde n'a jamais servi une seule fois.

**Alors le pavé emmène le clavier.** Donner le pavé à la session lui donne aussi les touches système, et le lui reprendre les rend. C'est le même contrat que [D190](#d190-zyrdesk-prend-les-gestes-à-windows-lui-même-et-les-lui-rend-2026-09-12-pendant-m6) pour les gestes que Windows répondait lui-même : cet interrupteur prend ce dont il a besoin et le rend. Ce qui avait été demandé est un seul interrupteur et strictement rien d'autre à faire ; deux interrupteurs dont l'un ne tient sa promesse que si l'autre est mis, c'est exactement ce qui avait été refusé.

**Rien n'est caché.** La ligne « Clavier » de la carte se relit après chaque bascule et montre le nouveau côté aussitôt, et le journal dit ce qui a été pris et ce qui a été rendu.

**Et rien n'est repris à personne.** Un clavier que la personne a mis sur la session elle-même n'a pas été pris ici et n'est donc pas rendu ici. Il n'y a que ce que cet interrupteur a jeté qui revienne avec lui.

## D198. Rien ne tient une touche enfoncée, et [D196](#d196-le-sélecteur-de-fenêtres-reste-ouvert-tant-que-la-main-glisse-2026-09-12-pendant-m6) et [D197](#d197-le-pavé-emmène-le-clavier-avec-lui-2026-09-12-pendant-m6) sont annulées (2026-09-12, pendant M6)

**Ce qui est arrivé.** Touche Windows bloquée en position enfoncée, tout ce qui se tape ensuite ouvre un raccourci. Pour la deuxième fois de la journée, une touche coincée sur cette machine.

**Où, exactement.** Sur l'ordinateur d'en face, à l'intérieur de la session, et non sur le clavier qu'on a sous les doigts. Le pavé n'a pas servi de cette session-là, une souris était branchée ; aucun geste n'est donc en cause.

**Ce que le moteur écrit.** Côté touches système, il prend une touche à l'aller, l'envoie à l'ordinateur d'en face et l'avale ici. Son compteur dit quatre appuis portés là-bas pour trois relâchements, et qu'il tenait encore la touche Windows gauche au moment de la dernière ligne. Puis le lien de commande est tombé avant la fin propre de la session. La touche est restée enfoncée là-bas. Le chemin est celui que l'interrupteur « Clavier » ouvre, mis sur « Immersif ».

**Et D197 mettait cet interrupteur toute seule.** Jeter automatiquement celui-là, c'était infliger ce défaut à chaque fois que quelqu'un donne le pavé à la session, sans qu'il l'ait demandé ni sache pourquoi. Annulée tant que ce chemin peut laisser une touche derrière lui.

**D196 est annulée aussi, et pas parce qu'elle est coupable.** Elle n'a pas tourné ce soir-là. Elle tenait Alt enfoncé entre deux trames, ce qui est la seule chose de ce genre que ce programme ait jamais faite, et un maintien pareil serait resté derrière lui de la même façon le jour où le lien tombe au mauvais moment. C'est une deuxième touche qui peut se coincer ajoutée pendant qu'on cherche pourquoi la première se coince. Le balayage retourne donc à un Alt+Tab entier, qui clignote et qui ne va nulle part, en attendant mieux.

**La règle qui reste.** Ce programme ne laisse aucune touche enfoncée entre deux événements, quelles que soient les précautions prises autour. Une touche coincée se paie en mots de passe perdus et en après-midi entiers, et rien de ce qu'un geste apporte ne vaut ce prix-là.

**Ce qui reste à réparer, et ce n'est pas ici.** Le moteur rend bien ce qu'il tient quand le clavier s'en va, mais il le rend en posant un événement dans la file du jeu d'outils, qui n'est plus vidée quand la session se termine, et sur un lien qui vient de tomber. Il n'y a donc pas de dernier recours : ce qui est parti à l'aller ne revient pas toujours. C'est dans le moteur client, et de l'autre côté aussi, ce qui demande de recompiler les deux.

## D199. Les deux voyants perdent leur ombre, grandissent, et disent pourquoi (2026-09-14, pendant M6)

**L'ombre portée faisait le contraire de ce qu'on lui demandait.** Elle était là pour donner un bord à un rond sombre posé sur un fond sombre. Mais ces pastilles flottent sur le bureau d'un autre ordinateur, qui n'est pas toujours sombre : sur un fond clair, l'ombre devient une tache grise et floue autour de chaque pastille, et c'est la première chose qu'on voit. Le trait qui les cerne, lui, se voit sur les deux fonds et suffit. L'ombre part.

**Leur taille se règle sur le bouton flottant, pas dans l'absolu.** Vingt-huit pixels avaient été choisis pour qu'on ne prenne pas une pastille pour un second bouton. C'était se garder d'un risque qui n'existe pas : elles sont dans le coin opposé, elles ne se cliquent pas, et rien ne les confond. Ce qu'elles étaient vraiment, c'était trop petites pour se lire, celle de l'image portant deux écrans dont un seul est allumé. Elles passent à quarante, soit un dixième de moins que le bouton : assez près pour appartenir à la même famille, assez loin pour qu'on ne les confonde pas.

**Et elles disent maintenant pourquoi.** Un voyant qui s'allume sans rien expliquer est un voyant qu'on finit par ignorer, ce que cette page disait déjà en envoyant la raison au journal. Le journal est le bon endroit pour la garder et le mauvais pour la lire au moment où la pastille s'allume. La main posée dessus ouvre donc une bulle sous elle, avec la phrase que le journal reçoit, mot pour mot : rien n'est écrit deux fois.

**La main est lue, jamais prise.** Cette fenêtre laisse tout passer, clics compris, parce que le coin où elle se pose appartient à l'ordinateur d'en face et qu'une main qui vise son menu Démarrer ne doit pas tomber sur un voyant. Prendre la souris pour savoir où elle est aurait coûté exactement ce qu'on avait refusé de coûter. Demander au système où est le curseur, à chaque tour d'une veille qui tourne déjà, ne prend rien à personne.

**Une phrase même quand tout va bien.** Ces pastilles se tiennent à l'écran sur demande, éteintes. Une bulle vide sous une pastille éteinte laisserait croire que la question n'a pas de réponse, alors que la réponse est que tout va bien.

**La fenêtre est taillée pour la bulle dès le départ.** L'agrandir à l'arrivée de la main se verrait, et ce qui n'est pas dessiné ne coûte qu'au compositeur, lequel ne mêle cette fenêtre que lorsqu'une pastille est déjà là.

## D200. Les dessins des voyants sont redessinés, pas seulement rhabillés (2026-09-14, pendant M6)

**Le lien n'était pas symétrique, et c'était mesurable.** Ses trois arcs avaient chacun leur centre, à dix-neuf et neuf centièmes, dix-neuf et trente et un, dix-neuf et soixante-quatorze, et le point du bas un quatrième à vingt et un. Trois arcs qui ne tournent pas autour du même point laissent des jours qui ne se ressemblent pas : un et quarante-six sous le plus petit, trois et soixante-trois puis trois et quatre-vingt-douze au-dessus. C'est ce qu'on voit sans savoir le nommer, le petit arc collé au point pendant que les deux autres respirent. Et l'encre entière était posée un point huit trop bas dans son repère, donc décentrée dans la pastille.

**Un seul centre, un seul angle, un seul écart.** Les trois arcs et le point tournent maintenant autour de douze et trente centièmes, ouverts du même angle, de rayons cinq et un, neuf et trois, treize et demi. Le jour vaut deux et quatre partout, et l'encre est centrée. Ce n'est pas un autre dessin, c'est le même redressé : aucune icône du produit ne change de sens.

**Deux contours entiers qui se traversent font une tache.** Les deux ordinateurs de la marque se croisaient : quatre traits dans un carré de deux unités de haut, ce qui à vingt-six pixels ne se lit plus comme deux écrans. Celui d'en face devient un contour ouvert qui s'arrête là où celui de devant commence. Ouvert plutôt que rempli d'un aplat, parce qu'un aplat devrait connaître la couleur de ce qu'il y a dessous, et qu'il n'y en a pas une seule : ces pastilles flottent sur le bureau d'un autre ordinateur. Un contour qui s'arrête dit « derrière » sans rien demander à personne.

**Celui qu'on n'allume jamais seul reste celui qu'on n'allume jamais seul.** Le contour ouvert ne se tient pas debout tout seul, et c'est sans conséquence : il n'est dessiné que par-dessus la paire, pour rallumer l'ordinateur qui coince. C'est la paire qui remet ce qui lui manque, et c'est le seul usage qu'il ait jamais eu.

**L'état passe du dessin à l'anneau.** La pastille perd son trait d'un point et prend un anneau de deux, qui porte la couleur : sombre quand elle n'a rien à dire, couleur d'alerte quand elle en a. Un cheveu clair est posé juste dehors. Les deux sont là pour deux fonds différents : l'anneau se détache d'un bureau clair, le cheveu d'un bureau noir, et un seul des deux se voit à la fois. C'est pour ça qu'il en faut deux.

**Ce qui permet à la pastille de l'image de dire lequel des deux.** L'anneau dit qu'il y a un problème, le dessin dit où : les deux écrans restent en sourdine et seul celui qui coince passe en couleur. Séparer les deux rôles est ce qui rend les deux lisibles en même temps, là où une pastille dont tout devient orange ne dit plus que la moitié.

## D201. Un geste du pavé donne le clavier à l'image avant de taper (2026-09-14, pendant M6)

**Le geste était reconnu depuis le début, et il était tapé.** Le journal du 14 septembre le dit trois fois : « geste reconnu : trois doigts vers la droite », sans refus derrière, donc `SendInput` a bien envoyé Alt+Tab. Et pourtant le sélecteur de tâches qui s'ouvrait était celui de cet ordinateur-ci. Les deux lignes suivantes disent pourquoi, et elles disent la même chose de deux côtés : ici « le premier plan passe à ZyrDesk » à l'instant du geste, et là-bas, dans le moteur, `passed: 0 switch off, 0 the window says the keyboard left it, 2 the system names another window` avec `ours 0x110a2c, last elsewhere: focus 0x206aa`.

**Le compteur du moteur le dit par ce qu'il ne compte pas.** Deux touches passées pour trois Alt+Tab, soit douze frappes : le moteur n'en a pour ainsi dire vu aucune. Son crochet se pose quand son image prend le clavier et se retire quand elle le perd (« hook laid 10 times over 10 comings of the keyboard »). Une frappe envoyée pendant que le clavier est ailleurs n'est pas refusée par le crochet, elle ne le rencontre jamais.

**Ce que le chemin du menu faisait déjà et que celui du geste ne faisait pas.** Les raccourcis du menu passent par `hand_over_and_type`, qui donne le clavier à l'image, vérifie qu'il y est arrivé, et tape seulement ensuite. Le geste, lui, appelait `the_window_after` tout droit. Le commentaire de cette fonction demandait pourtant exactement cette condition depuis qu'elle est écrite : « it needs the same thing of the session: the keyboard has to belong to it ». Personne ne la remplissait.

**Donner le clavier ne se fait pas depuis n'importe quel fil.** C'est ce qui explique que la faute ait tenu : le pavé est lu sur un fil à lui, et donner le clavier à la fenêtre d'un autre programme n'est possible que depuis celui dont l'entrée a été jointe à la sienne, c'est-à-dire celui qui dessine. Le geste saute donc sur ce fil, comme le menu, et y fait les deux choses dans l'ordre.

**Le clic, lui, ne bouge pas.** Un clic va où le pointeur est posé et ne demande rien au clavier : il part toujours du fil qui lit le pavé. C'est aussi le seul des trois gestes qui a toujours fonctionné, ce qui était déjà l'indice.

**Ce que cela ne change pas.** Le glissement reste un Alt+Tab tapé sur cet ordinateur-ci, et la ligne « Clavier » du menu décide toujours s'il traverse : sur « Partagé », le moteur ne reprend pas les touches système et le geste change de fenêtre ici. Le produit le dit déjà au moment où l'on allume les gestes, et cette décision ne touche pas à cette règle.

## D202. Un geste du pavé ne passe plus par le clavier de cet ordinateur (2026-09-14, pendant M6)

**[D201](#d201-un-geste-du-pavé-donne-le-clavier-à-limage-avant-de-taper-2026-09-14-pendant-m6) réparait la dernière marche d'un escalier qui n'aurait pas dû exister.** Le chemin d'un glissement à trois doigts comptait cinq maillons : ZyrDesk lit le pavé, reconnaît le geste, tape Alt+Tab sur le clavier de cet ordinateur-ci, le crochet du moteur le reprend à Windows, le moteur l'envoie à l'ordinateur d'en face. Deux de ces maillons ne nous appartiennent pas, et les deux ont une condition : Windows garde Alt+Tab pour lui, et le crochet n'est posé que tant que l'image tient le clavier. Donner le clavier à l'image avant de taper remplit la seconde ; elle reste une condition, sur un geste qui ne devrait en avoir aucune.

**Un geste du pavé n'a rien à voir avec les fenêtres de cet ordinateur-ci.** La personne a donné son pavé à la session par la ligne « Pavé tactile » du menu. Ce qu'elle a demandé doit arriver, quelle que soit la fenêtre qui se trouve devant et quel que soit l'état de la ligne « Clavier », laquelle parle d'autre chose : des touches que sa main presse, pas des gestes que le produit lit lui-même.

**Le moteur presse la vraie touche là-bas.** Trois raccourcis à nous, Ctrl+Alt+Maj+N, +B et +P, que Windows ne garde pas et qui arrivent à la fenêtre du moteur comme n'importe quelle frappe. Le moteur y répond en écrivant Alt+Tab, Alt+Maj+Tab ou la touche lecture/pause directement dans le flux d'entrée de la session. Plus de crochet, plus de touches système reprises, plus de Windows à contourner : l'escalier passe de cinq marches à trois.

**Ce que le journal prouvait des deux moitiés séparément.** Le compteur du moteur disait deux touches vues pour douze envoyées : non pas un refus, une absence, le crochet n'ayant pas été là. Et dans le même journal, Ctrl+Alt+Maj+K arrivait au moteur et y basculait l'interrupteur. Le chemin choisi est donc celui dont on avait la preuve qu'il fonctionne, et il laisse une seule condition au lieu de trois : la fenêtre du moteur doit recevoir la frappe, ce dont `hand_over_and_type` s'assure déjà pour tous les raccourcis du menu.

**Les touches sont rendues avant d'écrire.** Les trois modificateurs qui ont porté le raccourci sont partis là-bas comme enfoncés avant que le moteur ne reconnaisse la combinaison. Sans les rendre, l'ordinateur d'en face recevrait Ctrl+Alt+Maj+Tab. Le moteur fait ce que fait déjà son collage de texte, pour la même raison, et relâche Alt en dernier : rien ne reste enfoncé sur la machine de quelqu'un d'autre.

**Le clic à trois doigts ne bouge pas.** Il va là où le pointeur est posé et n'a jamais rien demandé au clavier. C'était aussi le seul des trois gestes qui fonctionnait, ce qui était l'indice depuis le début.

**Ce qui est parti avec.** Les deux fonctions qui tapaient Alt+Tab et la touche lecture ici, et avec elles la moitié du petit type qui disait si une touche s'envoie par sa place ou par son nom : plus rien ne s'envoie par son nom, l'unique clé qui le demandait étant maintenant pressée là-bas.

## D203. Le raccourci d'un geste se dit à l'arrivée, et quitte la lettre N (2026-09-14, pendant M6)

**Vingt et un gestes, pas une ligne du moteur.** Le journal du 14 septembre au soir dit tout ce que ZyrDesk a fait : vingt et un gestes reconnus, aucun refus, donc le lecteur trouvé, le clavier donné à l'image et la frappe partie vingt et une fois. Le moteur, lui, dit qu'il a bien pris le clavier à chaque fois, et ne dit rien d'autre. Le raccourci n'a jamais atteint la fonction qui lui répond.

**Deux choses se lisent pareil de loin.** Un raccourci qui n'arrive pas et un raccourci qui arrive sans être reconnu laissent le même silence. Le moteur écrit donc maintenant une ligne pour chaque frappe portant Ctrl+Alt+Maj, avec le nom et la place que sa boîte à outils y a lus, et une autre quand aucun des siens n'y répond. Le mot « touchpad » est dans les deux, parce que rien d'autre n'envoie ces combinaisons et parce que c'est sous ce tri-là qu'on les cherchera.

**La lettre N était prise à l'autre bout.** Le moteur hôte garde Ctrl+Alt+Maj+N pour lui, pour montrer et cacher le pointeur qu'il dessine, et l'avale au lieu de la presser. Ce n'est pas ce qui fait le silence décrit plus haut, qui se produit avant, sur cet ordinateur-ci ; c'est une collision réelle quand même, et une lettre prise aux deux bouts est un geste qui fait autre chose sur l'ordinateur d'en face. Elle passe à O.

**Trois lettres choisies pour leur place et non pour leur sens.** O, B et P occupent la même place sur un clavier azerty que sur un qwerty. C'est ce qui permet de les envoyer par leur place, comme tout ce que ce programme tape ; W, qui aurait été le mnémonique de « window », ne l'aurait pas permis, et le nom que la boîte à outils lit à cet endroit-là sur un azerty est déjà celui d'une autre combinaison du moteur.

**Le garde-fou qui manquait.** L'essai qui vérifie que chaque entrée du menu nomme un raccourci auquel le moteur répond ne couvrait pas les trois des gestes, alors que son commentaire dit précisément pourquoi il existe : changer une lettre sans changer le moteur fait taper une combinaison qui ne fait rien, ou pire, une autre que celle voulue. C'est exactement le risque qui vient d'être couru. Les trois y sont.

## D204. Ce que Windows tient, il ne le lâche pas parce qu'on l'écrit (2026-09-14, pendant M6)

**Le geste agissait aux deux bouts, et c'est le produit qui l'avait prévu.** Le commentaire de l'interrupteur du pavé le dit depuis qu'il est écrit : Windows ne lâche ces gestes que depuis sa propre page de réglages, aucun appel ne le change, et écrire la valeur change ce que la page montre sans rien changer à ce que le pavé fait. Il ajoute ce qui arriverait si on passait outre, mot pour mot : « le geste agirait deux fois, une fois à chaque bout ». Une version plus récente a ajouté l'écriture de la valeur en supposant que `WM_SETTINGCHANGE` suffirait, sans toucher à ce commentaire. Il a fallu quatre essais pour revenir à ce qu'il disait.

**Et c'est ce qui masquait tout le reste.** Windows ouvrait son sélecteur de tâches sur l'ordinateur de la personne au moment du geste, donc le premier plan passait au sélecteur, donc la frappe que ZyrDesk envoyait ensuite n'atteignait plus la fenêtre du moteur. Le moteur ne voyait rien et son silence se lisait comme un défaut à lui. La seule preuve possible était ailleurs : le glissement continuait à changer les fenêtres de cet ordinateur-ci alors que plus une ligne de ce programme ne tape Alt+Tab.

**La conclusion honnête, pour l'instant.** La personne doit mettre « Balayages à trois doigts » sur « Rien » dans la page de Windows. C'est ce que le produit voulait éviter et il n'y arrive pas par un appel. Ce qui reste à faire est de le lui dire au lieu de la laisser croire que l'interrupteur a suffi.

**Le sélecteur de fenêtres reste maintenant ouvert pendant le glissement.** Une fois le geste passé, il manquait l'essentiel de ce qu'il sert à faire : chaque cran pressait et relâchait Alt, donc la liste des fenêtres de l'ordinateur d'en face s'ouvrait et se refermait trop vite pour être lue, et on changeait de fenêtre sans voir laquelle arrivait. Une main ne fait pas autrement : elle tient Alt et tape Tab, et c'est le relâchement d'Alt qui choisit. Le moteur tient donc cet Alt d'un cran à l'autre, et un quatrième raccourci lui dit que la main a quitté le pavé.

**Pourquoi ceci n'est pas [D196](#d196-le-sélecteur-de-fenêtres-reste-ouvert-tant-que-la-main-glisse-2026-09-12-pendant-m6), annulée pour la même idée.** Ce jour-là, c'était ZyrDesk qui tenait Alt enfoncé sur l'ordinateur de la personne, et une touche restée enfoncée là est une machine inutilisable. Ici, l'Alt est tenu sur l'ordinateur d'en face, par le moteur, dans un flux qu'il vide déjà à la perte du clavier et à la fin de la session. Il est rangé dans la liste des touches tenues, et non à côté, précisément pour que ces deux-là le rendent ; et la lecture du pavé dit la fin du glissement avant de s'arrêter, quelle qu'en soit la raison. Trois choses le rendent, là où D196 n'en avait aucune.

## D205. ZyrDesk reprend à Windows les touches de ses propres gestes (2026-09-14, pendant M6)

**Demander à la personne d'aller éteindre trois listes déroulantes avant chaque session, c'est lui faire faire le travail du produit.** [D204](#d204-ce-que-windows-tient-il-ne-le-lâche-pas-parce-quon-lécrit-2026-09-14-pendant-m6) constatait que Windows ne lâche pas un geste du pavé parce qu'on écrit sa valeur, et s'arrêtait là, en concluant qu'il fallait le dire à la personne. Ce n'est pas une conclusion, c'est un abandon : un interrupteur qui demande d'aller en actionner trois autres ailleurs n'est pas un interrupteur.

**Ce que le pilote fabrique est une frappe, et une frappe se reprend.** Windows répond au glissement à trois doigts par Alt+Tab, ce qui passe par le clavier de la machine comme n'importe quelle frappe. Un crochet de bas niveau est posé en même temps que la lecture du pavé, et il ne les laisse pas passer. C'est la seule interception possible depuis un programme, et elle n'a rien d'un contournement : ce n'est pas une valeur devinée ni une minuterie, c'est la frappe elle-même, prise là où elle passe.

**La condition ne peut pas se tromper.** Rien n'est repris à personne sauf quand une main tient trois doigts sur le pavé, ce que ce programme sait parce qu'il lit les rapports du pavé cent fois par seconde. Personne ne tape Alt+Tab au clavier dans cette position-là. Hors de cette position, le crochet rend tout ce qu'il voit.

**Et ce programme ne se reprend pas lui-même.** Les frappes qu'il envoie passent devant ce crochet comme les autres : elles portent donc sa marque, dans le champ que le système réserve à qui les injecte. Sans elle, le raccourci du geste serait avalé au moment même où il part, et le geste n'arriverait nulle part.

**Les valeurs de la page sont écrites quand même.** Non pour qu'elles agissent, elles n'agissent pas, mais pour que la page de Windows soit d'accord avec ce qui se passe, et pour qu'une ouverture de session plus tard reparte du bon endroit. Rien n'en est attendu, et c'est écrit là où on lira ce code.

**Deux textes qui mentaient sont partis.** Le commentaire de l'interrupteur décrivait encore une conception abandonnée, celle du refus et de la page ouverte à la main, et c'est lui qui a fait chercher la panne ailleurs pendant quatre essais. Et l'avertissement disant que le glissement dépend de la ligne « Clavier » n'est plus vrai depuis [D202](#d202-un-geste-du-pavé-ne-passe-plus-par-le-clavier-de-cet-ordinateur-2026-09-14-pendant-m6) : le geste ne passe plus par les touches système du moteur mais par un raccourci à nous.

## D206. Le pavé s'en va et revient, c'est ce qui fait relire Windows (2026-09-14, pendant M6)

**Deux hypothèses éliminées par la mesure, dans cet ordre.** Le crochet posé par [D205](#d205-zyrdesk-reprend-à-windows-les-touches-de-ses-propres-gestes-2026-09-14-pendant-m6) a compté cent douze frappes vues et zéro sous une main posée, les cent douze étant exactement celles que ce programme envoie lui-même. Windows ne fabrique donc aucune frappe pour ce geste : il n'y a rien à reprendre au clavier. Et la page du pavé, lue entière, ne cache aucun réglage inconnu : `ThreeFingerSlideEnabled` est bien la valeur qui commande, elle est écrite à zéro, et l'écriture réussit.

**Ce qui reste est donc établi par élimination et non supposé.** Le composant de Windows qui applique ces gestes a lu ces valeurs une fois et les garde ; la page des réglages les lui fait relire par un chemin qui n'est ouvert à personne d'autre ; et aucune application ne peut prendre un pavé de précision en exclusif.

**Un périphérique qui se rattache repart de ses réglages.** C'est le seul levier qui reste, et il est franc : le pavé est éteint puis rallumé, Windows relit, et les valeurs qu'il lit sont les nôtres. Ça coûte une seconde de pavé mort à l'allumage de l'interrupteur et autant à son extinction. C'est le prix, et il a été choisi contre les deux autres : couper le geste en permanence avec une ouverture de session à faire une fois, ou continuer de chercher sans garantie qu'une solution propre existe.

**Fait par le service et non par la fenêtre.** Éteindre un périphérique demande les droits d'un administrateur. La fenêtre ne les a pas, le service les a.

**Et rien ne lui est nommé.** Le service cherche lui-même les pavés de précision de la machine, par ce que chacun déclare de son usage, et ne touche à rien d'autre. Un identifiant de périphérique parti de la fenêtre et obéi par le service serait une façon de faire éteindre à un programme privilégié ce que son appelant n'a pas le droit d'éteindre, ce qui est la définition même d'une élévation.

**Le rallumage prime sur tout.** Il est tenté même quand l'extinction a échoué, et son refus est le premier mot du message : un pavé laissé éteint, c'est un portable sans pointeur, et c'est le seul résultat que ce code n'a pas le droit de produire.

**Un refus n'arrête pas l'interrupteur.** Ce redémarrage décide de l'endroit où le geste agit, pas de la lecture du pavé, laquelle tient déjà. Un interrupteur qui se refuserait pour ça laisserait la personne sans gestes du tout plutôt qu'avec des gestes qui agissent des deux côtés.

**Et le pavé est redémarré aussi à l'extinction.** Les valeurs d'origine sont rendues par l'arrêt de la lecture, et sans relecture elles ne vaudraient rien : les gestes resteraient coupés une fois la session finie, ce qui est le défaut d'aujourd'hui remis à l'envers.

## D207. L'écran d'ouverture attend le lecteur, pas un chronomètre (2026-09-15, pendant M6)

**Une session qui marche, rendue comme une session ratée.** Sur un ordinateur lent, le lecteur a mis vingt-neuf secondes à ouvrir son image, puis vingt-cinq la fois suivante. L'écran d'ouverture, lui, abandonnait à vingt. Entre les deux, la personne voyait son accueil, avec une carte de session verte annonçant qu'elle était connectée et aucune image : tout était vrai, la session tenait, le tunnel portait ses paquets, et cela se lisait comme un échec.

**Un chronomètre ne sait pas si ce qu'il attend va arriver.** Trois choses finissent cette attente, et aucune n'est une durée : le lecteur ouvre son image, la personne ferme la fenêtre, ou le lecteur s'en va. C'est la troisième qui manquait, et c'est son absence qui laissait le chronomètre décider seul : faute de savoir reconnaître une ouverture perdue, il arrêtait aussi celles qui allaient aboutir.

**Le délai reste, et il ne sert plus qu'à parler.** Vingt secondes est bien le temps qu'une ouverture prend d'ordinaire ; passé ce délai le journal le dit, et l'attente continue. Un plafond large demeure, non comme une durée d'attente mais pour qu'aucun fil ne tourne sans fin si aucune des trois fins n'arrive jamais.

**Et le rythme se relâche avec lui.** La milliseconde entre deux regards sert à ne pas laisser voir la fenêtre du moteur avant qu'elle soit posée dans la nôtre, course qui se joue à l'instant où elle s'ouvre. Passé le temps ordinaire, elle coûte plus qu'elle ne rapporte : une image, c'est seize millisecondes, et seize millisecondes ne se voient pas.

## D208. Le moteur ne cherche personne sur le réseau (2026-09-15, pendant M6)

**Vingt-cinq secondes contre trois.** Le même ordinateur, la même minute, le même ordinateur d'en face : Parsec montre son image en trois secondes, ZyrDesk en vingt-cinq. Ce n'est pas une lenteur de réseau, la voie s'ouvre en quatre millisecondes et le tour du monde vaut un millième de seconde.

**Le trou se situe entre les premières demandes du moteur et son flux.** Le journal du service le date à la seconde près : le moteur ouvre ses tunnels de dialogue tout de suite, puis plus rien pendant dix-sept secondes, puis son flux s'ouvre et l'image arrive huit secondes plus tard. Les six secondes que la fenêtre attend avant de déclarer la session tenue tournent à côté et ne retardent rien : l'image est posée par un fil qui n'attend pas celui-là.

**Ce que le moteur fait de ces dix-sept secondes.** Il cherche des ordinateurs sur le réseau. Lancé pour une session, il démarre quand même sa découverte par annonces, trouve les vraies machines qui se tiennent derrière notre tunnel, et retient de chacune toutes les adresses qu'elle possède. Son sondage les essaie ensuite l'une après l'autre jusqu'à ce qu'une réponde, et sur un réseau où l'IPv6 est annoncée sans être joignable, chacune coûte une tentative de connexion entière.

**Il n'a rien à découvrir.** ZyrDesk lui donne la seule adresse à laquelle il doive jamais parler, un tunnel sur la machine même, et cette adresse est tout ce qu'une session est. La découverte est donc éteinte quand ZyrDesk le pilote, ce que le moteur sait déjà par le mode dans lequel il est lancé.

**Et la preuve manquait parce que la page la coupait.** Le journal ne gardait que les cent vingt dernières lignes de chaque fichier, et le moteur en écrit une quarantaine rien qu'à ouvrir son décodeur : son démarrage, qui est justement ce qu'on cherchait, n'y arrivait jamais. Un tri en garde maintenant cinq cents, ce qui n'allonge la page que là où quelqu'un a demandé à voir.

## D209. L'ouverture dit combien de temps l'image a mis, et pourquoi elle recommence les présentations (2026-09-15, pendant M6)

**La seule durée qu'une personne ressent n'était écrite nulle part.** Le bilan d'ouverture comptait quatre choses : joindre l'ordinateur d'en face, lui demander ce qu'il faut, lancer le lecteur, le regarder tenir. Aucune n'est l'image. Une ouverture de vingt-cinq secondes se lisait donc comme une session tenue en six, et le reste ne se retrouvait qu'en soustrayant à la main deux horodatages arrondis à la seconde, ce que cette ligne existe précisément pour éviter.

**Et l'instant vient de l'image, jamais de l'horloge lue par celui qui attend.** Deux fils courent après la même image, et celui qui perd la course n'apprend rien de son propre appel : il lui est répondu « déjà tenue ». Une ouverture qui regardait sa montre au retour de son appel mesurait son attente à elle, pas l'image, et plaquait toute session rapide sur la durée de la surveillance qui tourne à côté. Le moment est donc noté là où il est connu, au moment où la fenêtre du lecteur est posée dans la nôtre, et relu ensuite.

**Les présentations refaites à chaque session sont un fait, pas une explication.** Le journal disait « l'ordinateur distant ne reconnaît plus celui-ci » et s'arrêtait là. Or cette phrase est une déduction : ce que l'on sait réellement est que le lecteur s'est arrêté avant d'avoir rien montré, et le code sur lequel il s'est arrêté est la seule pièce qui distingue un ordinateur qui oublie vraiment d'un lecteur mort d'autre chose et lu comme tel. Il est maintenant porté jusqu'au journal et jusqu'à la ligne de commande.

## D210. Le journal du lecteur commence là où sa session commence (2026-09-15, pendant M6)

**Trois soirs de chasse perdus sur un journal qui coupait la réponse.** Chaque fichier rendait ses cent vingt dernières lignes, cinq cents quand quelqu'un triait. Or le lecteur écrit des milliers de lignes par session, dont une quarantaine rien qu'à ouvrir son décodeur : ses cent vingt dernières sont toujours la fin d'une séance, jamais son démarrage. Le démarrage était précisément ce qu'on cherchait, et il était structurellement hors d'atteinte, quoi qu'on demande.

**La marque existait déjà, il suffisait de la lire.** ZyrDesk écrit lui-même une ligne dans le journal du lecteur au moment où il le lance. C'est la seule chose qui dise où commence ce qu'un lecteur a raconté : lui n'en pose aucune. Elle est maintenant partagée entre celui qui l'écrit et celui qui la lit, plutôt que recopiée des deux côtés, sans quoi un mot retouché d'un côté couperait la lecture de l'autre en silence.

**Les deux bouts, et jamais le milieu.** Le début d'une séance explique une ouverture qui traîne, sa fin explique une session qui tombe, et son milieu est la même image décodée quarante mille fois. Cent cinquante lignes de chaque côté, et ce qui manque entre les deux est compté à voix haute : un journal amputé en silence se lit comme un journal complet.

**Et la règle ne vaut que là où le produit sait où commence ce qu'il lit.** Le service, la fenêtre et le moteur hôte n'ont pas de marque d'ouverture : ils gardent leur fin, comme avant.

## D211. Seize des vingt-sept secondes d'une ouverture étaient une carte son ouverte deux fois (2026-09-15, pendant M6)

**La mesure, enfin complète.** Le journal du lecteur, lu depuis son premier mot (D210), date chaque ligne à la milliseconde. Sur une ouverture de vingt-sept secondes il donne ceci : huit secondes de silence, puis « Failed to open audio device: WASAPI can't find requested audio endpoint » ; huit secondes de silence à nouveau, puis exactement la même phrase ; et seulement alors la demande de flux à l'ordinateur d'en face. Le trou de dix-sept secondes cherché pendant quatre soirs était une carte son qui ne répond pas, interrogée deux fois.

**Deux questions, deux moteurs de son construits.** Le lecteur demandait séparément si la carte s'ouvre et ce que le moteur derrière elle sait faire. Chaque question construisait un moteur de son identique, le lisait et le jetait. Sur une machine dont la carte ne répond pas, Windows met huit secondes à le dire, et on le lui demandait deux fois avant qu'une session puisse s'ouvrir. Un seul moteur répond maintenant aux deux.

**Et rien n'est désactivé.** Le son fait partie du produit : l'ordinateur d'en face rend le sien dans la session pendant que sa pièce reste silencieuse. Couper l'interrogation aurait rendu l'ouverture instantanée et le son impossible. Elle est faite une fois, ce qui est le minimum, et non zéro.

**Ce qui reste n'est pas un défaut, c'est une carte graphique de 2010.** Les sept dernières secondes se lisent ligne par ligne : la file de décodage déborde, le lecteur redemande une image-clé, elle déborde encore. Cet ordinateur met quarante et une millisecondes à décoder une image pour quatorze disponibles, et le produit le dit déjà dans son voyant. Une ouverture plus rapide s'y achète en baissant la définition ou la cadence, pas en corrigeant du code.

**Le reste tient en trois secondes** : une demi-seconde de questions, deux secondes pour que l'ordinateur d'en face démarre sa capture, une seconde de poignées de main.

## D212. La carte son était interrogée une troisième fois, dans la connexion elle-même (2026-09-15, pendant M6)

**Vingt-sept secondes devenues dix-neuf, et le même coupable trois fois.** D211 en avait retiré deux interrogations sur trois. La troisième se voit maintenant que le journal du lecteur se lit du premier mot au dernier : elle est faite au démarrage du son du flux, à l'intérieur même de la connexion. Huit secondes de plus, et elles sont les pires des trois : l'image arrive déjà pendant ce temps-là et s'entasse derrière un décodeur qui n'existe pas encore. La file déborde, le lecteur redemande une image-clé, elle déborde encore, et cela dure jusqu'à ce que Windows finisse de dire non.

**La réponse d'avant la session est gardée.** Elle est donnée une fois, avant que rien ne s'ouvre, et la personne est prévenue à ce moment-là que la session sera muette. Reposer la question dix secondes plus tard à la même carte ne pouvait rien apprendre de neuf.

**Et une carte qui meurt en cours de session est toujours rattrapée.** Le lecteur reconstruit son moteur de son toutes les deux cents trames quand il l'a perdu, ce qui sert exactement à cela : un casque débranché puis rebranché. Seule la carte qui n'a jamais répondu avant la session n'est plus redemandée.

**Ce qui reste des huit dernières secondes n'est pas du code.** PC-ACCUEIL déclare une sortie audio par défaut qui ne répond plus, et Windows met huit secondes à l'admettre. Une machine dont la carte son répond ne paie rien de tout cela.

## D213. « Injoignable » ne veut pas dire « ne nous reconnaît pas » (2026-09-15, pendant M6)

**Un ordinateur qui répond en une milliseconde, rapporté comme n'ayant jamais répondu.** Le lecteur rendait le même code de sortie pour les quatre façons dont son lancement pouvait échouer, dont « cet ordinateur ne nous a jamais été présenté ». Le journal disait donc « le lecteur s'est arrêté sur Unreachable » d'une machine dont la voie s'ouvrait en trois millisecondes, et la première chose que cela fait faire est de chercher une panne de réseau qui n'existe pas.

**Chaque échec porte maintenant son nom.** Ne pas se reconnaître a son propre code, et le produit le dit tel quel, à la fenêtre comme à la ligne de commande. Ce que cela change n'est pas la conduite, qui était déjà la bonne, mais ce qu'on lit : les deux ordinateurs sont représentés l'un à l'autre dans les deux cas.

## D214. On dit au lecteur qu'il n'y a pas de carte son, il ne le découvre plus (2026-09-15, pendant M6)

**La mesure qui tranche.** Une enceinte Bluetooth branchée sur la machine d'essai, l'image arrive en 1,5 seconde. Débranchée, 9,1 secondes. Tout l'écart tient dans un seul appel : ouvrir une carte son que cet ordinateur n'a pas, ce que Windows met huit secondes à refuser. Vingt-sept secondes au départ, dix-neuf après D211, onze après D212, et il restait celle-là.

**Huit secondes pour s'entendre dire qu'il n'y a pas de son n'a aucun sens.** C'est la remarque qui a fait chercher plus loin, et elle est juste : ce n'est pas la question qui est lente, c'est la façon de la poser. Demander à Windows s'il existe une sortie audio par défaut se répond immédiatement ; c'est en ouvrir une qui n'existe pas qui traîne.

**Alors ZyrDesk pose la question et le lecteur la reçoit.** Le produit parlait déjà à la carte son de sa propre machine, pour faire taire la pièce d'en face pendant une session : la même porte répond à celle-ci. La réponse part sur la ligne de commande du lecteur, qui n'ouvre alors plus rien du tout, ni sous-système audio ni périphérique.

**Le doute penche toujours du côté du son.** Là où la question ne peut pas être posée, la réponse est oui : un faux « il n'y en a pas » retirerait le son d'une machine qui en a, ce qui est de loin la pire des deux erreurs. Et la réponse n'est jamais retenue d'une session à l'autre : c'est un fait vrai à un instant, et une enceinte branchée entre deux sessions doit compter.

## D215. Le plafond de patchs est levé, la marque `zyr:` le remplace (2026-09-15, pendant M6)

**Un plafond relevé dix fois ne mesure plus rien.** Les deux moteurs en portaient un, deux patchs pour Sunshine et sept pour Moonlight, posé au tout début du projet quand personne ne savait encore combien de fonctionnalités le produit porterait. La réalité est de huit et dix-neuf. Chaque franchissement a été motivé et écrit, aucun n'a jamais été refusé faute de place, et le signal que ce chiffre devait donner n'a donc jamais servi à rien : il a simplement reculé.

**Ce qui le remplace est une discipline, pas un nombre.** Toute ligne de notre fait à l'intérieur du code d'un moteur porte un commentaire commençant par `zyr:` qui dit pourquoi elle est là, sans exception. Un seul `grep` rend alors l'écart complet avec son intention, et c'est cela, et non le nombre de patchs, qui décide si une mise à niveau reste faisable. Trois règles en découlent : tout commit de fork préfixé `zyr:`, tout fichier qui n'est qu'à nous nommé `zyr*` et donc à l'abri de tout conflit, et toute entrée inscrite au manifeste dans le même mouvement que le patch.

**Et le registre devient le seul garde-fou.** Tant qu'un chiffre existait, une pile trop longue se voyait toute seule ; désormais rien ne signale une dérive sauf `patches/MANIFEST.md`. Git retrouvera toujours ce qu'un patch change ; jamais ce qu'il devait obtenir. Un patch non inscrit est donc un patch qu'on réinventera au lieu de le rebaser, et cinq l'étaient au moment d'écrire ceci : ils sont entrés au registre avec cette décision.

**Ce que la GPL demande, au passage, était dit de travers.** Trois documents affirmaient que l'export des diffs dans `patches/` répondait à une obligation de licence. C'est faux : l'obligation est de fournir la source correspondant aux binaires distribués, et les deux forks publics la portent déjà, le journal du produit écrivant le numéro de compilation qui la désigne. L'export serait un confort de lecture, rien de plus, et il n'existe pas.

## D216. Un tri qui ne rend rien dit quel mot ajouter (2026-09-15, pendant M6)

**Une page qui ment par omission.** Chercher pourquoi un geste du pavé tactile n'arrive pas dans la session, trier sur « touchpad », et lire « rien ici ne répond au tri » en face du journal du lecteur. La phrase se lit comme un moteur qui n'a rien dit. Il avait tout dit : ses lignes ne portent aucun nom, elles répondent donc au nom de leur fichier, et « touchpad » n'est pas « session ». Le seul journal qui tenait la réponse était écarté par le tri le plus évident à taper.

**La règle est bonne, c'est son silence qui ne l'était pas.** Un mot seul cherche un nom, jamais du texte libre, et c'est ce qui permet de demander un fichier entier d'un mot. Ce qui manquait est ce que la page dit quand ce choix écarte tout un fichier : elle nomme maintenant le mot à ajouter, et seulement là où c'est vrai, c'est-à-dire pour un fichier dont aucune ligne ne porte de nom.

## D217. Treize raccourcis envoyés, un seul arrivé : ce qui manque pour savoir lequel ment (2026-09-17, pendant M6)

**Ce que le journal établit.** Sur NOTEBOOK-VICTOR, la chaîne du geste tient jusqu'au bout côté ZyrDesk : le pavé est lu, huit gestes sont reconnus, treize raccourcis sont tapés, et le crochet clavier en compte cent quatre, soit exactement treize fois les huit frappes d'une combinaison. Aucun refus nulle part. Dans le journal du lecteur, sur ces treize, un seul est arrivé, et celui-là a été parfaitement compris : la table des combinaisons, les places de clavier et l'autorisation du mode sont donc hors de cause. Les douze autres n'ont pas seulement été ignorés, ils n'ont laissé aucune trace du tout.

**Pourquoi l'absence de trace est elle-même l'indice.** Le moteur ne disait un mot que lorsqu'il croyait tenir les trois modificateurs. Une frappe qui arrive avec l'un d'eux manquant et une frappe qui n'arrive jamais s'écrivent donc pareil : rien. Or ZyrDesk saute volontairement un modificateur qu'un doigt tient déjà, ce qu'il lit dans l'état asynchrone du clavier, lequel peut encore annoncer enfoncée une touche que la frappe précédente vient de relâcher. Une combinaison partie sans son Ctrl est exactement une combinaison que personne ne reconnaît et dont personne ne parle.

**Deux lignes pour trancher, une de chaque côté.** Le lecteur dit maintenant toute arrivée d'une des quatre touches de geste, quels que soient les modificateurs qu'il croit tenus, et il nomme ces modificateurs ; il ne dit plus rien des autres frappes de la session, ce qu'il faisait jusqu'ici et qui revenait à tenir un journal de frappe. ZyrDesk, de son côté, nomme dans sa ligne d'envoi les modificateurs qu'il n'a pas pressés parce qu'un doigt les tenait. Les deux lignes mises face à face disent si la combinaison est partie entière, si elle est arrivée, et dans quel état.

## D218. Le geste au pavé tactile est retiré (2026-09-17, pendant M6)

**Constat de Victor après le vrai test.** Le geste à trois doigts se voyait mal en usage réel malgré les deux journaux mis côte à côte : *« ça marche pas en vrai ça m'a cassé les couilles ce putain de touchpad »*. Décision sans appel : retirer la fonctionnalité entière plutôt que de continuer à la déboguer.

**Ce qui part.** Côté ZyrDesk : le module qui lisait le pavé et reconnaissait ses gestes, l'interrupteur du menu, le réglage mémorisé, la demande de redémarrage du pavé adressée au service, et le canal de contrôle qui la portait. Côté moteur (Moonlight) : les quatre combinaisons ajoutées à la liste de raccourcis, les deux fonctions qui pressaient Alt+Tab et lecture/pause sur l'ordinateur d'en face, et toutes les lignes de journal qui n'existaient que pour elles. P-M17 est marqué retiré dans le manifeste plutôt que supprimé de la table : l'écart avec l'amont est redevenu nul sur ce point précis, et la ligne le dit.

**Ce qui reste.** Le pavé tactile ordinaire de Windows continue de fonctionner sans rien de particulier : c'est le geste que ZyrDesk lui ajoutait qui disparaît, pas le pavé lui-même.

## D219. ZyrDesk aura son propre moteur, dédié aux performances (2026-09-23, pendant M6)

> Révise la ligne « Moteur hôte » et la ligne « Moteur client » de [TECH-CHOICES.md](TECH-CHOICES.md), et fait de [engines/STRATEGY.md](engines/STRATEGY.md) une stratégie de transition.

**Décision de Victor.** Sunshine et Moonlight cessent d'être les fondations du produit. ZyrDesk écrit son propre moteur, en Rust : capture, encodage, transport, décodage, affichage, son et entrées. Les codecs ne sont pas réinventés (H.264, H.265, AV1 restent), ni les interfaces du système (Direct3D, et Vulkan si un jour utile) : c'est la chaîne entière entre les deux qui devient la nôtre. Les semaines passées sur les deux moteurs ne sont pas regrettées, elles ont appris ce qu'un moteur doit faire et où il casse.

**La priorité absolue : latence, qualité d'image, fluidité.** Les trois pèsent autant, et aucune ne se sacrifie à la commodité du code, au confort d'une fonction ou à la vitesse d'écriture. Toute étape du moteur se mesure sur ces trois-là avant d'être déclarée faite, et le moteur ne remplace ceux d'aujourd'hui que le jour où il les bat sur les mêmes machines.

**Pourquoi, mesuré sur le projet et non ressenti.** Au moment d'écrire ceci, 134 des 206 décisions précédentes parlent des moteurs ; 24 patchs sont actifs, dont 45 commits et 2 700 lignes dans Moonlight, alors que la stratégie de départ visait zéro modification. Une grande part du code de ZyrDesk n'existe que pour piloter deux programmes qu'il ne contrôle pas : leurs deux caisses de pilotage, la fenêtre de l'image posée sur la nôtre, un menu qui parle au lecteur en simulant des frappes, des statistiques lues dans une ligne de journal, un fichier surveillé pour changer le flux. Et chaque gros défaut récent vivait à cette jointure : le geste du pavé qui n'arrivait qu'une fois sur treize ([D218](#d218-le-geste-au-pavé-tactile-est-retiré-2026-09-17-pendant-m6)), vingt-cinq secondes de démarrage perdues à interroger trois fois une carte son ([D211](#d211-seize-des-vingt-sept-secondes-dune-ouverture-étaient-une-carte-son-ouverte-deux-fois-2026-09-15-pendant-m6), [D212](#d212-la-carte-son-était-interrogée-une-troisième-fois-dans-la-connexion-elle-même-2026-09-15-pendant-m6), [D214](#d214-on-dit-au-lecteur-quil-ny-a-pas-de-carte-son-il-ne-le-découvre-plus-2026-09-15-pendant-m6)), l'appairage par code refait à l'intérieur d'un tunnel dont les deux bouts se sont déjà reconnus, le clavier qui passe mal d'une fenêtre à l'autre. Un moteur à nous n'a pas de jointure. Il donne aussi ce que les moteurs empêchaient : le contrôleur de congestion du tunnel, qui sait quand le réseau se dégrade, règle directement le débit de l'encodeur, au lieu d'un débit figé pour toute la session.

**Ce qui est déjà à nous et ne se réécrit pas.** Le tunnel et son contrôleur média, les identités, le relais, le serveur et les comptes, le service Windows, l'écran virtuel, le son (mélangeur), le presse-papiers et les fichiers, l'interface. Toute la moitié réseau des moteurs (sept ports, leurs protocoles, leur appairage) n'est pas réécrite : elle disparaît.

**La méthode.** Chaque module se conçoit après avoir lu comment Sunshine et Moonlight résolvent le même problème : leur code est la meilleure documentation qui existe sur les cas particuliers de Windows et des cartes graphiques. Ce qui s'y prend, c'est la technique et la compréhension, pas le code : le moteur de ZyrDesk est écrit par ZyrDesk, pour ses propres contraintes. La seule exception est le cas où il n'y a vraiment pas d'autre choix, par exemple une suite de valeurs qu'un pilote exige et qui ne se trouve documentée nulle part ailleurs ; c'est alors dit à Victor avant, et le morceau repris dit d'où il vient, ce que la GPL v3 commune aux trois projets permet. L'encodage et le décodage passent par FFmpeg, la même bibliothèque que Sunshine utilise déjà pour atteindre les encodeurs matériels des trois fabricants (Nvidia, AMD, Intel), avec un encodeur logiciel de secours.

**Les principes de performance, posés avant la conception détaillée.**
- L'image ne quitte jamais la carte graphique entre la capture et l'encodeur, ni entre le décodeur et l'écran : pas une copie par la mémoire centrale.
- L'encodeur est réglé pour la latence : aucune image différée, aucune anticipation, un débit qu'une image ne dépasse pas.
- L'image se dessine dans la fenêtre de ZyrDesk elle-même : plus de seconde fenêtre, ni de clavier à se disputer.
- Une perte se répare sans attendre un aller-retour quand c'est possible, et en redemandant le minimum quand ce ne l'est pas.
- La mesure vient d'abord : latence de bout en bout, régularité de l'intervalle entre images, qualité à débit égal, toujours comparées au moteur d'aujourd'hui sur les mêmes machines.

**Le chemin.** Le nouveau moteur grandit à côté des anciens, avec un réglage qui choisit lequel sert une session. Sunshine et Moonlight restent le filet jusqu'à ce que le nôtre les batte ; alors seulement ils sont débranchés, avec leurs patchs, leurs compilations et leurs caisses de pilotage. Les étapes et leurs critères sont dans [ROADMAP.md](ROADMAP.md), jalon MZ. Avant la première ligne de code, un document de conception est écrit et validé par Victor. Jusqu'au débranchement, la discipline `zyr:` de [engines/STRATEGY.md](engines/STRATEGY.md) reste due sur toute modification des moteurs actuels.

## D220. Le code s'écrit en anglais, ce que la personne lit reste en français (2026-09-24, pendant M6)

**Constat de Victor.** Les conventions du projet devaient être en anglais dès le départ, et le code s'en était éloigné : au moment de s'y remettre, environ mille noms français dans le code, dont plus de huit cents dans l'interface, dix noms de fichiers et près de 4 700 lignes de commentaires en français.

**La règle.** Tout ce qui est du code s'écrit en anglais : noms de fichiers et de modules, types, fonctions, variables, constantes, noms des tests, commentaires et documentation du code, jetons et classes de `crates/zyr-ui/design.css`. Les scripts suivent la même règle : installation du serveur, installateur Windows, empaquetage des moteurs, CI. Ce que la personne lit reste en français : les textes de l'interface et les messages qu'elle voit. Seule exception, l'aide des outils en ligne de commande (`--help`) : elle naît des commentaires du code, elle est donc en anglais comme leurs options, ce qu'elle était déjà pour `zyr-cli` et `zyrdeskd`. La règle est redite dans le [README](../README.md), section « Conventions du code », pour qu'une IA qui reprend le dépôt la trouve avant d'écrire une ligne.

**Ce qui garde son nom, même français.** Ce qui est écrit sur le disque ou passe sur le réseau ne se renomme pas, parce qu'un nom changé là casserait une installation existante ou le dialogue entre deux versions : les valeurs des fichiers de préférences (par exemple `systeme`, `clair` et `sombre` pour le thème), les champs échangés avec le serveur, les verbes du tube nommé, les noms des classes de fenêtres. Les fichiers de la CI gardent aussi les leurs. La documentation de `docs/`, écrite pour Victor, reste en français, et l'historique de ce fichier ne se réécrit pas : un nom cité par une décision passée reste celui qu'il était ce jour-là.

**Comment le passage se fait.** Par un outil et non à la main : il découpe chaque fichier en code, commentaires et chaînes, ne renomme que le code, jamais le contenu d'une chaîne, et refuse d'écrire tant qu'un nouveau nom en rencontre un autre dans la même fonction. Chaque étape compile pour Linux et pour Windows et passe clippy et les tests avant d'être enregistrée.

## D221. Les outils et les dépendances suivent leur dernière version stable (2026-09-24, pendant M6)

**Décision de Victor.** Toujours la dernière version stable des outils, pour ne pas accumuler de dette : Rust, chaque bibliothèque du dépôt, et FFmpeg pour le moteur de [D219](#d219-zyrdesk-aura-son-propre-moteur-dédié-aux-performances-2026-09-23-pendant-m6). Un retard n'est admis que s'il est impossible de faire autrement, et il s'écrit alors dans le manifeste concerné et ici.

**Le relevé du jour.** Rust 1.98.1. `windows` 0.62.2, `quinn` 0.11.12, `mdns-sd` 0.21, `ureq` 3.4, `rustls` 0.23.45 et le reste à l'avenant ; `Cargo.lock` suit. Aucune ligne de code n'a eu à changer, et les 644 essais passent sous Linux, avec clippy muet pour Linux et pour Windows.

**`quinn-proto` quitte l'épinglage de D125.** La 0.11.18 ne décompte plus la file d'envoi qu'à un seul endroit : la double soustraction qui tuait la session ne peut plus se produire, et l'essai de rafale écrit pour la guetter passe. La dépendance reste déclarée avec un plancher à 0.11.18. Un effet de bord mesuré : la file compte désormais trente-deux octets de plus par paquet, la vidéo y tient environ 3 % de moins, et le compteur des paquets jetés reste exact.

**Les seuls retards, et pourquoi.** `windows-core` et `windows-numerics` existent en 0.100, mais `windows` 0.62.2, le plus récent, exige leurs versions 0.62 et 0.3 : les prendre casserait `windows`. `generic-array` et `matchit` sont fixés par des bibliothèques tierces (`crypto-common`, `axum`), qui seules peuvent les relever.

Les en-têtes NVIDIA avec lesquels FFmpeg est compilé restent en n13.0 (13.0.19.1) plutôt qu'en n13.1. Avec n13.1, NVENC exigerait un pilote NVIDIA 610 ou plus récent ; avec n13.0, il marche dès le pilote 570. Les GeForce 10 (Pascal), dont les pilotes s'arrêtent à la branche R580, garderaient sinon leur encodeur matériel éteint, tout comme les machines dont le pilote n'est pas encore passé en 610, et n13.1 n'apporte rien dont le moteur se sert. Le retard est écrit à côté du numéro dans `packaging/ffmpeg/build.sh`.

## D222. Le moteur ZyrDesk remplace les deux autres d'un coup (2026-09-24, pendant M6)

> Révise « Le chemin » de [D219](#d219-zyrdesk-aura-son-propre-moteur-dédié-aux-performances-2026-09-23-pendant-m6) et l'étape 0 du jalon MZ de [ROADMAP.md](ROADMAP.md).

**Décision de Victor.** *« Je veux que tu fasses la migration des moteurs Sunshine et Moonlight vers notre propre moteur maison, je ne veux plus dépendre de ces deux moteurs […] t'as carte blanche […] ZyrDesk pour l'instant est en état de dev donc personne ne l'utilise. »* D219 prévoyait de faire grandir le nouveau moteur à côté des anciens, avec un réglage pour choisir. Personne n'utilise encore le produit, et garder deux chemins aurait doublé chaque morceau du service, de la fenêtre et du tunnel pour un filet dont personne n'a besoin : la bascule se fait d'un coup. Les anciens moteurs restent lisibles dans l'historique du dépôt, au commit `615bb6e` et avant. La carte blanche tient lieu de la validation du document de conception que D219 demandait : ce document est [MOTEUR.md](MOTEUR.md), et Victor le corrige quand il veut.

**Direct3D 11 plutôt que Vulkan.** Victor penchait pour Vulkan et laissait le choix à ce qui est le mieux. La capture qui voit l'écran de connexion et les invites d'administration n'existe qu'en Direct3D 11, le décodage matériel le plus éprouvé sur les trois marques aussi, et l'affichage passe par DXGI. Vulkan ajouterait une traduction à chaque bout. Le détail est dans [MOTEUR.md](MOTEUR.md) §2.

**FFmpeg compilé par nous.** La dernière version stable, 9.0.2 ([D221](#d221-les-outils-et-les-dépendances-suivent-leur-dernière-version-stable-2026-09-24-pendant-m6)), réduite à ce que le moteur emploie, rangée dans `vendor/ffmpeg` avec le script qui la refait. Elle est chargée au démarrage du moteur et jamais liée à la compilation : `cargo build` sur le PC de Victor ne demande rien de plus qu'avant.

**Plus de ports, des tubes.** Chaque moitié du moteur parle au service de sa machine par un tube nommé dont Windows garde l'accès (le compte système seul chez l'hôte, le compte système et la personne qui a ouvert la session chez le client). Aucun moteur n'écoute sur le réseau, même en local, ce qui ferme aussi la porte par laquelle un programme de la même machine aurait pu envoyer des touches à l'écran de connexion.

**Plus d'appairage.** Le tunnel reconnaît déjà les deux ordinateurs par leurs empreintes ([D17](DECISIONS.md)) ; le code à quatre chiffres des moteurs ne prouvait rien de plus.

## D223. Le moteur ZyrDesk est construit (2026-09-25, pendant MZ)

**Ce qui est construit.** Le moteur de [D219](#d219-zyrdesk-aura-son-propre-moteur-dédié-aux-performances-2026-09-23-pendant-m6) et [D222](#d222-le-moteur-zyrdesk-remplace-les-deux-autres-dun-coup-2026-09-24-pendant-m6), tel que [MOTEUR.md](MOTEUR.md) le décrit, en morceaux qui ont chacun un seul rôle :

- `zyr-media` : les formats du moteur, sans rien de Windows. La découpe des images en paquets et les paquets de réparation, les touches et la souris, les messages, la cadence, les mesures.
- `zyr-codec` : FFmpeg 9.0.2, chargé au démarrage. Les encodeurs des trois fabricants de cartes graphiques et x264 en secours, les décodeurs, Opus pour le son.
- `zyr-host` : le moteur hôte. Il filme l'écran dans la carte graphique, convertit l'image, l'encode, la découpe, enregistre le son, et pose les touches et la souris. C'est `zyrdeskd.exe --serve-a-session`, que le service lance pour chaque session, avec le compte système, dans la session qui tient l'écran, et qu'il arrête à la fin.
- `zyr-player` : le lecteur. Il recolle les paquets, répare les pertes, décode par la carte graphique, dessine l'image, joue le son, et mesure tout, dont la latence de bout en bout.
- `zyr-control::link` : les tubes locaux entre chaque moitié du moteur et le service de sa machine, gardés par Windows (le compte système seul chez l'hôte ; le compte système et la personne connectée chez le client).
- `zyr-tunnel`, réécrit de ce côté : il fait passer messages, images et son entre ces tubes et le tunnel.
- `zyr-session`, `zyr-cli` et la fenêtre ouvrent la session ; la fenêtre dessine l'image elle-même, dans une fenêtre à elle, et son menu parle directement au lecteur.

Sunshine, Moonlight, leurs patchs, leurs sous-modules, leurs compilations, leurs caisses de pilotage et l'appairage par code ont quitté le dépôt.

**Comment c'est vérifié.** 806 essais automatiques, et clippy muet pour Linux comme pour Windows. Le plus parlant est l'essai de bout en bout : le vrai moteur hôte, le vrai tunnel QUIC ouvert comme le service l'ouvre, et le vrai lecteur, dans un seul programme, sur une machine Linux, avec un écran synthétique, x264 et Opus réels.

- La première image arrive en 31 à 42 ms, puis 60 images par seconde, sans perte. Clavier, souris et son passent ; le débit change sur place ; un changement de taille ouvre un nouveau flux et refait le décodeur ; à l'arrêt, le moteur finit en « lecteur parti » et relâche les touches encore tenues.
- En 1080p60 à 20 Mb/s, de la capture à l'image décodée : 14,5 ms en médiane et 24,2 ms au 99e centile, sur 545 images. **C'est un plancher, pas une mesure du produit** : encodage et décodage en logiciel, sur la même machine, sans carte graphique, sans écran et sans réseau.
- Avec 5 % de perte provoquée sous le tunnel, le rythme reste entre 54 et 57 images par seconde, l'image ne se fige jamais plus d'une seconde, et chaque perte que la réparation ne rattrape pas coûte au plus une demande d'image clé.

**Deux vrais défauts, trouvés par cet essai et corrigés.**

1. *L'au revoir se perdait dans le tunnel.* Le lecteur dit au revoir puis ferme son tube, d'un seul geste. Le tunnel lisait les deux ensemble, arrêtait la session et jetait l'au revoir déjà lu : le moteur hôte finissait en « lien perdu » au lieu de « lecteur parti », et pareil dans l'autre sens. Désormais, ce qu'un bout a dit avant de partir passe d'abord, deux secondes au plus, et le flux QUIC se ferme proprement, avec accusé de réception. Trois essais le gardent ; ils échouaient trois fois sur trois avant la correction.
2. *La réparation ne protégeait pas les petites images.* Le transport range dans un même paquet les datagrammes qui tiennent ensemble. Pour une petite image, le morceau de données et son morceau de réparation partaient donc dans le même paquet, et une seule perte emportait les deux : à 5 % de perte, 7 petites images perdues sur 21 touchées, là où des pertes indépendantes en auraient perdu une. Or un bureau immobile ne produit presque que de petites images. Chaque datagramme fait maintenant plus de la moitié de la taille permise, et ne partage donc jamais son paquet avec un autre. Le prix : environ un kilo-octet par petite image, quelques centaines de kilobits par seconde sur un écran immobile.

**Le pilote NVIDIA 570.** FFmpeg est compilé avec les en-têtes NVIDIA 13.0, et non 13.1 ([D221](#d221-les-outils-et-les-dépendances-suivent-leur-dernière-version-stable-2026-09-24-pendant-m6)) : l'encodeur NVIDIA marche dès le pilote 570 au lieu de 610. Avec un pilote plus ancien, il refuse de démarrer, et le moteur prend un autre encodeur, au pire x264.

**Ce qui n'est pas vérifié.** Rien de ce moteur n'a encore tourné sur un vrai Windows ni sur une vraie carte graphique. Les doutes que ses constructeurs ont signalés, en bref :

- Les dessins confiés à la carte graphique (la conversion de l'image sur l'hôte, l'affichage sur le client) n'ont été compilés que par des outils de remplacement, jamais par celui de Microsoft, et n'ont jamais tourné sur une carte. De même pour la disposition de l'image en mémoire quand elle doit en sortir, et pour la lecture directe du décodeur sur les cartes Intel.
- Les écrans protégés (connexion, Ctrl+Alt+Suppr, invites d'administration) dépendent du compte système. Le lancement du moteur dans la session de l'écran, son tube réservé au compte système et le contrôle du programme qui s'y branche suivent la documentation de Windows, sans avoir été essayés.
- Jamais provoqués pour de vrai : la perte de la carte graphique (pilote mis à jour, carte réinitialisée), un écran tourné, un écran HDR (image délavée si seule l'ancienne capture marche), l'écran virtuel sur une autre carte, un son d'hôte dans un format inhabituel, un changement de carte son en pleine session.
- Côté fenêtre : l'image dans une fenêtre rangée dans une autre, avec ses coins arrondis et son redimensionnement ; la souris en mode jeu ; le crochet du clavier quand un autre programme pose le sien ; les touches relâchées après Windows+L ou Ctrl+Alt+Suppr.
- Media Foundation peut garder une image jusqu'à la suivante sur un écran immobile, et Quick Sync pourrait mal se comporter sur une réserve d'images qui grandit à la demande. Ce sont les derniers encodeurs essayés.
- Un moteur qui plante dans FFmpeg ou dans un pilote passe par le rapport d'erreurs de Windows : l'image reste figée le temps que Windows le laisse partir.
- Pas encore fait : le débit de l'encodeur piloté par le contrôleur du tunnel. Et le p99 de l'intervalle entre images, que le lecteur calcule, n'est encore affiché nulle part.

Le déroulé sur les deux PC est [testing/MZ-PROTOCOLE.md](testing/MZ-PROTOCOLE.md) ; ce qui reste à mesurer avant de dire chaque étape faite est dans [ROADMAP.md](ROADMAP.md), jalon MZ.

## D224. Le premier essai sur deux vrais ordinateurs (2026-09-25, pendant MZ)

**Ce qui a été essayé.** Le moteur de [D223](#d223-le-moteur-zyrdesk-est-construit-2026-09-25-pendant-mz), sur le réseau local, entre PC-SAV (GTX 1660 Ti) et PC-ACCUEIL (GT 440), dans les deux sens.

**Ce qui marche du premier coup.**

- La session s'ouvre : la première image arrive 354 à 541 ms après le clic. Victor la ressent en une à deux secondes, contre six à huit avec les anciens moteurs.
- PC-SAV hôte : 8 ms de la capture à l'affichage, dont 6,9 ms chez l'hôte, et aucune perte.
- Le codec se négocie comme prévu : la GT 440 ne sait pas décoder le H.265, donc la session part en H.264. Quand la GT 440 est l'hôte, son encodeur est trop ancien, et le moteur passe tout seul à x264.
- L'écran filmé change en pleine session sans rien relancer.

**Six défauts trouvés et corrigés.**

1. *Le plein écran quitté, l'image gardait sa taille.* Le cadre de la fenêtre était remis après sa place : la taille ne changeait pas, Windows ne prévenait pas, et l'image restait aussi grande que l'intérieur sans cadre. Le cadre est maintenant remis avant la place, et l'intérieur remesuré ensuite. Ce défaut n'existait pas avec l'ancien lecteur, qui se mesurait lui-même.
2. *Un faux « trop tard » au début de chaque session.* Le témoin du lien comptait les images remplacées pendant que l'affichage se préparait, et calculait un pourcentage sur trois images : 27 %. Ces images-là ne comptent plus, et la part n'est donnée qu'à partir de trente images décodées dans la seconde.
3. *Un faux « image figée » en mode Économe.* Un écran immobile n'envoie rien en Économe, et le client prenait ce silence pour une image figée. L'hôte dit maintenant dix fois par seconde que l'écran n'a pas bougé depuis la dernière image envoyée ; le client ne s'y fie que s'il a bien cette image-là.
4. *64 images par seconde dans une session à 60, en Fluide.* Un écran qui change un peu moins vite que la cadence recevait une répétition juste avant chaque nouvelle image, et les deux partaient. Répétitions et vraies images se partagent désormais une seule cadence : une vraie image part toujours tout de suite, mais prend la place de la répétition suivante ([MOTEUR.md](MOTEUR.md), section 3).
5. *6,6 ms en moyenne et jusqu'à 26 ms pour dessiner et encoder une image sur la GTX 1660 Ti*, là où l'encodeur NVIDIA devrait en prendre deux ou trois. Pas encore corrigé, faute de savoir où part le temps : la ligne de comptes de l'hôte le découpe maintenant en dessin, encodage et envoi. Le prochain journal le dira.
6. *Deux lignes du journal.* libopus disait à chaque fin de session qu'une tranche était restée dans sa file ; l'encodeur est maintenant vidé avant d'être fermé. Et trois lignes parlaient encore d'une vue web qui n'existe plus.

**Ce qui reste à regarder.**

- Des zones floues sur l'écran de l'hôte (panneau du son et du réseau, barres de titre, barre des tâches), qui restent après la fin de la session et même ZyrDesk quitté. Parsec ne le fait pas. Le défaut date d'avant le nouveau moteur. La piste est la définition ou l'échelle de l'écran de l'hôte, changées pour la session puis remises : à confirmer avec l'échelle de l'hôte, un essai en « Résolution : Hôte » et son journal.
- Jamais essayés sur ces deux PC : la souris en mode jeu, les touches du mode Immersif, les invites d'administration et l'écran verrouillé, le son avec PC-SAV comme hôte, la reprise après une coupure du réseau.

## D225. L'hôte répondait depuis l'adresse où la connexion était arrivée, quelle que soit la route (2026-09-25, pendant MZ)

**Ce qui se voyait.** Par le compte, une session sur deux ne s'ouvrait pas du premier coup entre PC-SAV et PC-ACCUEIL, sur le même réseau : quinze secondes d'attente, puis « n'a répondu ni en direct ni par le relais ». Le défaut datait d'avant le nouveau moteur. Les sondes, elles, passaient dans les deux sens, par toutes les routes.

**Ce que les deux journaux ont montré.** Sur huit essais, la session échoue chaque fois que l'hôte a choisi l'IPv6 pour répondre (six fois), et s'ouvre chaque fois qu'il a choisi l'IPv4 (deux fois). Pendant les échecs, l'hôte reçoit bien la demande et y répond, mais pas un seul paquet de sa réponse n'arrive chez le client : les 56 reçus sont tous des sondes. Des pings de 100 et de 1250 octets passent en IPv6 dans le même sens : ce n'était donc ni la taille ni le réseau.

**La cause.** QUIC, côté serveur, retient l'adresse de cet ordinateur où le premier paquet de la connexion est arrivé, et demande au système d'envoyer toute la suite depuis celle-là. L'aiguilleur change de route sous la connexion sans qu'elle le sache ([D119](#d119-le-chemin-se-choisit-sous-quic--quinn-reste-laiguilleur-migre-iroh-est-écarté-2026-09-02-clôture-du-réexamen-prévu-par-d13)) : la demande du client arrivait par l'IPv4, première route qu'il avait élue, pendant que l'hôte avait élu l'IPv6 pour répondre. Il demandait alors au système d'envoyer vers une adresse IPv6 depuis une adresse IPv4, ce qui est impossible, et Windows jetait chaque paquet sans rien dire. Le client réessayait, l'hôte répondait à nouveau par la même impasse, jusqu'à l'abandon. Le relais n'était pas touché, parce qu'il ignore cette adresse.

**La correction.** Les paquets de la connexion partent par la route élue depuis l'adresse que le système choisit pour elle, exactement comme les sondes, et plus jamais depuis celle que QUIC a retenue. C'est aussi l'adresse que l'ordinateur d'en face a apprise des sondes, donc celle qu'il reconnaît. Un essai le garde : il échouait avant la correction.

**Ce que ça explique peut-être aussi.** Une session déjà ouverte dont l'hôte change de route vers l'autre famille d'adresses tombait dans la même impasse. Des sessions coupées sans raison claire, avant cette date, pouvaient venir de là.

## D226. Sur l'écran virtuel, le curseur d'en face était dans l'image (2026-09-25, pendant MZ)

**Ce qui se voyait.** En souris « Bureau », depuis l'ordinateur portable vers PC-SAV, le curseur d'en face apparaissait dans l'image à côté de celui d'ici, alors que [D150](#d150-en-mode-bureau-le-curseur-est-dessiné-ici-2026-09-05-pendant-m6) et [D157](#d157-le-curseur-des-deux-bouts-cesse-de-passer-par-des-touches-2026-09-06-pendant-m6) l'avaient retiré.

**Ce que les journaux ont montré.** Le portable demande 1920x1200, que l'écran de PC-SAV ne sait pas afficher : la session filmait donc l'écran virtuel. Le moteur hôte n'avait bien pas dessiné de curseur (« pointer not drawn »). Mais sur 433 images capturées, Windows n'a jamais signalé un mouvement du curseur à part de l'image, alors que les sessions sur un vrai écran en comptent des centaines ou des milliers (182 pour 5 images sur PC-ACCUEIL). Le curseur était donc déjà dans les pixels quand le moteur les recevait.

**La cause.** Le pilote de l'écran virtuel sait porter lui-même un curseur, comme une carte graphique pour un vrai écran, mais il ne le fait que si on le lui dit, et notre fichier de réglages ne le disait pas. Sans curseur porté par le pilote, Windows le dessine dans chaque image de cet écran, et aucun réglage de capture ne l'en retire. Le cas n'avait jamais été couvert, pas plus avant la migration : ce qu'avaient réglé D150 et D157 concernait les vrais écrans.

**La correction.** Le fichier de réglages de l'écran virtuel demande désormais au pilote de porter le curseur. Le curseur reste hors de l'image, et la capture le reçoit à part, comme pour un vrai écran. Le réglage est lu à chaque réveil de l'écran, donc dès la prochaine session. Un essai garde la ligne dans le fichier ([ECRAN-VIRTUEL.md](ECRAN-VIRTUEL.md), section « Le curseur »).

## D227. La fluidité se mesure image par image, à chaque étape du trajet (2026-09-25, pendant MZ)

**Ce qui se voit.** À travers Internet, la fiche dit bien 60 images par seconde, mais une fenêtre qu'on déplace avance par à-coups. Avant la migration, dans les mêmes conditions, c'était nettement plus fluide.

**Pourquoi rien ne le montrait.** Toutes les mesures faisaient des moyennes sur une seconde. Or soixante images par seconde peuvent bouger de travers : une image un peu en retard et la suivante un peu en avance tombent sur le même rafraîchissement de l'écran, la première n'est jamais vue, et le rafraîchissement d'avant a montré deux fois la même. La moyenne, elle, reste à 60.

**Ce qui est ajouté.** Chaque seconde s'écrit en entier au journal, image par image, à chaque étape du trajet, sous trois étiquettes ([MOTEUR.md](MOTEUR.md), section 9) : `pace` sur le moteur hôte, `tunnel` sur chaque service, `flow` sur le lecteur. Les images y portent le numéro que l'hôte leur donne, pour que les journaux des deux ordinateurs se lisent côte à côte. Le lecteur y ajoute ce que Windows dit de l'écran lui-même, rafraîchissement par rafraîchissement : les images vues, celles jamais vues, les rafraîchissements qui ont remontré l'image d'avant, et le temps jusqu'à l'écran. Une à trois lignes par seconde et par étiquette, seulement pendant qu'une image passe, écrites toujours comme toute la chasse depuis [D191](#d191-la-chasse-se-décide-au-démarrage-pas-à-la-compilation-2026-09-12-pendant-m6). Ce qu'il faut envoyer est dans [MZ-PROTOCOLE.md](testing/MZ-PROTOCOLE.md).

**Une piste déjà, que les chiffres doivent confirmer.** L'ancien lecteur, Moonlight, était toujours lancé avec sa cadence des images (`--frame-pacing`) : il posait les images au rythme des rafraîchissements de l'écran, une par rafraîchissement, en gardant au besoin une ou deux images en réserve. Les irrégularités du réseau étaient ainsi absorbées, au prix d'un peu d'attente. Le nouveau lecteur pose chaque image dès qu'elle est décodée, sans se caler sur l'écran. Sur le réseau local, où les images arrivent à intervalles réguliers, ça ne se voit pas ; à travers Internet, chaque irrégularité du chemin passe telle quelle à l'écran. Si les journaux montrent un hôte qui envoie régulièrement et un écran qui remontre l'image d'avant, la correction est là.

**Deux choses de plus à lire dans les mêmes lignes.** Chaque image part d'un seul coup, tous ses paquets à la suite : sur une connexion montante étroite, une rafale peut déborder la file d'attente d'une box, ce qui se lirait en pertes et en écart entre le premier et le dernier paquet d'une image. Et le moteur hôte écrit chaque paquet séparément dans le tube qui le relie au service, ce que la ligne du tube dira en temps d'écriture.

## D228. Les images s'affichent au rythme de l'écran, une par rafraîchissement (2026-09-25, pendant MZ)

**Ce que les journaux ont montré.** Quarante secondes à travers Internet, PC-SAV comme hôte (GTX 1660 Ti), l'ordinateur portable comme client, en Wi-Fi, une fenêtre déplacée sans arrêt :

- l'hôte envoie une image toutes les 16,7 ms, régulier à une milliseconde près ;
- le réseau les livre moins régulièrement : une image entière toutes les 16,3 ms en médiane, mais 21 à 24 ms d'écart pour les 5 % les plus lentes. Les 70 Ko d'une image mettent 6 ms à arriver du premier au dernier paquet, jusqu'à 10 ms pour les plus grosses : le chemin tient environ 95 Mb/s ;
- le lecteur présentait chaque image 0,4 ms après son arrivée, sans regarder l'écran. D'après Windows lui-même, chaque seconde, 3 à 8 images n'ont jamais été montrées, et autant de rafraîchissements ont remontré l'image d'avant. C'est l'à-coup que Victor voyait, avec 60 images par seconde au compteur.

**La cause est celle de [D227](#d227-la-fluidité-se-mesure-image-par-image-à-chaque-étape-du-trajet-2026-09-25-pendant-mz).** Une image arrivait tantôt juste avant le moment où Windows compose l'écran, tantôt juste après, et chaque écart se voyait. Moonlight, toujours lancé avec sa cadence, ne le faisait pas.

**Ce qui change.** Le lecteur présente au plus une image par rafraîchissement, dans l'ordre d'arrivée ([MOTEUR.md](MOTEUR.md), section 3). Chaque rafraîchissement a une fenêtre, ouverte une demi-milliseconde après le rafraîchissement précédent et fermée 6 ms avant le sien. Une image décodée pendant la fenêtre d'un rafraîchissement encore libre est présentée tout de suite, les autres attendent la fenêtre suivante. Deux images attendent au plus : au-delà, elles se sont entassées derrière un arrêt, et seule la plus récente reste. Quand toutes les images des deux dernières secondes auraient pu passer un rafraîchissement plus tôt, une est sautée pour reprendre ce rafraîchissement. Les rafraîchissements, leur durée et ce qui a été montré viennent des statistiques que Windows tient pour la fenêtre. La durée est mesurée plutôt que crue, et un écran qui change de fréquence est suivi dès le rafraîchissement suivant. Le décodeur garde deux images de plus en réserve pour celles qui attendent.

**Les 6 ms, et pourquoi jamais moins.** C'est un peu plus que les 3,3 à 5,7 ms que le compositeur du portable a demandés dans ce journal. Quand Windows dit qu'une image a raté le rafraîchissement pour lequel elle était présentée, la fenêtre se ferme plus tôt, d'une milliseconde de plus que la marge ratée, puis revient vers les 6 ms d'un quart de milliseconde toutes les vingt secondes sans nouveau raté. Elle ne descend jamais en dessous : rien ne garantit que Windows signale chaque raté, et gagner une fraction de milliseconde ne vaut pas des à-coups que personne ne verrait dans le journal.

**Ce que ça coûte.** Presque rien en moyenne sur ce réseau : les images arrivées juste après le moment de Windows passaient déjà un rafraîchissement plus tard ; maintenant elles y passent toutes, régulièrement. Seules celles qui arrivent entre 6 ms et le vrai moment de Windows avant un rafraîchissement attendent le suivant, par prudence. Quand l'irrégularité du réseau chevauche ce moment, toutes les images attendent le rafraîchissement suivant : 16,7 ms de plus à 60 Hz tant que ça dure, au lieu du désordre. Et comme l'écran de l'hôte et celui du client ne battent jamais exactement ensemble, une image est sautée ou montrée deux fois toutes les vingt secondes environ. Celle-là est inévitable tant que l'hôte ne règle pas son pas sur l'écran du client. Douze essais simulent tout cela contre un compositeur, jusqu'à trente secondes d'horloges décalées dans les deux sens.

**Ce qui se lit dans le journal.** Une quatrième ligne par seconde sous `flow`, qui commence par `pacing:` : les images présentées aussitôt ou gardées pour leur rafraîchissement, et combien de temps, celles sautées, ce que l'écran en a fait, et quand les fenêtres se ferment. Les étiquettes à envoyer ne changent pas.

**Un défaut du journal, corrigé au passage.** La ligne de l'écran de la première seconde disait que 1 452 086 rafraîchissements avaient remontré l'image d'avant. Avant que la première image atteigne l'écran, Windows répond par des zéros, qui étaient pris pour un compte. Ils sont maintenant ignorés.

**Ce qui reste, lu dans les mêmes journaux.** L'encodage prend 8 ms par image sur la GTX 1660 Ti, en HEVC par NVENC, là où il devrait en prendre deux ou trois : c'est un quart de la latence, et le prochain chantier. Les 6 ms entre le premier et le dernier paquet d'une image tiennent à sa taille et au débit du chemin : le débit choisi et les 20 % de paquets de réparation sont les leviers. Enfin le client était en Wi-Fi, qui ajoute sa propre irrégularité.

## D229. La carte de l'hôte reste à pleine vitesse, et l'affichage rend la latence que la cadence avait prise (2026-09-25, pendant MZ)

**Ce que le deuxième journal a montré.** Trente secondes à travers Internet avec la cadence de [D228](#d228-les-images-saffichent-au-rythme-de-lécran-une-par-rafraîchissement-2026-09-25-pendant-mz). La fluidité est là : un rafraîchissement entre deux images presque partout, aucune image jamais vue, aucune remontrée. Mais trois choses coûtent.

- **L'encodage.** 2 ms par image pendant les deux premières secondes de chaque session, puis 7 à 10 ms jusqu'à la fin, dans les deux journaux. Même une image renvoyée à l'identique, donc sans rien à chercher, passe de 2 à 6 ms. Ce n'est pas le contenu : c'est la carte qui ralentit. Le pilote NVIDIA baisse ses fréquences dès que le bureau lui demande peu, et rien ne lui dit que chaque image est attendue. Sunshine le savait et demandait au pilote de rester à pleine vitesse (son option `nvenc_latency_over_power`, active sauf si on la coupe) ; la migration l'avait perdu.
- **La réserve.** Un tiers des secondes, chaque image attendait un rafraîchissement de plus (16,7 ms), l'écran restant régulier. Une bonne part venait des images que l'hôte renvoie quand son écran n'a pas changé : l'hôte envoie la première une période et un huitième après la précédente, donc en retard sur le rythme de l'écran, et elle prenait un rafraîchissement à elle, repoussant toutes les suivantes.
- **Le rythme de l'écran, pendant une coupure réseau.** Quelques rafraîchissements datés de travers par Windows, et le lecteur en tirait tout : un seul pour caler sa grille, un seul pas anormal pour conclure à un changement de fréquence. Il a cru à 19,6 ms par rafraîchissement au lieu de 16,7, et des images sont sorties trop tôt ou trop tard pendant plusieurs secondes.

**Ce qui change.**

- Le moteur hôte écrit dans les réglages du pilote NVIDIA un profil « ZyrDesk » pour son programme, avec « Gestion de l'alimentation » sur « Performances maximales », comme Sunshine le faisait pour le sien ([MOTEUR.md](MOTEUR.md), section 3, étape 4). Le profil ne vaut que pendant qu'une session tourne : c'est le seul moment où ce programme se sert de la carte. Il n'est écrit que s'il manque ou a changé, avant que le moteur crée son périphérique Direct3D, puisque le pilote le lit à ce moment-là. Une machine sans pilote NVIDIA n'a rien à régler et le journal n'en dit rien.
- Une image renvoyée ne fait jamais attendre une plus neuve : si elle attend encore, elle est laissée de côté dès qu'une plus neuve arrive ; si elle est déjà présentée, elle cède son rafraîchissement à une plus neuve qui arrive avant la fin de la fenêtre. Elle n'apporte rien à l'écran, elle n'y perd donc rien ([MOTEUR.md](MOTEUR.md), section 3, étape 9).
- La durée d'un rafraîchissement est la médiane des durées mesurées sur les deux dernières secondes, entre rafraîchissements distants d'une seconde environ. Le moment du dernier rafraîchissement est la médiane de ce qu'en disent les neuf derniers. Un changement de fréquence demande que la majorité des cinq derniers pas s'accordent sur une autre durée. Et le compteur de Windows est lu entre deux lectures de l'horloge distantes de 50 µs au plus, pour qu'un fil interrompu au mauvais moment ne date pas tout en retard.

**Ce qui a été pesé sur les vraies arrivées.** Les arrivées des deux journaux, image par image, ont été rejouées contre un écran simulé, à dix-sept décalages différents entre les deux écrans. Laisser les images renvoyées céder leur place retire 6,8 ms en moyenne (de 46,6 à 40,3 ms entre capture et écran) pour autant d'accrocs. La carte à pleine vitesse en retire environ 6 de plus. Deux autres idées ont été écartées sur ces chiffres. Reprendre le rafraîchissement de réserve plus vite qu'en deux secondes gagne moins d'une milliseconde et ajoute des accrocs. Sauter tout de suite une image en retard quand la suivante arrive à temps gagne 2 ms mais double les accrocs.

**Ce qui se lit dans le journal.** La ligne `pacing:` compte en plus les images renvoyées qui ont cédé leur place. Le moteur hôte écrit une ligne au début de chaque session : le pilote garde, ou garde désormais, la carte à pleine vitesse, ou pourquoi il n'a pas pu. Les étiquettes à envoyer ne changent pas ; la ligne du pilote est sous `engine`.

**Ce qui reste.** L'écart entre la capture et l'arrivée varie de 6 à 10 ms d'une image à l'autre à travers Internet : c'est lui qui décide, selon la façon dont les rafraîchissements des deux écrans se croisent, si une image passe à un rafraîchissement ou au suivant. Et les 6 ms que le compositeur de Windows demande avant chaque rafraîchissement seraient plus courtes si l'image allait directement à l'écran sans être composée, ce que rien ne mesure encore.

## D230. Le Wi-Fi reste sur son canal pendant une session, et l'affichage ne se fie plus aux numéros de Windows (2026-09-25, pendant MZ)

**Ce que le troisième journal a montré.** Trente et une secondes à travers Internet, PC-SAV en hôte, le portable en client sur son Wi-Fi, une fenêtre déplacée sans arrêt. L'hôte est réglé : 2,2 ms d'encodage par image au lieu de 7,5, le pilote NVIDIA ayant gardé la carte à pleine vitesse dès la première session ([D229](#d229-la-carte-de-lhôte-reste-à-pleine-vitesse-et-laffichage-rend-la-latence-que-la-cadence-avait-prise-2026-09-25-pendant-mz)). Ce qui reste est côté client, en trois morceaux.

- **Le Wi-Fi du portable.** Treize fois en vingt-deux secondes, à 1,7 s d'intervalle, plus rien n'arrive pendant 130 ms, puis tout arrive d'un coup. Côté hôte, les images partent régulièrement : c'est la carte Wi-Fi qui quitte son canal pour écouter les réseaux voisins, et qui n'entend rien pendant ce temps. Moonlight mettait les cartes Wi-Fi en « mode streaming » pendant ses sessions ; la migration l'avait perdu.
- **La réserve après une coupure.** Selon le nombre d'images lâchées ensemble, il en restait parfois deux en attente, et chaque image suivante arrivait un rafraîchissement en retard jusqu'au rattrapage, deux secondes plus tard. Avec une coupure toutes les 1,7 s, ce retard ne se résorbait jamais.
- **Le compte de Windows.** Pendant une coupure, l'écran du portable, resté sans image nouvelle, saute un numéro dans son compte des rafraîchissements. L'affichage raisonnait sur ces numéros, et se décalait d'un cran quelques images plus tard : un rafraîchissement remontrait l'image d'avant, puis chaque image arrivait un rafraîchissement en retard, 25 ms d'attente au lieu de 8. Cinq ou six images par coupure étaient crues affichées trop tôt, et la durée d'un rafraîchissement était lue 16,9 ms au lieu de 16,67 une seconde sur cinq. Les secondes où l'attente monte à 25 ms sont exactement celles qui suivent une coupure.

**Ce qui change.**

- Pendant toute session, sur les deux ordinateurs, le service demande à chaque carte Wi-Fi connectée de ne plus chercher d'autres réseaux et de passer en mode streaming ([MOTEUR.md](MOTEUR.md), section 3, étape 6). Ce sont deux votes que Windows retire tout seul dès que le service les lâche, même s'il s'arrête brutalement, et qu'il oublie quand la carte se déconnecte : une carte qui se reconnecte pendant la session est redemandée aussitôt. C'est le service qui demande, et non le lecteur, parce que Windows peut refuser ces réglages à un programme qui n'est pas administrateur, et que le service tourne avec le compte système. La bibliothèque Wi-Fi de Windows n'est cherchée qu'au moment de la session : un Windows Server sans Wi-Fi n'en a pas, et le service ne démarrerait plus s'il en dépendait.
- Une image décodée moins d'un quart de rafraîchissement après celle qui attend prend sa place ([MOTEUR.md](MOTEUR.md), section 3, étape 9).
- L'affichage repère chaque rafraîchissement par son heure, plus par le numéro que Windows lui donne. Le nombre de rafraîchissements entre deux mesures se déduit du temps écoulé. Quand le compte de Windows et son horloge ne concordent plus, numéro sauté ou rafraîchissement daté de plus d'un demi-rafraîchissement de travers, rien n'est jugé sur ce qu'il en dit jusque-là : une image à l'heure serait sinon crue en retard, et la fenêtre se fermerait plus tôt pour vingt secondes.

**Ce qui a été pesé sur les vraies arrivées.** Les arrivées des trois journaux, rejouées contre un écran simulé à dix-sept décalages entre les deux écrans. Sur celui-ci, laisser la plus récente prendre la place fait passer le pire cas (95 %) de 47 à 37,5 ms entre capture et écran, et la moyenne de 35,3 à 33,4 ms, pour trois ou quatre sauts de plus en trente secondes. Deux variantes ont été écartées. Laisser aussi la plus récente remplacer l'image déjà présentée pour un rafraîchissement pas encore venu gagne 0,7 ms de plus, mais ajoute des sauts. Reprendre la réserve en une demi-seconde au lieu de deux ajoute des sauts sur les deux premiers journaux, pour presque rien sur celui-ci. Le décalage des numéros est rejoué dans un essai : une coupure pendant laquelle l'écran saute un numéro ne coûte plus ni à-coup, ni retard, ni faux jugement, et la durée d'un rafraîchissement reste juste.

**Ce qui se lit dans le journal.** Une nouvelle étiquette, `wifi`, sur le service de chaque ordinateur : au début de chaque session, pour chaque carte Wi-Fi connectée, ce qu'elle a accepté et en combien de temps, ou qu'aucune n'est connectée ; et de nouveau si elle se reconnecte pendant la session. La ligne `pacing:` compte en plus les images que l'écran n'a pas permis de juger. Les étiquettes à envoyer deviennent `pace engine tunnel wifi` sur l'hôte et `flow measures tunnel wifi` sur le client ([MZ-PROTOCOLE.md](testing/MZ-PROTOCOLE.md)).

**Ce qui reste.** Dans ce journal, la fenêtre s'est fermée 8 ms avant chaque rafraîchissement au lieu de 6 dès la cinquième seconde, après une image qui a raté le sien dans une seconde où le réseau avait coupé : le compositeur a pu vraiment le manquer, occupé par les images lâchées d'un coup, et rien ne permet de dire le contraire. Sans coupures, le prochain journal dira si cela recommence. Certains pilotes Wi-Fi ignorent le mode streaming, et le journal le dira carte par carte. Si les coupures continuent malgré tout, le cran suivant serait d'interdire toute recherche de réseau pendant la session. Mais cela coupe aussi la reconnexion automatique, et un service arrêté brutalement la laisserait coupée : c'est une décision pour Victor, pas un réglage à prendre à sa place.

## D231. Cet ordinateur ne se prend en main que si ZyrDesk est visible à son écran (2026-09-28, pendant MZ)

**Le relevé.** « Sur le PC-ACCUEIL je vois le logo ZyrDesk nulle part, et pourtant je peux le prendre en main en tant qu'hôte. Je ne veux pas de ça : si je peux le prendre en main, c'est que le logo est visible dans la barre des tâches. C'est primordial pour la sécurité. »

**Ce qui se passait.** [D20](#d20-rien-ne-tourne-quand-personne-ne-sen-sert-2026-08-19-pendant-m4) voulait que l'icône dise toujours si l'ordinateur peut être pris en main. Mais c'était l'icône qui regardait le service, jamais l'inverse : un service démarré sans la fenêtre accueillait quiconque était autorisé, sans rien à l'écran. Deux chemins y mènent sans que personne l'ait voulu : la commande de mise à jour de la procédure d'essai, qui redémarre le service à la main, et une fenêtre qui plante en laissant son service derrière elle.

**Ce qui change.** Le service n'ouvre sa porte que si ZyrDesk tourne dans la session Windows affichée à l'écran. Il le vérifie lui-même, deux fois par seconde, dans la liste des programmes de cette session, et reconnaît ZyrDesk à son chemin complet, à côté du service : un autre programme qui porterait le même nom ne compte pas. Tant qu'il tourne, son icône est à côté de l'horloge. Dès qu'il s'arrête, de quelque façon que ce soit, la porte se ferme et les sessions en cours avec elle. Faute de pouvoir le vérifier, la porte reste fermée et le journal dit pourquoi.

**L'exception, choisie par Victor.** Un ordinateur sur lequel personne n'est encore connecté à Windows n'a pas de barre des tâches où montrer une icône. S'il a « Démarrer avec Windows » coché, il reste joignable : c'est exactement ce que ce réglage sert à demander. Si quelqu'un se connecte à Windows pendant une telle session, ZyrDesk a une minute pour réapparaître tout seul, comme il le fait avec ce réglage ; passé ce délai, la porte se ferme. Cette minute ne sert qu'à revenir : une fenêtre qui disparaît après s'être montrée ferme la porte aussitôt. Sans le réglage, l'écran de connexion de Windows ne laisse entrer personne.

**Ce qui se voit.** De loin, un ordinateur dont ZyrDesk n'est pas ouvert apparaît comme ayant l'accès distant désactivé, ce qu'il est de fait. Dans son journal, la ligne « Accès distant » le dit en toutes lettres, et le service écrit une ligne quand il ferme ou rouvre sa porte pour cette raison, sous l'étiquette `service`.

**Ce que ça change à la procédure d'essai.** Rien à taper de plus, mais un geste devient obligatoire : après une mise à jour, ouvrir ZyrDesk sur l'hôte, sans quoi il n'est pas joignable.

## D232. Les statistiques deviennent un bandeau collé en haut de l'image (2026-09-28, pendant MZ)

**La demande.** « Pour les statistiques en surimpression, au lieu d'une petite fiche, un bandeau collé sur le haut du stream, tout aligné sur une ligne si possible, sinon ça continue sur une deuxième ligne. »

**Ce qui change.** La fiche en bas à gauche de l'image devient un bandeau sur toute la largeur de l'image, collé à son bord du haut. Les chiffres s'y suivent comme des mots : le codec, la taille et les images par seconde en premier, puis chaque chiffre après son nom, séparés par un trait fin. Un chiffre qui ne tient plus sur la ligne commence la suivante. Le bandeau reste sombre quel que soit le thème, comme les voyants, et les clics le traversent.

**Le bouton et les voyants passent dessous.** Ils se posent sous le bandeau et le suivent quand il apparaît, disparaît, ou gagne ou perd une ligne. L'endroit où le bouton a été déplacé à la main se compte depuis le bas du bandeau : il ne bouge pas par rapport à lui quand on l'affiche ou le retire. Sur une image trop petite pour les deux, le bandeau cède la place au bouton plutôt que de le pousser hors de l'image, puisque c'est la seule sortie d'une session.

**Des chiffres qui ne dansent pas.** Chaque chiffre garde la place du plus large qu'il prend dans une session qui marche : moins de cent millisecondes pour ceux lus au centième, moins de mille pour ceux lus en entier, moins de mille mégabits par seconde, moins de cent pour cent. Il s'aligne à droite de cette place. Ainsi rien ne se décale quand un chiffre change, et le bandeau s'ouvre directement à la hauteur qu'il gardera. Un chiffre qui dépasse ces bornes agrandit sa place une fois pour toutes, au lieu de faire sauter les suivants d'une ligne à l'autre à chaque changement.

## D233. Les briques en couches, et les moteurs à part (2026-09-28, pendant MZ)

**La demande.** Victor veut une architecture de professionnel, comme celle de Melyxar : des composants séparés au maximum et simplement reliés entre eux, et surtout des moteurs isolés, pour que casser l'interface ne touche pas une ligne des moteurs, et l'inverse.

**Le constat.** Le dépôt était déjà découpé en briques, et l'interface ne commandait le lecteur que par une poignée d'appels. Mais les deux moitiés du moteur dépendaient de `zyr-control`, le dialogue entre la fenêtre et le service, pour le seul tube qui les relie au service : changer ce dialogue recompilait les moteurs, et le moteur hôte embarquait par ricochet les comptes et QUIC. L'empreinte d'un ordinateur vivait dans la brique de la connexion chiffrée, si bien que tout ce qui nommait un ordinateur tirait QUIC avec lui. Et le service, la fenêtre et l'ouverture de session allaient chercher FFmpeg directement dans la brique des codecs.

**Ce qui est fait.**

- Le tube entre chaque moitié du moteur et le service devient sa propre brique, `zyr-link`, avec ce que tous les tubes du produit partagent sous Windows. Le moteur hôte, le lecteur et le tunnel ne dépendent plus de `zyr-control`.
- L'empreinte descend dans la brique de base, `zyr-proto`. Le canal de commande porte le débit et la cadence tels qu'ils voyagent déjà sur le tube, et le service en fait lui-même le profil de son tunnel. Les comptes, le réseau local, le canal de commande, l'ouverture de session et la fenêtre ne dépendent plus de la brique de la connexion.
- FFmpeg n'est connu que des deux moitiés du moteur : le service passe par le moteur hôte, et la fenêtre, l'ouverture de session et la ligne de commande passent par le lecteur.

**Les couches.** Chaque brique n'utilise que des briques de sa couche ou des couches du dessous : la base (`zyr-proto`), la plateforme (`zyr-screen`, `zyr-sound`), le moteur (`zyr-media`, `zyr-codec`, `zyr-link`, `zyr-host`, `zyr-player`), le réseau et les comptes (`zyr-transport`, `zyr-tunnel`, `zyr-lan`, `zyr-broker`, `zyr-account`), le produit qui se parle à lui-même (`zyr-control`, `zyr-session`, `zyr-clipboard`), puis les programmes, que rien n'utilise : la fenêtre, le service, la ligne de commande et le serveur. Le moteur n'utilise que le moteur, la base et la plateforme.

**Vérifié à chaque essai.** La carte complète, brique par brique, vit dans `crates/zyr-layers`. Ses essais lisent tous les manifestes du dépôt et échouent si une brique en utilise une que la carte ne lui donne pas, si la carte en donne une qui ne sert plus, si une brique y manque, si une brique utilise une couche au-dessus de la sienne, si le moteur sort du moteur, si une autre brique que les deux moitiés du moteur touche FFmpeg, ou si quelque chose s'appuie sur un programme. Une nouvelle dépendance se décide donc en modifiant la carte, à découvert. Ce qu'une brique n'utilise que pour ses essais n'en fait pas partie : un essai de bout en bout assemble ce qu'il vérifie.

**La suite du chantier.** Cinq étapes, chacune livrée seule et essayée par Victor avant la suivante :

1. Isoler les moteurs : celle-ci.
2. Le grand ménage : code mort, dépendances inutiles, commentaires périmés, un seul exemplaire de chaque petit outil recopié.
3. Des faits plutôt que des phrases : les moteurs, le service et le serveur disent des codes, l'interface choisit les mots, avec la traduction de [D234](#d234-les-journaux-passent-en-anglais-et-ce-que-la-personne-lit-passe-par-une-traduction-2026-09-28-pendant-mz).
4. Alléger le service : sa logique part dans des briques qu'on peut essayer seules, et il ne fait plus que les assembler.
5. Sortir de l'interface ce qui n'est pas de l'interface (la reprise d'une session coupée, le diagnostic des voyants, le démarrage du service, le suivi des fichiers collés), séparer la boîte à outils de dessin, l'interface de session et l'accueil, et ranger l'interface de session. L'accueil, qui sera refait de zéro, est seulement déplacé. L'interface de session est définitive, à une chose près : la couleur d'accentuation, aujourd'hui le doré écrit en dur, deviendra un choix de la personne, que toute l'interface suivra aussitôt.

## D234. Les journaux passent en anglais, et ce que la personne lit passe par une traduction (2026-09-28, pendant MZ)

> Révise « La règle » de [D220](#d220-le-code-sécrit-en-anglais-ce-que-la-personne-lit-reste-en-français-2026-09-24-pendant-m6) pour ce que la personne lit.

**Le constat.** Le code est bien en anglais depuis D220, mais aucune traduction n'existe : près de mille phrases françaises sont écrites en dur dans dix-sept briques, dont une trentaine dans les moteurs. D220 disait même que ce que la personne lit reste en français, à l'inverse de la règle de Victor : l'anglais d'abord, les autres langues ensuite.

**Décision de Victor.**

- Les journaux s'écrivent en anglais, comme dans Melyxar : ce sont des messages techniques, lus pour chercher une panne.
- Tout ce que la personne lit passe par une traduction. L'anglais est la langue de base, le français s'y greffe, et ajouter une langue veut dire ajouter un fichier, sans toucher au code.

**Comment, à l'étape 3 de [D233](#d233-les-briques-en-couches-et-les-moteurs-à-part-2026-09-28-pendant-mz).** Les moteurs, le service et le serveur ne composent plus de phrases pour la personne : ils disent des faits, par des codes, et c'est l'interface qui choisit les mots, dans la langue de la personne. Une petite brique tient les textes. L'interface de session y passe ; l'accueil, qui sera refait de zéro, n'est pas traduit maintenant et naîtra directement branché sur elle. D'ici là, les textes et les journaux restent tels qu'ils sont.

## D235. Le grand ménage (2026-09-28, pendant MZ)

> Étape 2 de [D233](#d233-les-briques-en-couches-et-les-moteurs-à-part-2026-09-28-pendant-mz).

**Le code mort, cherché par le compilateur lui-même.** Chaque brique a été rendue privée à son tour, sauf ce que les autres nomment, et le compilateur a dit ce que plus rien n'atteignait ; chaque trouvaille a ensuite été vérifiée à la main, essais de bout en bout compris. Sont partis : le suivi des adresses sous lesquelles les autres ordinateurs nous voient (noté, jamais lu), la taille de l'écran principal que plus personne ne demande, un débit changé en cours de session par un chemin que rien n'empruntait, quatre fonctions de la base et du moteur que seuls leurs essais appelaient, un champ du serveur jamais lu, et trois dépendances (le son dans la fenêtre, rustls dans les comptes, deux familles de Windows restées du pavé tactile).

**Les restes de la page web.** `design.css` ne garde que ce que la compilation en lit, les deux thèmes ; ses quatre cents lignes de règles de page (boutons, cartes, code d'appairage, animations) n'étaient plus lues. Les commentaires qui renvoyaient à la page, à sa feuille de style ou à JavaScript disent la règle elle-même, et le protocole M4 renvoie au protocole MZ pour tout ce qui touche au moteur.

**Un seul exemplaire de chaque petit outil.** L'horloge en microsecondes du moteur (deux copies), « dire la première fois, puis une fois toutes les dix secondes avec le compte » (deux), le chargement d'FFmpeg pour les essais (quatre, derrière une fonction que seuls les essais allument), le texte mis dans la forme que Windows lit (dix-huit fois ; il en reste une par brique qui parle à Windows), la position de la souris dans un message (trois), « toutes les interfaces du réseau » (trois), l'écriture d'un fichier d'un seul coup (refaite à la main dans le service), la lecture d'un fichier de réglages (quatre), l'écriture des chiffres du menu et du bandeau (deux), la traduction du codec choisi dans les mots du moteur (deux), la taille du bouton flottant au repos (deux, qui avaient déjà divergé une fois).

**Ce qui se voit.** Deux choses seulement. Dans le menu du bouton flottant, le temps passé chez l'hôte s'appelle « Hôte » comme dans le bandeau, et non plus « Encodage » : il compte de la capture à l'envoi. Les notes de l'écran virtuel et le fichier des raccourcis s'écrivent d'un seul coup, comme les autres réglages, et ne peuvent plus être lus à moitié écrits.

**Gardé exprès.** La palette entière de `design.css`, couleurs pas encore dessinées comprises : c'est un système de design, pas une liste de courses. Le retrait des règles de pare-feu des anciens moteurs, tant qu'une installation d'avant peut encore être mise à jour. Les réglages `ecn` et `fixed_port`, qui servent à comparer deux sessions. Les compteurs du lecteur et le nombre de sessions du relais, que les essais de bout en bout lisent.

**Laissé aux étapes suivantes, parce que ce n'est plus du ménage.** Les deux gardiens d'assistants du service (pointeur et presse-papiers) et la course « le premier qui répond », écrite deux fois dans le service : une mécanique commune à l'étape 4. Les petits outils Windows que plusieurs briques refont (mettre un texte dans la forme que Windows lit, lire le programme d'un processus, écrire un code d'erreur) : une brique Windows commune à l'étape 4. « Vu il y a » dans l'accueil et la ligne de commande : l'étape 3, avec les textes. Les listes du menu rangées dans la base (tailles, codecs offerts) : l'étape 5.

## D236. Des faits plutôt que des phrases, et les journaux en anglais (2026-09-28, pendant MZ)

> Étape 3 de [D233](#d233-les-briques-en-couches-et-les-moteurs-à-part-2026-09-28-pendant-mz), qui réalise [D234](#d234-les-journaux-passent-en-anglais-et-ce-que-la-personne-lit-passe-par-une-traduction-2026-09-28-pendant-mz).

**Le fait.** `zyr_proto::fact::Fact` : un code, des mots anglais en minuscules reliés par des points (`reach.silent`), et des valeurs nommées (`host`, `waited`). Il voyage sur une ligne, `code nom=valeur`, comme tout ce que le produit se dit à lui-même, et s'écrit tel quel au journal, où il se lit quelle que soit la langue de la fenêtre. Un fait peut porter celui qui l'a causé, sous la valeur `because`, et ses mots disent alors ceux de sa cause à leur place : « le serveur a refusé la session vers PC-17 : aucun droit sur cet ordinateur ».

**La brique des mots.** `zyr-i18n` tient les textes, un fichier par langue dans `words/` : `en.txt`, la base, qui dit tout, et `fr.txt`, greffé dessus. Une ligne par texte, `clé = texte`, les valeurs entre accolades ; le code d'un fait est la clé de ses mots. Ajouter une langue, c'est ajouter un fichier, que la compilation trouve seule. Un texte qu'une langue n'a pas se dit en anglais, et un fait qu'aucun texte ne dit (une moitié du produit plus récente que l'autre) se montre tel qu'il a voyagé plutôt que pas du tout. Ses essais refusent une langue qui ne dit pas tout ce que dit l'anglais ou qui ne demande pas les mêmes valeurs, un code ou une clé que le code demande sans texte anglais, et un texte anglais que rien ne demande.

**Qui dit quoi.** Les moteurs, le service, le compte et le serveur disent des faits : les refus du service, les ennuis du moteur hôte et du lecteur, ce que le serveur refuse, l'état de l'accès distant d'un appareil du compte, un serveur que personne ne garantit. Seules la fenêtre et la ligne de commande choisissent des mots, et la carte des briques refuse que quoi que ce soit d'autre utilise `zyr-i18n`. La fenêtre parle la première langue d'affichage de Windows que le produit connaît, dans l'ordre de préférence de la personne, et l'anglais sinon. La ligne de commande parle anglais. Le serveur garde une phrase anglaise de courtoisie à côté de chaque code, pour qui lit sa réponse à la main.

**Ce que la fenêtre dit.** Tout ce qu'elle montre quand quelque chose échoue (mise en service, démarrage avec Windows, journal, dossiers, raccourcis clavier, ouverture et reprise d'une session, bouton flottant et son menu) est un fait, mis en mots au moment de l'affichage. Les libellés du menu du bouton flottant, du bandeau des statistiques, des deux voyants et de l'icône près de l'horloge sont des clés, dites au dessin ; les raisons d'un voyant allumé sont des faits. L'accueil, qui sera refait de zéro, garde ses textes français, mais il montre les faits par la brique.

**Les journaux et les messages techniques.** En anglais partout : fenêtre, service, moteurs, réseau, serveur et ligne de commande, comme les erreurs techniques, les commentaires en tête des fichiers que le produit écrit et les messages des essais. Les mots que ces fichiers contiennent gardent leur nom exact, même français, selon la règle de [D220](#d220-le-code-sécrit-en-anglais-ce-que-la-personne-lit-reste-en-français-2026-09-24-pendant-m6) : un thème, une préférence ou un raccourci déjà choisis se relisent tels quels.

**Ce qui se voit.**

- Sur un Windows en français, les textes restent ceux d'avant ; sur un Windows dans une autre langue, la fenêtre parle anglais.
- Les deux moitiés du produit changent de dialecte ensemble (canal de commande en version 33, moteur en version 2) : les deux PC se mettent à jour ensemble.
- La ligne de commande, les commandes du service et celles du serveur parlent anglais.
- Les noms que le Gestionnaire des tâches montre pour la fenêtre, le service et l'outil en ligne de commande sont en anglais.
- Dans la boîte de tri du journal, les voyants s'appellent `badges`.
- La page du journal que le bouton Copier emporte a ses titres en anglais, dont `Tags` pour la ligne des étiquettes, et le service y écrit la taille des fichiers copiés en unités anglaises (`kB`, `MB`).
- La description du service, dans la console des services de Windows, est en anglais.
- Les deux noms donnés quand il en manque un passent en anglais : `Device` pour un appareil relié au compte sans nom (le service, lui, donne toujours le nom de l'ordinateur), `This computer` pour un ordinateur dont Windows ne dit pas le nom.
- Un choix de session que le service refuse se dit en une seule phrase, qu'il soit illisible ou simplement pas proposé.

**Gardé en français, exprès.** Les noms des règles du pare-feu, que le service retrouve par leur nom pour les retirer, et les noms des classes de fenêtres, comme le veut [D220](#d220-le-code-sécrit-en-anglais-ce-que-la-personne-lit-reste-en-français-2026-09-24-pendant-m6).

**Corrigé en chemin.**

- Une session relayée affiche enfin sa route sur l'accueil : l'adresse du relais voyageait avec des espaces et arrivait coupée.
- L'explication « cet ordinateur s'annonce pourtant sur ce réseau » n'accompagne plus que le port resté muet, et non plus un ordinateur qui justement ne s'annonce pas.
- Changer la taille en cours de session continue à la taille devinée quand l'ordinateur distant ne prépare pas son écran, au lieu d'abandonner le changement.
- Partis parce que plus rien ne les atteignait : la description française des actions du bouton flottant, que seul un essai lisait, une seconde vérification de la fenêtre avant le plein écran, et la phrase qui disait pour l'interface où en était une copie de fichiers, que rien n'affichait.

## D237. Le service allégé : sa logique devient une brique qu'on essaie seule (2026-09-29, pendant MZ)

> Étape 4 de [D233](#d233-les-briques-en-couches-et-les-moteurs-à-part-2026-09-28-pendant-mz).

**Ce qui est fait.**

- **Une brique pour les petits outils Windows**, `zyr-win32` : un texte mis dans la forme que Windows lit, et relu depuis ce que Windows a écrit, une poignée fermée quoi qu'il arrive, le programme d'un processus et s'il tourne encore, un refus écrit avec le numéro du système. La fenêtre, la brique des écrans et le service s'en servent au lieu de les refaire. Les deux moitiés du moteur gardent les leurs : cette étape ne touche pas au moteur.
- **La course « le premier qui répond gagne »** et la branche de relais, écrites chacune deux fois dans le service, vivent une seule fois dans `zyr-transport`, avec leurs essais.
- **Ce que le service demande à Windows lui-même** passe dans une brique de plateforme, `zyr-system` : trouver la session qui tient l'écran et qui y est, y lancer ce programme (le moteur d'une session, une course, un assistant), verrouiller l'écran, appuyer sur Ctrl+Alt+Suppr, demander au Wi-Fi de passer la session d'abord, lire la forme du pointeur.
- **La mémoire du bureau**, l'arrangement des écrans noté avant une session et rendu après, passe dans `zyr-screen`.
- **Un seul gardien pour les assistants** du pointeur et du presse-papiers : les démarrer dans la session de l'écran tant que quelqu'un demande, en relancer un avant que le précédent ne s'arrête, et dire une seule fois pourquoi c'est impossible.
- **Une seule liste des courses.** Les six raisons pour lesquelles le service relance son programme dans la session de l'écran portent chacune, au même endroit, les mots qui la demandent et la façon de les relire ; un essai vérifie que chaque demande se relit telle qu'elle a été faite.
- **La logique du service devient la brique `zyr-service`**, dans la couche du produit. Le programme `zyrdeskd` ne fait plus qu'assembler : son démarrage par Windows, son installation (pare-feu, droits, écran virtuel, Ctrl+Alt+Suppr) et l'aiguillage de ce pour quoi il est relancé. Il branche la brique sur les deux choses qu'elle ne connaît pas : le moteur, qui dit si FFmpeg est là, et le gestionnaire de services de Windows, qui dit si le service démarre avec Windows et le change.

**Pourquoi c'est mieux.** Les briques de plateforme répondent honnêtement hors de Windows, par un « pas ici ». La logique du service n'a donc plus de fonctions écrites en deux exemplaires, une version Windows et une version « ailleurs », ni les treize exceptions qui taisaient le code inutilisé hors de Windows : tout est compilé, vérifié et essayé sur les deux systèmes, et le compilateur cherche le code mort partout, sans en trouver. La brique du service ne dépend pas du moteur : changer le moteur ne la recompile pas.

**Ce qui se voit.** Rien. Les arguments de la ligne de commande, les noms des fichiers écrits, les étiquettes et les lignes du journal restent les mêmes. L'emplacement du journal du service est seulement nommé une fois, dans la base, au lieu de deux dans le service.

## D238. L'interface de session rangée, et ce qui n'est pas de l'interface en sort (2026-09-29, pendant MZ)

> Étape 5 de [D233](#d233-les-briques-en-couches-et-les-moteurs-à-part-2026-09-28-pendant-mz).

**Ce qui est fait.**

- **La boîte à outils de dessin devient une brique**, `zyr-draw`, dans la couche plateforme : la toile (Direct2D et DirectWrite), la charte graphique lue dans `design.css`, les icônes, le rythme de ce qui bouge et la marque ZyrDesk. Elle ne dépend d'aucune autre brique du produit. La lecture des tracés d'icônes est séparée du dessin, essayée sur tout système, et un essai lit chaque tracé livré : ce qui remplace la ligne de journal écrite quand un tracé ne se lisait pas.
- **Le diagnostic des voyants** passe dans `zyr-session` : ce qui dit qu'une image est figée, que des images se perdent ou arrivent trop tard, que l'ordinateur d'en face ou celui-ci ne suit plus, et ce qui garde un voyant allumé un instant pour qu'il ne clignote pas. La fenêtre garde ce qui se voit : la fenêtre des voyants, la bulle et ses mots.
- **La reprise d'une session coupée** passe dans `zyr-session` : ouvrir la session, la jouer, décider si elle vaut d'être rouverte quand elle tombe, combien de fois de suite, après quelle pause, et quoi dire une fois qu'elle est finie. La fenêtre n'est plus que la scène où l'image se joue. Le parcours entier est essayé avec un service de test qui répond comme l'ordinateur d'en face.
- **L'avancement des fichiers collés** passe par le canal de commande (question `files-coming`, dialecte 34) : la fenêtre ne lit plus un fichier que le service écrivait pour elle, le service répond de mémoire et n'écrit plus rien sur le disque pour ça.
- **La mise en route du service sort de la fenêtre** : le démarrer sans rien demander, le mettre en place avec les droits administrateur, et faire revenir la fenêtre à l'ouverture de session. Ce qui le demande à Windows rejoint `zyr-system` ; ce qui décide quel programme, avec quel mot, et ce que sa réponse veut dire devient une petite brique du produit, `zyr-launch`, essayée sur tout système.
- **Le bouton flottant passe par la session en cours.** La session que la fenêtre joue garde la voie qu'elle a ouverte, et tout ce qui est demandé à l'ordinateur d'en face passe par elle, au lieu de redemander au service la liste de toutes les sessions pour y retrouver la sienne.
- **La fenêtre est rangée en trois dossiers** : la coquille (le programme, sa fenêtre, l'icône près de l'horloge, le journal, le thème, les réglages, les raccourcis, les questions au service), l'accueil, seulement déplacé puisqu'il sera refait de zéro, et l'interface de session. Le menu du bouton flottant, un fichier de 2 750 lignes, est découpé en cinq parties (ce qui est sur la carte, où chaque chose tombe, le dessin, les gestes, la fenêtre) autour de l'état qu'elles partagent, le code restant le même ligne pour ligne.
- **Le doré n'est plus écrit qu'une fois**, dans la charte graphique : le logo le lit là au lieu d'un nombre écrit à la main.

**Pourquoi c'est mieux.** Ce que la fenêtre décidait sans que rien ne puisse l'essayer (quand rouvrir une session, quand allumer un voyant, ce que veut dire la réponse de la mise en place) vit dans des briques essayées sur tout système. La fenêtre ne parle plus au service qu'en lui posant des questions, jamais en lisant ses fichiers. L'interface de session est définitive, à la couleur d'accentuation près, qui deviendra un choix de la personne.

**Ce qui se voit.** Presque rien. La forme du pointeur d'en face est demandée dès que le lecteur démarre, sans attendre la première image : l'autre ordinateur répond la flèche ordinaire tant qu'il n'a rien lu. Sans journal de la fenêtre, une session est refusée avant de déranger l'ordinateur d'en face plutôt qu'après. Les messages de fin de session et de mise en service prennent le nom de la brique qui les dit (`session.*`, `launch.*`), avec le même texte.

**Ce qui reste.** Le choix de la couleur d'accentuation : où la personne le fait, et si le logo la suit. L'icône du programme et le dessin du logo dans `packaging/brand` sont des fichiers livrés tels quels : ils restent dorés quoi qu'on choisisse.

## D239. Les règles écrites pour l'IA, et les essais qui tournent de nouveau sous Windows (2026-09-29, pendant MZ)

**Les règles.** Un `CLAUDE.md`, à la racine, dit à toute IA qui travaille sur le dépôt ce qu'elle lit avant chaque demande : ce qu'il faut lire d'abord, les couches et qui peut utiliser qui, où va chaque sorte de code, l'organisation des fichiers, les essais, les faits et les mots, les journaux, les dialogues entre deux versions, l'interface, Windows et les autres systèmes, la performance et la sécurité, les dépendances, ce qu'on vérifie avant chaque commit et ce qu'on documente. Relu et validé par Victor avant d'entrer dans le dépôt.

**Le constat.** Depuis l'arrivée du moteur, le 25/09, les essais sous Windows ne se terminaient plus sur GitHub. Deux essais de la ligne de commande ouvraient le tuyau du moteur pour le seul compte système de Windows ; un essai tourne sous un compte ordinaire : il était refusé, et attendait pour toujours, jusqu'à ce que GitHub coupe tout au bout de six heures. Tout ce qui venait après n'a pas tourné sous Windows pendant quatre jours, le chantier de [D233](#d233-les-briques-en-couches-et-les-moteurs-à-part-2026-09-28-pendant-mz) compris : il était compilé et analysé pour Windows, et essayé sous Linux seulement. Le même oubli attendait dans les essais du tunnel, du moteur hôte, du lecteur et du service. Sous Linux, un essai du moteur hôte échouait de temps en temps (156 ms pour moins de 150 attendues) : ses neuf sessions de bout en bout se partageaient le processeur.

**Ce qui est fait.**

- L'accès des essais (le compte système et tout compte connecté) est écrit une seule fois, dans `zyr-link`, derrière une fonctionnalité que seuls les essais allument. Tous les essais qui ouvrent un tuyau s'en servent.
- La porte du service ouvre le tuyau du moteur avec l'accès que donne celui qui lance le moteur : le seul compte système dans le produit, comme avant, et le compte de l'essai pour les moteurs de remplacement de ses essais.
- Les sessions de bout en bout du moteur hôte passent une par une, comme celles du lecteur.
- Sur GitHub, les essais ont trente minutes : un essai bloqué passe au rouge au lieu de faire attendre six heures.
- La voix de chasse du journal prend une ligne, comme l'autre voix. Sa forme d'avant, faite pour ne rien assembler quand personne ne chassait, n'avait plus de raison depuis [D191](#d191-la-chasse-se-décide-au-démarrage-pas-à-la-compilation-2026-09-12-pendant-m6), et son commentaire disait encore qu'elle n'écrivait que dans une version faite pour la chasse.

**Ce qui se voit.** Rien : les lignes du journal sont les mêmes, et le produit ouvre le tuyau du moteur comme avant.

## D240. GitHub vérifie chaque envoi jusqu'au bout, et ce dont le produit est fait (2026-09-29, pendant MZ)

**La demande.** Victor veut une CI sans vérification morte, qui fasse de vraies vérifications à chaque commit.

**Le constat.**

- Une vérification morte : « Moteurs », la compilation de Sunshine et Moonlight, dont le fichier est parti avec eux ([D222](#d222-le-moteur-zyrdesk-remplace-les-deux-autres-dun-coup-2026-09-24-pendant-m6)). Aucune branche ne la porte plus et elle ne peut plus tourner ; GitHub la garde dans sa liste pour ses soixante-quatre passages.
- Un envoi suivi d'un autre voyait sa vérification coupée : la plupart des commits des derniers jours n'avaient jamais été vérifiés jusqu'au bout.
- [TESTING.md](TESTING.md) promettait à chaque commit un audit des dépendances, licences et failles connues, que rien ne faisait.
- Le premier passage complet des essais sous Windows depuis le 25/09 ([D239](#d239-les-règles-écrites-pour-lia-et-les-essais-qui-tournent-de-nouveau-sous-windows-2026-09-29-pendant-mz)) n'a trouvé qu'un échec sur quelque neuf cents : un essai du codec tenait l'encodeur H.265 de NVIDIA pour absent de FFmpeg, ce qu'il n'est que sous Linux.

**Ce qui est fait.**

- Chaque envoi est vérifié jusqu'au bout, même quand un autre le suit une minute après.
- Un travail de plus sur GitHub, « Dépendances » : `cargo deny`, selon `deny.toml`. Il refuse une faille connue, une version retirée par son auteur, une bibliothèque abandonnée que le dépôt a choisie lui-même, une licence qui ne peut pas voyager dans un programme GPLv3 (l'AGPLv3 n'est permise qu'au serveur), et tout ce qui ne vient pas de crates.io. Aujourd'hui tout passe : aucune faille connue, et des licences MIT, Apache 2.0, BSD, ISC, Zlib, Unicode et CDLA-Permissive. Deux versions d'une même bibliothèque ne sont pas une faute : elles viennent de bibliothèques tierces, les nôtres étant à leur dernière version.
- L'essai du codec demande l'AV1 de Media Foundation, qu'aucun de nos FFmpeg ne contient.

**Ce qui se voit.** Rien dans le produit. Sur GitHub, plus de passages « annulés » et un travail de plus. « Moteurs » reste dans la liste de l'onglet Actions tant que ses passages ne sont pas effacés ; on peut aussi l'y désactiver.

## D241. Le presse-papiers rejoint la plateforme, et trois petits restes partent (2026-09-29, pendant MZ)

- **`zyr-clipboard` passe dans la couche plateforme.** Il sait lire et remplir le presse-papiers de Windows et ne décide rien pour le produit, exactement comme `zyr-sound` pour le son : c'est une brique de plateforme, que [D233](#d233-les-briques-en-couches-et-les-moteurs-à-part-2026-09-28-pendant-mz) avait rangée avec le produit. Il n'utilise que la base, donc rien d'autre ne bouge ; la carte des briques, ARCHITECTURE.md et le CLAUDE.md suivent.
- **Les essais sous Linux ne laissent plus de fichiers dans le dépôt** : le canal de commande, hors de Windows, se pose dans le dossier temporaire et se retire en se fermant.
- **Le moteur ne nomme plus l'AV1 de Media Foundation**, que notre FFmpeg n'embarque pas.

**Ce qui se voit.** Rien.

## D242. Le doré reste, et le nouvel accueil a son plan (2026-09-29, pendant MZ)

> Clôt ce que [D238](#d238-linterface-de-session-rangée-et-ce-qui-nest-pas-de-linterface-en-sort-2026-09-29-pendant-mz) laissait ouvert.

**Décisions de Victor.**

- La couleur d'accentuation n'est pas un choix de la personne : c'est le doré, écrit à un seul endroit, la charte graphique, pour qu'un changement futur tienne en une ligne.
- Le nouvel accueil a son plan, [INTERFACE.md](INTERFACE.md), tiré d'une maquette dont le résultat doit rester très proche. Tout ce qui est prévu s'y voit dès le premier jour, grisé tant que la fonction manque : Victor suit le chantier sur l'écran plutôt que dans un document.
- Thèmes clair et sombre, en automatique par défaut, qui suivent Windows en direct.
- Icônes Tabler (licence MIT). Une page « À propos », sous Paramètres, pour les remerciements et les licences.
- L'empreinte quitte l'accueil pour « Ajouter un ordinateur » et les détails de cet ordinateur, les seuls endroits où elle sert.
- Chaque carte d'ordinateur montrera le vrai fond d'écran de l'ordinateur, envoyé par lui ; le prénom du bandeau est celui du compte, sinon celui de la session.
- Les pages Ordinateurs, Contacts et Activité viennent après l'accueil, dans son style.

**Ce qui se voit.** Rien encore : c'est le plan.

## D243. Les essais qui rougissaient GitHub sans rien avoir cassé sont remis d'aplomb (2026-09-29, pendant MZ)

> Poursuit [D240](#d240-github-vérifie-chaque-envoi-jusquau-bout-et-ce-dont-le-produit-est-fait-2026-09-29-pendant-mz) : des envois qui ne touchaient que la documentation sortaient en rouge.

**Le constat.** Les journaux de sept passages sous Windows et de deux sous Linux donnent quatre causes distinctes. Toutes sont dans les essais, aucune dans le produit.

- **Le codec sous Windows ne se terminait pas** (trois passages sur sept, jusqu'à la coupure de trente minutes). Les deux essais qui lancent la sonde des encodeurs, `pictures_in_memory_find_x264_for_h264` et `ffmpeg_complaints_and_refused_encoders_reach_the_product_log`, restaient sans fin quand ils tournaient en même temps. Chaque encodeur de Media Foundation démarre la plateforme à son ouverture et l'éteint à sa fermeture, et le moteur ne le fait jamais que depuis un seul fil. Ils tournent maintenant l'un après l'autre (`zyr_codec::testing::probing`). Ce blocage n'a pas pu être reproduit hors de GitHub : la mise en série est une mesure, et ce sont les passages qui suivent qui diront si elle suffit.
- **Le faux relais de `zyr-transport`** répondait « pris » avant de retenir la connexion : un paquet envoyé dans l'intervalle n'allait nulle part, et l'essai attendait cinq secondes pour rien. Reproduit avec un retard, corrigé en retenant d'abord. Le vrai relais du serveur suit le même ordre sans conséquence : un paquet perdu là est un paquet perdu sur la route, et les sondes se répètent.
- **Le faux moteur du lecteur** mourait d'un « tuyau cassé » en répondant à un ping envoyé juste avant le départ du lecteur, et l'essai lisait « déconnecté » au lieu de « fermé ». Une écriture qui échoue est maintenant la même fin qu'une lecture qui échoue.
- **L'essai de perte de paquets** exigeait au moins trois images perdues sans reste, et le nombre dépendait de ce que les deux morceaux d'une image aient partagé ou non un paquet : avec des paquets de taille fixe, comme dans le produit, il échouait trois fois sur quatre. Il ne passait que par accident.

**Ce qui est fait.** Le chemin dégradé du transport sait aussi perdre une suite de paquets d'affilée (`Lapses`), comme le fait une brève interférence : c'est la seule perte que la parité ne peut pas réparer, quelle que soit la façon dont les paquets sont composés. Elle est comptée en paquets, comme la perte, pour que la même exécution rejoue les mêmes accidents. L'essai en perd six de suite tous les deux cent quarante, en plus de la perte au hasard qui sert à la parité. Il passe désormais dans les deux façons de composer les paquets.

**Ce qui se voit.** Rien dans le produit. `Path::Degraded` gagne un champ, que le banc de mesure laisse vide. Sur GitHub, les vérifications ne doivent plus rougir sur un envoi qui n'a rien cassé.

## D244. Un ordinateur sans écran allumé n'avait rien à filmer : la note périmée, et le mode qui n'y pensait pas (2026-09-29, pendant MZ)

> Reprend [D91](#d91-on-ne-touche-pas-aux-écrans-de-quelquun-on-lui-rend-son-bureau-2026-08-29-pendant-m4) : l'écran virtuel sert à la machine sans écran.

**Le relevé.** Depuis le moteur natif, prendre en main un ordinateur dont aucun écran n'est actif donne un écran noir chez le client, alors qu'avant l'écran virtuel se lançait.

**Ce qui a été fait pour le comprendre, et ce qui n'a pas pu l'être.** Le trajet est relu de bout en bout, du service qui réveille l'écran jusqu'à la capture du moteur, et comparé à celui d'avant le moteur natif. Aucun journal de l'ordinateur en cause n'était sous la main, et rien de cela n'a tourné sur un vrai Windows sans écran : ce qui suit est ce que le code dit, pas ce qu'un journal a montré.

**Deux trous, tous deux dans le service, qui laissent un tel ordinateur sans rien à filmer.**

- *La note qui dit si un écran est allumé n'était jamais remise à jour quand plus aucun ne l'était.* Le service ne voit pas les écrans ([D91](#d91-on-ne-touche-pas-aux-écrans-de-quelquun-on-lui-rend-son-bureau-2026-08-29-pendant-m4)) : la session de l'écran écrit ce que l'ordinateur montre à l'ouverture de chaque session, et il la lit. Mais quand elle ne trouvait aucun écran allumé, elle le disait à son journal et repartait sans rien écrire. La note de la dernière session qui avait un écran restait donc en place, et le service, qui s'y fie, tenait l'ordinateur pour pourvu d'un écran de 1920x1080. Il ne faisait pousser l'écran virtuel que pour une taille que cet écran avait déjà refusée de dessiner ; pour tout autre cas, la session partait sans écran à filmer. La note est maintenant écrite dans ce cas aussi. Un essai le garde, et il échoue sans la correction.
- *Le mode « Résolution de l'hôte » ne réveillait jamais l'écran virtuel.* Il ne demande aucune taille, et l'écran n'était réveillé que pour une session qui en demandait une. Or « laisser l'écran de l'hôte tel qu'il est » n'a pas de sens quand il n'y en a aucun d'allumé : personne n'est assis devant, et il n'y a rien d'autre à filmer. L'écran pousse maintenant dans ce mode aussi, en 1920x1080, la taille commune. Seulement quand la note dit que rien n'est allumé : une note absente dit qu'aucune session n'a encore regardé, et ne fait rien pousser sous quelqu'un qui pourrait avoir un écran.

**Ce qui est fait aussi.**

- La décision « que faut-il faire des écrans pour cette session » sort de la longue fonction qui la portait : c'est `what_the_session_calls_for`, dans `zyr-service`, une fonction pure que des essais parcourent sur tout système.
- `hold_the_desk_for`, dans `zyr-screen`, s'exécute désormais sur tout système, sur un bureau qu'on lui donne, pour que ce cas s'essaie ailleurs que sous Windows.
- Le journal du service dit, à chaque session, ce que l'ordinateur savait de ses écrans et ce qu'il en a fait : `none of this computer's own screens is switched on, so the one it grew for itself is woken for this session at 1920x1080`, ou `this computer's own screen serves this session: its main screen shows 1920x1080`. Une session qui n'aurait pas réveillé l'écran virtuel dit maintenant pourquoi.

**Ce qui se voit.** Rien sur un ordinateur qui a un écran. Sur un ordinateur sans écran allumé, une session ouvre l'écran virtuel quelle que soit la résolution choisie.

**Ce qui n'est pas sûr.** Si l'image reste noire avec cette version, ce n'est pas ce trou-là, ou pas lui seul. Les lignes qui tranchent sont celles de l'ordinateur sans écran, triées sur `gateway screen desk engine` (voir la fin de [testing/MZ-PROTOCOLE.md](testing/MZ-PROTOCOLE.md)) : la décision ci-dessus, `virtual screen on the desktop after … ms`, `filming … (…)` pour l'écran que le moteur a réellement pris, et `capture trouble` s'il n'en a pas trouvé.

## D245. Un écran que Windows dit allumé et qui ne donne rien : le moteur le voit, le service lève l'écran poussé (2026-09-29, pendant MZ)

> Complète [D244](#d244-un-ordinateur-sans-écran-allumé-navait-rien-à-filmer--la-note-périmée-et-le-mode-qui-ny-pensait-pas-2026-09-29-pendant-mz) : la note périmée était un vrai trou, mais pas celui qui laissait l'image noire. Étend [D175](#d175-la-résolution-du-client-ne-passait-pas-sur-lhôte-dont-la-dalle-est-plus-petite-2026-09-09-pendant-m6) : l'écran poussé sert aussi quand l'écran de la machine ne donne aucune image.

**Le relevé.** Avec la version de D244, prendre en main l'ordinateur sans écran actif donnait toujours un écran noir chez le client. Les journaux des deux ordinateurs, pris sur cette version, ont été lus en entier.

**Ce qu'ils disent.** La décision du service n'est pas en cause : la note des écrans dit un écran principal allumé de 1920x1080, la session est servie par cet écran, et le moteur le vise. C'est l'écran lui-même qui ne donne rien. La capture s'ouvre sans erreur et, pendant toute la session, ne rend ni une image ni un mouvement de curseur ; le compte du moteur le dit : 0 image prise, 0 curseur seul, et des centaines de répétitions de l'image noire du départ, que le lecteur affiche. Windows liste donc, comme allumé et principal, un écran qui ne montre rien. Le cas rencontré est un écran relié par un commutateur HDMI (KVM), tourné vers un autre ordinateur : pour la personne, l'écran est bien débranché. Ce que Windows fait exactement d'un écran ainsi retiré, le journal ne le montre pas ; il montre le résultat, un écran listé, allumé, principal, et muet. Aucune lecture de la liste des écrans ne peut donc le trouver, seule la vue de ce qu'il donne le peut.

**Ce qui est fait.**

- *Le moteur regarde ce que l'écran filmé lui donne.* Un écran qui marche donne son image à l'instant où on le vise. Un écran qui n'a rendu, depuis qu'on l'a visé, ni image ni mouvement de curseur pendant une seconde et demie est dit au service, une fois par visée (`Silent`, nouveau message du moteur vers le service, dans `zyr-media`). Une capture arrêtée et en train de reprendre ne compte pas : elle ne donne rien pour une raison qui est la sienne, et l'attente recommence à son retour. Le moteur n'arrange toujours pas les écrans : il dit ce qu'il voit, le produit décide. Les deux extrémités du tube sont le même programme, le numéro d'un dialogue entre deux versions ne bouge donc pas.
- *Le service sert alors la session par l'écran poussé,* par le chemin de D175 : il réveille l'écran poussé (à la taille demandée, ou à celle que le moteur filmait quand la session n'en demandait aucune), note le bureau si personne ne l'avait fait (une session qui laisse l'ordinateur tel quel n'avait rien noté, et la session de l'écran ne déplaçait jamais un bureau sans note), y déplace le bureau et prie le moteur de le filmer. À la fin de la session, le bureau revient et l'écran poussé se rendort, comme pour tout bureau tenu. Une seule fois par session, et seulement quand l'écran filmé est l'écran principal : un écran choisi à la main dans le menu de la session n'est pas touché.
- *Rien n'en est retenu d'une session à l'autre.* La note des écrans dit ce que Windows voit, et un commutateur peut revenir vers l'ordinateur à tout moment : la session suivante regarde de nouveau. Un ordinateur dont l'écran marche ne change en rien.
- *Le moteur demande toutes les demi-secondes, pendant que les images partent, si la liste des écrans a changé,* et la redonne au service si oui. Il ne la relisait que quand personne ne regardait, si bien qu'un écran poussé levé en pleine session ne lui aurait été proposé qu'à la fin.
- *Le journal du service dit, à chaque ouverture de session, l'état des écrans et ce qui en est fait sur une seule ligne* : `<état>, so <ce qui est fait>`. Les phrases de D244 sont reprises sur ce modèle, par exemple `this computer's main screen shows 1920x1080, so its own screen serves this session`.

**Les essais.** Un faux écran muet est signalé une fois par visée, et une seule. Un bureau qui marche et ne bouge pas n'est jamais signalé (l'essai échoue si le constat de vie est retiré). La décision de silence est une petite fonction pure que des essais parcourent sans attendre : rien avant une seconde et demie, une seule fois, jamais pour un écran qui a donné quelque chose, et une capture arrêtée puis reprise recommence l'attente. Un écran qui arrive en pleine session est redonné au service. Le message fait l'aller-retour du tube, le service garde la taille que le moteur filme, et la décision du service traite l'écran muet comme un écran qui n'en est pas un. Le bureau n'est noté qu'une fois, la première note étant gardée.

**Ce qui se voit.** Rien sur un ordinateur dont l'écran marche. Sur un ordinateur dont l'écran est allumé aux yeux de Windows et ne donne rien : quelques secondes de noir au début, le temps que le moteur constate le silence et que l'écran poussé se lève, puis le bureau.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows. Que la capture d'un écran retiré se taise toujours ainsi, et que Windows accepte de déplacer le bureau sur l'écran poussé alors que l'écran de la machine n'est plus là, ne se voit qu'à l'usage. Si le commutateur est remis sur l'ordinateur en pleine session, ce que Windows fait de l'écran qui revient n'a pas été vu. Si l'image reste noire, les lignes qui tranchent sont celles de l'ordinateur en cause, triées sur `gateway screen desk engine` (voir [testing/MZ-PROTOCOLE.md](testing/MZ-PROTOCOLE.md), Z13).

## D246. Ce qu'une session prête à l'ordinateur revient toujours : l'écran poussé se rendort, et le bureau est noté avant son réveil (2026-09-29, pendant MZ)

> Corrige [D245](#d245-un-écran-que-windows-dit-allumé-et-qui-ne-donne-rien--le-moteur-le-voit-le-service-lève-lécran-poussé-2026-09-29-pendant-mz), dont le repli notait le bureau trop tard. Complète [D91](#d91-on-ne-touche-pas-aux-écrans-de-quelquun-on-lui-rend-son-bureau-2026-08-29-pendant-m4) (le bureau est rendu) et [D244](#d244-un-ordinateur-sans-écran-allumé-navait-rien-à-filmer--la-note-périmée-et-le-mode-qui-ny-pensait-pas-2026-09-29-pendant-mz) (l'écran poussé d'un ordinateur sans écran allumé).

**Le relevé.** Avec D245, l'image arrive, après quelques secondes de noir. Mais la session finie, l'ordinateur hôte se retrouve avec deux écrans, son seul écran réel étant vu comme le premier des deux, et il a fallu le remettre en ordre à la main, alors que la personne s'était bien déconnectée avant de remettre le commutateur sur cet ordinateur. Ce qu'elle demande est simple : quand on se déconnecte côté hôte, l'ordinateur se remet exactement comme avant la session.

**Ce que les journaux ont montré.** Le journal de l'hôte, lu en entier, sur une session servie par l'écran poussé seul : la session finit, et il ne se passe rien. Aucune ligne de la surveillance, aucun `virtual screen asleep`. L'écran poussé est resté éveillé près de trois minutes, jusqu'à ce que la porte se rouvre et dise `a screen was left awake by a run that did not finish, putting it back`. Un moniteur qu'on rebranche dans ce temps-là trouve donc, à côté de lui, un deuxième écran que personne n'a demandé.

**Trois défauts, dont un de D245.**

- *L'écran poussé n'était rendormi que pour une session qui tenait un bureau.* La surveillance qui remet tout en place à la fin ne s'éveillait que pour un bureau noté. Un ordinateur dont aucun écran n'est allumé ([D244](#d244-un-ordinateur-sans-écran-allumé-navait-rien-à-filmer--la-note-périmée-et-le-mode-qui-ny-pensait-pas-2026-09-29-pendant-mz)) est servi par l'écran poussé seul et n'a aucun bureau à tenir : son écran restait éveillé jusqu'à la prochaine ouverture de la porte. Le service retient maintenant, à part du bureau, qu'une session a réveillé cet écran, et la surveillance le rendort quand plus aucune session n'est ouverte.
- *Un écran qui refusait de dormir était oublié.* La remise en place répondait « c'est fait » dès que le bureau était revenu, sans regarder si l'écran s'était endormi. Or Windows refuse d'arrêter un appareil d'affichage pendant que le bureau se réorganise, et c'est justement ce qui se passe à cet instant : le refus est ordinaire, et le code le disait déjà (« réessayer dans un instant, ne jamais renoncer »), mais son seul appelant l'ignorait. Il ne répond plus « fait » que si le bureau est revenu **et** l'écran endormi, et réessaie sinon. Le bureau d'abord et l'écran après reste l'ordre, et les deux sont tentés quoi qu'il advienne du premier.
- *Le bureau était noté trop tard, et c'est D245.* Le repli réveillait l'écran poussé puis notait le bureau : la note contenait l'écran poussé, allumé, étendu à côté des autres, et la fin de session le remettait allumé avant de tenter de l'endormir. Le bureau est maintenant noté avant le réveil, par une course de plus (`Desk::Note`), et le service ne réveille rien tant que la note n'est pas là. La course qui déplace le bureau refuse de nouveau de rien faire sans note, comme avant D245.

**Les réessais ralentissent.** Rendre un bureau à un ordinateur dont l'écran est absent, un moniteur commuté sur un autre ordinateur, est refusé aussi longtemps que l'écran est parti. Toutes les deux secondes pendant des heures, c'était demander à Windows de réorganiser le bureau trente fois par minute. La cadence part de deux secondes, double à chaque refus et s'arrête à une minute. Elle repart de deux secondes pour la session suivante.

**Les essais.** L'ordre du bureau puis de l'écran ; l'écran endormi même quand le bureau refuse ; un bureau revenu dont l'écran ne dort pas est réessayé ; la cadence des réessais ; ce qu'une session prête est dû dès que plus personne n'est servi, écran poussé seul compris ; le bureau noté avant le réveil ne contient pas l'écran poussé, même si un second regard le trouve allumé ; un écran qui ne peut dire sa magnification est noté à celle de la dernière fois ; et la course qui note le bureau fait l'aller-retour de ses arguments.

**Ce qui se voit.** À la fin de la session, l'ordinateur hôte n'a que ses propres écrans, comme avant, que le commutateur soit tourné vers lui ou non.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows. Le journal de la première session, celle qui a fini en désordre, arrivait tronqué de son début : ce qu'elle a laissé est déduit du code et de la session suivante, non lu. Ce que Windows fait d'un écran retiré quand on lui demande de le rattacher n'est pas vu non plus. Si le désordre revient, les lignes qui tranchent sont celles de la fin de la session, triées sur `gateway screen desk` : `nobody is watching this computer any more, what a session lent goes back`, puis `the desk was put back from the session on screen` et `virtual screen asleep, this machine has its own screens back`, ou la raison du refus qui les remplace.

## D247. Un clic sur le bouton flottant ne change plus la fenêtre active (2026-09-29, pendant MZ)

> Tient la promesse de [D16](#d16-le-bouton-flottant-est-une-fenêtre-à-nous-et-les-sessions-souvrent-sans-bordure-2026-08-08-pendant-m4) : les fenêtres du bouton ne prennent jamais le premier plan. Même famille que [D30](#d30-redonner-le-clavier-au-bouton-flottant-redonne-aussi-le-premier-plan-2026-08-23-pendant-m4) et [D33](#d33-le-premier-plan-est-suivi-et-non-plus-sondé-2026-08-23-pendant-m4), où c'était le focus donné au bouton qui faisait partir le premier plan.

**Le relevé.** Dit par Victor : en session, la barre de titre de la fenêtre ZyrDesk est active ; au clic sur le bouton flottant elle passe en inactif, « alors que non, on est toujours sur ZyrDesk ».

**Ce que dit le code, et ce qu'il ne dit pas.** Le logo et la carte du menu sont deux fenêtres à nous, possédées par la fenêtre de ZyrDesk et marquées pour ne jamais être activées. Rien dans le produit ne demande le premier plan ou le focus pour elles. Mais ce marquage ne répond pas à la question que Windows pose à une fenêtre cliquée : « ce clic doit-il vous activer ? ». Laissée sans réponse, elle reçoit la réponse par défaut, oui, et Windows cherche à activer une fenêtre qui est marquée pour ne l'être jamais. La documentation de Windows ne connaît qu'une façon d'éviter cela : répondre que la fenêtre n'est pas activée et que le clic, lui, est bien remis. C'est le défaut que D33 avait vu avec le focus (« notre propre fenêtre qui perd le premier plan sans que rien ne l'ait pris »), par une autre porte : le clic à la place du focus.

**Ce qui est fait.**

- Le logo et la carte répondent à cette question par « non, et le clic passe ». La réponse est écrite une fois, à un seul endroit (`NO_ACTIVATION`, dans `floating`), et les deux fenêtres l'utilisent. Les autres fenêtres du bouton, les voyants et le bandeau des chiffres, ne se cliquent pas, le clic les traverse : la question ne leur est jamais posée.
- Le journal dit, à la fin de chaque geste sur le bouton (un clic, ou un déplacement), qui tient le premier plan : `floating button clicked, the front is ZyrDesk's`, ou le nom du programme qui l'a. C'est la ligne qui tranche si la barre grise encore.

**Ce qui se voit.** La barre de titre garde sa couleur de fenêtre active quand on clique sur le bouton, pendant que le menu est ouvert et quand on le referme. L'image garde le clavier : le clic ne le lui prend plus.

**Ce que ça coûte.** Cliquer sur le bouton alors que ZyrDesk est derrière une autre fenêtre ne la ramène pas devant : le bouton ne touche jamais au premier plan, ni pour le donner ni pour le prendre ([D30](#d30-redonner-le-clavier-au-bouton-flottant-redonne-aussi-le-premier-plan-2026-08-23-pendant-m4)). Un clic sur l'image ou sur la barre des tâches la ramène.

**Les essais.** Pour chacune des deux fenêtres, la réponse à la question d'activation est « non, et le clic passe ». Ils n'existent que sous Windows, comme les fenêtres, et tournent sur la CI Windows. Essayés aussi sous Wine : les deux échouent quand la réponse est retirée du code et passent quand elle y est.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows, et Wine n'est pas Windows. La cause est déduite de la documentation et de D33, pas lue dans un journal. Si la barre grise encore, la ligne qui tranche est celle de la fin du geste (tri : `floating window`). `ZyrDesk's` veut dire que le premier plan est resté à une fenêtre de ZyrDesk ; avec une barre grise, c'est alors une des fenêtres du bouton qui le tient. Le nom d'un autre programme veut dire qu'il est parti ailleurs, comme l'`explorer.exe` de D33.

## D248. Le curseur de débit reste où la main l'a lâché (2026-09-29, pendant MZ)

> Complète [D56](#d56-le-menu-de-la-session-dit-où-lon-en-est-2026-08-26-pendant-m4) : le choix du curseur ne part qu'une fois lâché, et le pouce reste où la main l'a laissé jusqu'à la réponse.

**Le relevé.** Dit par Victor : quand il pousse le curseur de débit du bouton flottant, le pouce revient un instant à l'ancienne place à la lâche, puis saute à la nouvelle. « Ce n'est pas du tout fluide. »

**La cause.** Le choix ne part qu'au relâchement (D56), et c'est un aller-retour : le service note le réglage, le lecteur le demande au moteur d'en face, et ce n'est qu'à la réponse que le menu sait ce qui est en place. Au relâchement, le menu cessait aussitôt de montrer ce que la main avait choisi et redessinait la valeur en place, donc l'ancienne, pour toute la durée de cet aller-retour. D'où le retour en arrière, puis le saut quand la réponse arrivait.

**Ce qui est fait.**

- Le pouce, et le chiffre écrit au-dessus, restent où la main les a laissés. Ils ne redeviennent ce que dit la session qu'à la réponse, et après que la valeur en place a été mise à jour, pour ne pas montrer l'ancienne un instant. Une réponse qui refuse ramène le pouce à la valeur en place, avec le refus écrit sur la carte.
- Une main qui reprend le curseur avant que la réponse au geste précédent n'arrive le garde : cette réponse ne lui prend pas le pouce.
- Lâcher sur la valeur déjà en place n'écrit rien, comme avant.

**Les essais.** Le pouce reste où la main l'a laissé jusqu'à la réponse, et après ; un refus le ramène ; lâcher sur la valeur en place ne demande rien ; la réponse au geste d'avant ne prend pas le pouce à une main qui le tient de nouveau. Ils n'existent que sous Windows, comme la carte, et tournent sur la CI Windows. Essayés aussi sous Wine : ils échouent quand l'une des trois parties de la correction est retirée.

**Ce qui se voit.** Le pouce ne bouge plus au relâchement : il reste, et le chiffre avec lui.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows, et le geste lui-même, pousser la barre à la souris, ne s'essaie pas ici : seul l'état du pouce s'essaie.

**Ce qui reste ouvert.** La carte ne capture pas la souris pendant le geste. Une main qui sort de la fenêtre de la carte en tenant le curseur et lâche dehors ne finit pas le geste : rien n'est écrit, et le curseur suit le pointeur au retour, sans bouton enfoncé, jusqu'au prochain clic.

## D249. Une image que l'hôte répète ne compte plus comme une image en retard (2026-09-29, pendant MZ)

> Corrige le témoin du lien de [D177](#d177-lavertissement-sur-le-lien-était-peint-dans-limage-et-arrivait-après-coup-2026-09-11-pendant-m6) et complète [D229](#d229-la-carte-de-lhôte-reste-à-pleine-vitesse-et-laffichage-rend-la-latence-que-la-cadence-avait-prise-2026-09-25-pendant-mz) : les répétitions de l'hôte cèdent la place aux images neuves, et ce n'est pas une perte.

**Le relevé.** Dit par Victor : l'icône « wifi » du bouton flottant reste allumée presque toute la session, sur le réseau local, avec deux PC en câble.

**La cause.** Le journal d'une de ses sessions dit que 6,8 % des images décodées y étaient comptées « en retard », que 0 image était perdue, et que l'aller-retour restait entre 0,3 et 1,9 ms. Toutes ces images en retard étaient des répétitions : quand son écran ne change pas, l'hôte renvoie la dernière image, et dès qu'une image neuve arrive, la répétition qui attendait, ou qui venait d'être posée pour le même rafraîchissement, lui cède la place ([D229](#d229-la-carte-de-lhôte-reste-à-pleine-vitesse-et-laffichage-rend-la-latence-que-la-cadence-avait-prise-2026-09-25-pendant-mz)). Ce départ est voulu et ne coûte rien : l'image neuve montre tout ce que la répétition montrait. Mais le témoin du lien comptait ces départs comme des images arrivées trop tard, au même titre qu'une image jetée parce que le réseau l'a livrée en rafale, et 5 % suffisaient pour allumer l'icône. Plus l'écran de l'hôte est calme, plus les répétitions sont nombreuses, et plus l'icône s'allumait à tort.

**Ce qui est fait.**

- La cadence du lecteur dit maintenant, pour chaque image qui n'a pas été montrée, laquelle des deux choses lui est arrivée : une répétition qui a cédé sa place, ou une vraie image que personne n'a vue (jetée parce que plusieurs sont arrivées ensemble, ou pour reprendre un rafraîchissement de retard, ou remplacée dans le décodeur).
- Le témoin du lien, et donc l'icône, ne comptent plus que les vraies images. Les répétitions qui cèdent leur place ne changent rien à ce que la personne voit ni à ce que dit l'icône.
- Les compteurs de fin de session gardent tout : `unshown` (les vraies images jetées) et `gave way` (les répétitions qui ont cédé), et le total reste juste : images montrées + `unshown` + `gave way` = images décodées.
- La ligne d'une seconde d'affichage (`flow`, « on screen ») dit les deux : `N replaced before their turn, N sent again gave way to a newer one`. La ligne de la cadence (`pacing`) disait déjà les deux.

**Ce qui se voit.** L'icône du lien ne s'allume plus quand l'écran de l'hôte est calme et que le réseau est sain. Elle s'allume toujours pour une image figée, des images perdues, ou de vraies images jetées faute de place.

**Les essais.** La cadence dit séparément les répétitions qui cèdent et les images jetées, dans chacun de ses cas (rafale, reprise d'un rafraîchissement, répétition attendante, répétition déjà posée). Une session simulée de 41 images dont 20 répétitions qui cèdent affiche 0 % d'images en retard (48,8 % avant la correction, essayé en la retirant), et les compteurs restent justes.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows. Si l'icône reste allumée après cette correction, ce sera pour une cause réelle, et la ligne du voyant dans le journal (tri : `badges`) dit laquelle : `badge.late` (images jetées), `badge.lost` (images perdues) ou `badge.frozen` (image figée).

**Ce qui reste ouvert.** Les images jetées pour reprendre un rafraîchissement de retard, et celles qu'une rafale écrase, comptent toujours comme « en retard » : ce sont de vraies images que la personne n'a pas vues. Un hôte qui enverrait plus d'images par seconde que l'écran d'ici ne sait en montrer (120 pour un écran à 60 Hz) les compterait toutes, et l'icône s'allumerait. Ce cas n'a pas été vu.

## D250. Le journal du lecteur dit pourquoi une image est perdue, et combien de temps on a attendu la suivante (2026-09-29, pendant MZ)

> Prolonge [D227](#d227-la-fluidité-se-mesure-image-par-image-à-chaque-étape-du-trajet-2026-09-25-pendant-mz) : le journal disait où passait chaque image, pas pourquoi l'une d'elles ne passait pas. Première étape d'un inventaire du journal demandé par Victor (« assez de debug pour tout voir d'une session ? »), qui en compte cinq.

**Le constat.** L'inventaire du journal, étage par étage (hôte, réseau et service, lecteur), dit que le trajet de chaque image est bien couvert, mais qu'une perte s'écrivait « image 1234 perdue » sans plus. Impossible de dire si aucun paquet n'était arrivé (l'image ne s'était jamais rendue jusqu'ici), s'il en manquait quelques-uns, s'ils étaient arrivés juste après le délai de tolérance, ou si le lecteur avait cessé de suivre. Une redemande d'image clé ne disait pas pourquoi, ni combien de temps l'image était restée figée. Et un voyant qui s'allumait ne portait que son motif, pas les chiffres qui l'avaient allumé.

**Ce qui est fait, côté lecteur.**

- L'assembleur dit, pour chaque image qu'il abandonne, ce qu'elle avait : combien de morceaux (réparation comprise) sont arrivés, combien il en fallait, combien l'hôte en avait envoyé, si c'était une image clé, combien de temps elle a été attendue et pourquoi elle est abandonnée : une image plus récente arrive depuis le délai de tolérance (`overdue`), ou trop d'images plus récentes attendent derrière elle (`crowded`). Le journal l'écrit dans la ligne d'événement (`picture`) et, image par image, dans la liste de la seconde (`flow`), à la place du simple `L` : `L1234(87/90 of 110k, overdue 19.0)` veut dire 87 morceaux arrivés sur 90 nécessaires, 110 envoyés, image clé, abandonnée après 19 ms.
- La ligne d'une seconde du lecteur (`flow`) compte aussi ce que l'assembleur a reçu : morceaux en double, en retard, superflus, refusés faute de place, réparation utilisée, octets d'images entières, et les paquets jetés entre le tube du service et le fil de l'image.
- Chaque demande d'image clé dit pourquoi (image perdue, ordinateur en retard, décodeur qui refuse, carte graphique refaite, demande restée sans réponse). Quand l'image clé arrive, une ligne (`picture`) dit après combien de temps, combien de demandes il a fallu et combien d'images ont été passées en attendant.
- Chaque seconde, même quand aucune image ne vient, le lecteur écrit les chiffres du bandeau sur une ligne et ce que les compteurs ont gagné depuis la ligne d'avant (`measures`). C'est la seconde où l'image s'arrête qu'on veut avoir, et les lignes `flow` se taisent quand rien n'arrive.
- Quand un voyant s'allume ou s'éteint, sa ligne (`badges`) porte les chiffres du bandeau de l'instant.

**Ce que ça coûte.** Environ 350 caractères de plus par seconde dans le journal de la fenêtre, et rien sur le chemin d'une image : les lignes se composent hors du chemin de décodage, ou une seule fois par seconde.

**Ce qui se voit.** Rien à l'écran. Dans le journal, tri `flow picture measures badges`.

**Les essais.** L'assembleur dit la cause et le contenu de chaque image abandonnée dans les quatre cas qu'il connaît (en retard avec quelques morceaux, en retard sans aucun, poussée dehors avec un morceau, poussée dehors sans aucun) ; la ligne d'une seconde dit ce que l'assembleur a compté ; l'attente d'une image clé est chronométrée et ses images passées comptées ; le journal d'une session simulée dit pourquoi l'image est perdue, pourquoi l'image clé est demandée et combien de temps elle a mis ; les compteurs disent ce qu'ils ont gagné, et la ligne d'une seconde s'écrit vraiment chaque seconde.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows. Les autres étages (réseau et service, hôte, charge des machines, Wi-Fi) ont leurs propres étapes, dans les décisions qui suivent.

## D251. La connexion directe garde de la place pour ce qui arrive, et le journal dit combien (2026-09-29, pendant MZ)

> Deuxième étape de l'inventaire du journal ([D250](#d250-le-journal-du-lecteur-dit-pourquoi-une-image-est-perdue-et-combien-de-temps-on-a-attendu-la-suivante-2026-09-29-pendant-mz)). Étend aux prises de la connexion directe ce que la jonction fait depuis toujours pour les siennes : demander au système de garder de la place pour ce qui arrive avant que le programme ne le lise.

**Le constat.** Le journal d'une session de Victor sur son réseau local dit : « 192.168.1.5 was asked for on this network alone: no account, no meeting, no relay ». C'est la connexion directe, sans compte, et son bout qui va, celui du lecteur, ouvrait sa prise avec la taille que Windows lui donne. La jonction, elle, demande huit mégaoctets et le dit dans son code : par défaut le système garde de quoi contenir une dizaine de millisecondes d'image, et toute pause du programme coûte des paquets « perdus avant que quoi que ce soit ici puisse même les compter ». Or une image part en rafale, un peu plus d'une centaine de paquets pour une image clé, tous en moins de deux millisecondes sur un câble : c'est le pire cas pour une petite réserve. Le lecteur d'une connexion directe est justement celui qui reçoit l'image.

**Ce qui est fait.**

- Toute prise que le transport ouvre pour lui-même, bout qui attend, bout qui va, bout qui va vers un relais, demande maintenant la même place que la jonction (huit mégaoctets), au lieu de la taille du système. La prise est liée comme le faisait le transport, sur les deux versions d'IP pour un bout qui va en version six.
- La place réellement obtenue, à l'arrivée et au départ, est lue et écrite dans le journal chaque fois qu'une prise est ouverte : la jonction (`way` côté client, `service` côté hôte), la connexion directe (`way`) et la branche vers le relais. Un événement quand le système donne moins que demandé, une ligne de chasse sinon.

**Ce qui se voit.** Rien à l'écran. Dans le journal, une ligne « the system holds N bytes of what arrives on this socket » à chaque ouverture de session, sur les deux ordinateurs.

**Les essais.** Le bout que le transport ouvre pour lui-même garde plus de place que ne le fait une prise ordinaire (échoue quand la demande est retirée du code), et la phrase du journal change de voix selon que le système a donné ce qu'on demandait ou moins.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows, et personne n'a établi que ce soit la cause d'une perte de Victor : la session dont le journal a servi à cet examen n'avait perdu aucun paquet, 29450 envoyés et 29450 reçus. C'est une réserve qui manquait, pas une perte mesurée. Les lignes de la machine de l'étape suivante compteront les datagrammes que Windows jette faute de place : si elles restent à zéro, cette hypothèse est écartée.

## D252. Le journal dit ce que fait l'ordinateur lui-même, seconde par seconde (2026-09-29, pendant MZ)

> Troisième étape de l'inventaire du journal ([D251](#d251-la-connexion-directe-garde-de-la-place-pour-ce-qui-arrive-et-le-journal-dit-combien-2026-09-29-pendant-mz)). Le tunnel, le moteur et le lecteur disaient chacun ce qu'ils faisaient ; rien ne disait ce que faisait l'ordinateur sous eux.

**Le constat.** Une session qui saccade laisse la même trace que la faute soit au réseau, à l'ordinateur d'en face ou à celui-ci. Ce qui départage, c'est ce que cet ordinateur faisait à cette seconde-là : occupé à autre chose, en train de jeter des datagrammes faute de place, ou sa carte réseau qui rejette des paquets. Le journal ne comptait rien de tout cela : pas un mot du processeur, ni de UDP côté Windows, ni de la carte. La seule mesure indépendante de la session était le test d'accès à Internet, qui ne dit rien du réseau local.

**Ce qui est fait.**

- Pendant une session, sur les deux ordinateurs, le service écrit chaque seconde une ligne (`vitals`) : la part de tous les processeurs utilisée, les programmes qui en utilisent le plus (jusqu'à quatre, au moins 2 % d'un processeur chacun, avec leur numéro pour retrouver le moteur ou la fenêtre de la session), ce que Windows a compté d'UDP et d'IP pendant la seconde, dont les datagrammes reçus et non délivrés, et ce que la carte réseau qui joint l'autre ordinateur a porté et perdu, avec sa vitesse négociée. La carte est celle que la table de routage désigne pour l'adresse par laquelle passe la session à cet instant, y compris quand la route change en cours de session.
- Ce qui n'a pas pu être lu est simplement absent de la ligne, sans phrase d'excuse.
- Le fil qui lit tourne à la plus basse priorité : parcourir tous les programmes de l'ordinateur prend quelques millisecondes, qu'il ne faut jamais prendre à une image.
- Hors de Windows, rien n'est lu et rien n'est écrit.

**Ce qui se voit.** Rien à l'écran. Dans le journal du service, tri `vitals`. Une ligne ressemble à : `over 1.0 s, the computer 23 % busy, of one processor zyrdeskd.exe (2210) 14 %, chrome.exe (9812) 6 %; UDP 2318 datagrams in, 0 of them failed and 0 unclaimed, 55 out; IP 2400 packets in, 0 discarded in and 0 out, 0 not reassembled; card Ethernet (Ethernet, 1000 Mb/s, up): in 2589 KB, 2318 packets, 0 discarded, 0 errors; out 31 KB, 55 packets, 0 discarded, 0 errors`.

**Comment la lire.** Des datagrammes « failed » qui montent en même temps que des images perdues côté lecteur veulent dire que Windows les a jetés faute de place : c'est l'hypothèse de D251. Des paquets « discarded » sur la carte veulent dire que la carte ou son pilote les a rejetés. Un programme autre que ZyrDesk qui occupe un processeur entier à la seconde d'une saccade, c'est l'ordinateur et pas le réseau.

**Les essais.** Le calcul de ce qu'un compteur a gagné, y compris quand il repart de zéro (les compteurs UDP sont sur 32 bits), quand un programme est remplacé sous le même numéro ou qu'une session change de carte, et les mots de la ligne, s'essaient sur tout système. La lecture de Windows s'essaie sous Windows (CI) : la première lecture ne dit rien, la deuxième dit le processeur, UDP, IP et la carte de la boucle locale, et l'écriture chaque seconde tant que la session tient.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows : le programme a été essayé sous Wine, qui invente des chiffres de processeur. Ce qu'il ne dit pas encore : la charge de la carte graphique, ni le signal du Wi-Fi (étape suivante).

## D253. Les essais du moteur hôte n'ouvrent plus deux encodeurs à la fois (2026-09-29, pendant MZ)

> Poursuit [D243](#d243-les-essais-qui-rougissaient-github-sans-rien-avoir-cassé-sont-remis-daplomb-2026-09-29-pendant-mz), dont la mise en série ne suffisait pas : le blocage sous Windows revenait, dans un autre essai.

**Le constat.** D243 avait mis en série les deux essais du codec qui lancent la sonde des encodeurs, en disant que c'était une mesure et que les passages suivants diraient si elle suffisait. Deux passages depuis (les envois `b57f14a` et `9ea4f3e`, qui ne touchaient ni l'un ni l'autre le moteur hôte) ont encore été coupés à trente minutes sous Windows. Le journal du dernier dit ce qui s'est passé : un essai de session (`sound_goes_out_as_numbered_opus_packets`) est tombé à sa limite de dix secondes, et à la même seconde l'essai `past_a_hole_nothing_goes_before_the_key_frame_that_closes_it` a commencé, puis n'a plus jamais rendu la main. Les sessions du moteur passent déjà l'une après l'autre, mais cet essai-là, qui sonde et ouvre lui aussi un encodeur, ne prenait pas leur tour : deux encodeurs de Media Foundation s'ouvraient en même temps, de deux fils, ce que le moteur ne fait jamais.

**Ce qui est fait.** L'essai prend maintenant le même tour que les sessions. Il n'y en a pas d'autre dans le moteur hôte qui ouvre un encodeur.

**Ce qui se voit.** Rien dans le produit. Sur GitHub, les vérifications sous Windows ne doivent plus être coupées à trente minutes.

**Ce qui n'est pas sûr.** Comme pour D243, le blocage n'a pas pu être reproduit hors de GitHub : ce qui appuie cette cause, c'est que les deux essais en cause sont exactement ceux du journal, qu'ils s'ouvraient au même moment, et que le premier avait échoué au bout de son délai. Les passages qui suivent diront si elle suffit.

## D254. Le journal de l'hôte dit ce que la capture et l'encodeur ont fait de chaque seconde (2026-09-29, pendant MZ)

> Quatrième étape de l'inventaire du journal ([D252](#d252-le-journal-dit-ce-que-fait-lordinateur-lui-même-seconde-par-seconde-2026-09-29-pendant-mz)). Le côté hôte disait où passait le temps de chaque image ([D227](#d227-la-fluidité-se-mesure-image-par-image-à-chaque-étape-du-trajet-2026-09-25-pendant-mz)) ; il ne disait pas ce que l'écran et l'encodeur avaient fait de la seconde.

**Le constat.** Une image qui manque à l'arrivée a pu manquer à quatre endroits chez l'hôte, et le journal n'en départageait aucun. La capture : Windows a fait plus de mises à jour de l'écran que le fil n'en a prises, parce qu'il a repris l'image en retard. L'encodeur : il a produit plus de bits qu'on ne lui en demandait, et ses grosses images sont parties en rafale contre un lien qui ne les prenait pas. Les images clés : le journal en comptait, sans dire pourquoi chacune était partie, alors qu'une rafale d'images clés est la première chose à soupçonner quand des paquets se perdent en local. Et rien ne disait, pour un flux, le débit réellement donné à l'encodeur : ce que la personne demande sur le fil, moins la parité et le son.

**Ce qui est fait.**

- La capture compte les mises à jour de l'écran que Windows a repliées dans une image livrée tard (le nombre d'images accumulées, moins celle qu'on a prise), les attentes sur l'écran qui n'ont rien donné, et les images gardées pour la cadence puis remplacées par une plus neuve.
- L'encodeur compte les bits qu'il a réellement faits, quel que soit le sort des images ensuite (jetées parce que le lien était plein, ou trop grosses pour être découpées), les encodages qui n'ont pas encore rendu de paquet, et les paquets rendus ensemble.
- Chaque image clé est comptée par raison : ouverture du flux, demande du lecteur, trou à refermer après une image jetée, ou image que l'encodeur a faite de lui-même. Quand une demande attend encore, sa raison reste la première, et une image clé que l'encodeur fait alors la solde sans changer de raison. La liste image par image de la seconde marque chaque image clé avec sa raison, `k(player)`.
- Une ligne par seconde (`pace`) rassemble tout cela après la ligne existante : `capture: 60 images, 0 more updates of the screen folded into them, 2 waits gave nothing, 0 pointer only; encoder: 19.88 Mb/s made against 16.54 asked of it and 20.00 on the wire, ...; key frames: 1 opening a stream, 0 asked by the player, ...`.
- L'ouverture d'un flux dit le débit donné à l'encodeur, celui qui est demandé sur le fil et la part de parité. Quand le débit change en cours de session sans refaire l'encodeur, la ligne de chaque seconde suit le nouveau débit.

**Ce qui se voit.** Rien à l'écran. Dans le journal de l'hôte, tri `pace`.

**Comment la lire.** Un débit produit au-dessus du débit demandé pendant plusieurs secondes de suite : l'encodeur ne tient pas son budget, à corriger de son côté (contrôle de débit, taille de la réserve). Des mises à jour repliées : le fil de capture était en retard, à mettre en regard de la charge de l'ordinateur (`vitals`). Beaucoup d'images clés « asked by the player » : le lecteur perd des images, et la raison est dans son journal (`picture`). Des images clés « closing a hole » : c'est l'hôte qui a jeté une image, lien plein ou image trop grosse.

**Les essais.** La ligne d'une seconde dit exactement ce que la capture et l'encodeur ont fait, sur une seconde simulée de soixante images dont certaines prises en retard et certaines sans paquet ; la raison d'une image clé reste la première demandée, et une image clé que personne n'a demandée est celle de l'encodeur ; une session simulée de bout en bout écrit la ligne de chaque flux et sa ligne d'ouverture.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows. Le compte des mises à jour repliées se lit dans les informations que Windows donne avec chaque image (DXGI), qu'aucun essai d'ici ne peut produire.

## D255. Le journal dit ce qu'est l'ordinateur et ce que le processus a obtenu de Windows (2026-09-29, pendant MZ)

> Cinquième étape de l'inventaire du journal ([D254](#d254-le-journal-de-lhôte-dit-ce-que-la-capture-et-lencodeur-ont-fait-de-chaque-seconde-2026-09-29-pendant-mz)). Le journal disait ce que les programmes avaient fait ; il ne disait rien de la machine sous eux, ni de ce que Windows avait accordé aux programmes.

**Le constat.** Une même session ne se comporte pas de la même façon sur un portable sur batterie et sur une tour, avec Windows 10 et avec 11, avec un pilote graphique d'il y a un an et avec celui du mois. Rien de cela n'était écrit : les lignes existantes nomment la carte graphique, sans son pilote, et personne ne pense à dire l'ordinateur en envoyant un journal. Et les demandes faites à Windows pour la session (garder l'écran éveillé, minuteries à la milliseconde, priorités) n'étaient écrites que quand elles étaient refusées : une demande acceptée mais sans effet restait invisible (depuis Windows 10 2004, la minuterie fine ne vaut que pour le processus qui la demande, et Windows 11 ne la garantit plus à un processus dont la fenêtre est cachée ou réduite).

**Ce qui est fait.**

- Au début de chaque session, sur les deux ordinateurs, le service écrit une ligne `vitals` qui dit ce qu'est l'ordinateur : Windows, sa version et son numéro de build, le processeur et le nombre de processeurs logiques, la mémoire, le plan d'alimentation et le mode choisi par-dessus, le secteur ou la batterie, et chaque carte graphique avec le pilote installé pour elle et sa mémoire. Tout est lu dans le registre et par quelques appels de lecture, sans droit particulier, et ce qui ne se lit pas est simplement absent de la ligne. Les cartes viennent de la liste des pilotes d'affichage de Windows, pas de la carte qui sert à la session : le moteur dit déjà laquelle il utilise, et cette liste dit le pilote de chacune.
- Le moteur hôte écrit, une fois, ce qu'il a obtenu de Windows pour la session (« set up for the session : ... ») en plus des refus déjà écrits, et chaque fil du moteur qui rejoint une classe du planificateur multimédia le dit en ligne de chasse.
- Le moteur hôte et le lecteur chronomètrent douze attentes d'une milliseconde sur un canal où rien n'arrive, qui est comment leurs fils attendent une image ou une commande, et disent de combien elles se réveillent en retard (médiane, 95e centile, pire). Cela mesure ce que le processus reçoit vraiment des minuteries, quelle que soit la demande. Le coût est d'environ quinze millisecondes une fois par session, ou deux cents si les minuteries sont grossières.

**Ce qui se voit.** Rien à l'écran. Dans le journal, tri `vitals` (l'ordinateur), `engine` (le moteur hôte) et `player` (le lecteur).

**Comment la lire.** Une attente d'une milliseconde qui se réveille en médiane à moins d'une milliseconde de retard : les minuteries sont fines. À une quinzaine de millisecondes : elles ne le sont pas, la demande a été acceptée pour rien, et toute la cadence du processus en souffre. Un portable « on battery » avec le mode « Best power efficiency » explique à lui seul des images inégales.

**Les essais.** Les mots de la ligne de l'ordinateur, les cas où une donnée manque, la lecture des octets d'un texte de Windows, celle de la mémoire déclarée par un pilote et les noms des modes d'alimentation s'essaient sur tout système. La lecture du registre et des appels de Windows s'essaie sous Windows : elle dit au moins Windows, le nombre de processeurs et la mémoire. La mesure des réveils s'essaie partout : elle attend au moins le temps demandé et dit sa phrase.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur un vrai Windows, sauf sous Wine, qui répond avec ses propres valeurs. La liste des cartes vient du registre et peut garder une carte retirée ; le pilote générique de Windows est écarté quand une autre carte est là. La charge de la carte graphique n'est pas lue : les temps de décodage et d'encodage de chaque image disent déjà si elle ne suit plus.

## D256. Le journal suit la connexion Wi-Fi pendant la session (2026-09-29, pendant MZ)

> Sixième étape de l'inventaire du journal ([D255](#d255-le-journal-dit-ce-quest-lordinateur-et-ce-que-le-processus-a-obtenu-de-windows-2026-09-29-pendant-mz)). Le service demandait déjà à la carte Wi-Fi de ne pas aller regarder les autres réseaux pendant une session ([D230](#d230-le-wi-fi-reste-sur-son-canal-pendant-une-session-et-laffichage-ne-se-fie-plus-aux-numéros-de-windows-2026-09-25-pendant-mz)) ; il ne disait rien de la façon dont la connexion se portait.

**Le constat.** Une session qui saccade sur Wi-Fi laisse la même trace qu'une session qui saccade sur câble : rien dans le journal ne distinguait un signal qui faiblit, une carte qui change de point d'accès, une carte qui se déconnecte une seconde et se reconnecte, ou une carte qui va regarder les autres réseaux pendant cent millisecondes. Ce sont pourtant les causes les plus courantes de « des coupures même en local » quand un des deux ordinateurs est sur Wi-Fi.

**Ce qui est fait.** Le fil du service qui parle déjà à la carte pour la session écoute et regarde, avec la même poignée ouverte sur le service Wi-Fi de Windows :

- Il écoute maintenant aussi les notifications de la carte elle-même, en plus de celles du service de configuration. Chaque fois que la carte se connecte, échoue à se connecter, se déconnecte (avec le code de raison que Windows donne), passe d'un point d'accès à un autre, signale une liaison dégradée ou améliorée, ou voit sa radio changer d'état, une ligne (`wifi`) le dit. Chaque fois qu'elle regarde les autres réseaux autour, une ligne de chasse le dit : c'est ce qui la rend sourde un moment, et ce que d'autres programmes lui font faire quand ils demandent une liste de réseaux.
- Toutes les deux secondes, tant qu'une session est ouverte, une ligne de chasse (`wifi`) dit où en est la connexion de chaque carte connectée : qualité du signal sur cent, force reçue en dBm quand le pilote la donne, canal, norme (802.11ac, ax...), débits négocié en réception et en émission, et si le point d'accès a changé depuis la ligne d'avant. Ni le nom du réseau ni l'adresse du point d'accès ne sont écrits.
- Rien de cela n'est demandé à la carte au-delà de ce qu'un outil comme `netsh wlan show interfaces` lit : ce sont des questions de lecture, tous les deux secondes.

**Ce qui se voit.** Rien à l'écran. Dans le journal du service, tri `wifi`. Une ligne ressemble à : `the Wi-Fi card Intel(R) Wi-Fi 6 AX200 160MHz: signal 87 %, -52 dBm, channel 36, 802.11ac, receiving at 866 Mb/s and sending at 780 Mb/s`.

**Comment la lire.** Un signal sous 50 % ou une force reçue sous -70 dBm : la liaison est faible, et des pertes en sont la suite normale. Un débit négocié qui s'effondre d'une ligne à l'autre : la carte a changé de modulation parce que le signal s'est dégradé. « another access point » ou un mouvement de point d'accès : la carte a changé de borne, et elle est sourde pendant ce temps. « finished looking around at the other networks » dans une seconde de coupure : quelqu'un a demandé la liste des réseaux.

**Les essais.** Les mots de chaque ligne, le classement de ce qui est un événement de la session et de ce qui n'est que la carte qui regarde autour d'elle, le code de raison écrit en hexadécimal et omis quand il est nul, et le nom de chaque norme s'essaient sur tout système. La lecture de Windows et l'écoute n'ont pas pu être essayées : les ordinateurs d'essai n'ont pas de carte Wi-Fi.

**Ce qui n'est pas sûr.** Rien de cela n'a tourné sur une vraie carte Wi-Fi. Certains pilotes ne donnent pas la force reçue ou le canal : la ligne ne les porte alors pas. Deux secondes est un choix prudent pour ne pas déranger la carte, pas une mesure ; si des coupures apparaissaient aux mêmes instants que ces lectures, le premier réflexe serait de les espacer.

## D257. Les journaux gardent de quoi couvrir une longue session (2026-09-29, pendant MZ)

> Septième et dernière étape de l'inventaire du journal ([D256](#d256-le-journal-suit-la-connexion-wi-fi-pendant-la-session-2026-09-29-pendant-mz)). Écrire chaque seconde en détail ne sert à rien si le fichier se coupe avant qu'on le copie.

**Le constat.** Un fichier de journal qui dépasse 4 Mio est coupé et ne garde que ses derniers 256 Kio. Avec les lignes des étapes D250 à D256, un fichier de la fenêtre écrit de trois à quatre kilooctets par seconde à 60 images par seconde, et davantage à 144 : 4 Mio se remplissent en un quart d'heure, et juste après la coupure il ne reste qu'une minute de session. Une personne qui termine sa session à ce moment-là envoie un journal qui ne contient plus la saccade qu'elle cherche à montrer. C'est aussi ce que lisait la copie triée : elle ne remontait que sur 4 Mio, quelle que soit la taille du fichier.

**Ce qui est fait.**

- Un fichier n'est coupé qu'au-delà de 12 Mio, et il garde alors ses derniers 6 Mio : une vingtaine de minutes de détail à 60 images par seconde, en tout temps, et jusqu'à cinquante minutes avant la coupure suivante. La coupure recopie six mégaoctets une fois par heure environ, ce qui dure quelques millisecondes.
- La copie triée lit désormais tout le fichier, qui ne peut pas dépasser la limite, au lieu de ses quatre derniers mégaoctets. Elle rend toujours au plus 500 lignes par fichier : c'est le tri qui dit lesquelles, et une heure entre guillemets permet d'aller chercher un moment précis dans tout ce qui est gardé.
- Deux commentaires disaient encore que les lignes de chasse n'existent que dans un produit fait pour chasser. C'est faux depuis D191 : les deux voix sont écrites par toutes les versions. Ils le disent maintenant.

**Comment l'utiliser.** [MZ-PROTOCOLE.md](testing/MZ-PROTOCOLE.md) : pour une session courte, un seul tri sur chaque ordinateur, le même ; pour une session longue, l'aperçu `-level:debug` d'abord, qui dit quand quelque chose s'est passé, puis le détail de ces secondes-là avec l'heure entre guillemets. L'heure des journaux est l'heure universelle.

**Les essais.** Une coupure laisse le début du fichier annoncé comme retiré, la fin intacte et jamais une demi-ligne, avec les nouvelles limites.

**Ce qui reste ouvert.** Le journal ne date qu'à la seconde. Chaque ligne de chaque seconde porte les images par leur numéro, et les images perdues ou en retard se retrouvent par ce numéro entre l'hôte et le lecteur, mais deux événements de la même seconde ne se remettent pas dans l'ordre par l'heure.

## D258. La croix de l'hôte renvoie le client, qui ne revient plus (2026-09-29, pendant MZ)

> Dit par Victor : en prenant la main sur l'hôte et en cliquant la croix pour déconnecter le client, celui-ci est déconnecté puis reconnecté tout seul, en boucle. Impossible de vraiment l'exclure.

**Le constat.** La croix demande au service de l'hôte de renvoyer l'ordinateur d'en face, et le service se bornait à fermer la connexion. Le client ne voit alors aucune parole de l'hôte : le lien avec son propre service se ferme, ce que le lecteur lit comme un lien perdu. Un lien perdu est un accident, et la reprise de session le ramène aussitôt. Un hôte qui dit « au revoir » (`ByeReason`) est, au contraire, une décision que le client ne défait pas : la reprise ne s'applique qu'au lien perdu et à l'échec du moteur.

**Ce qui est fait.** Le service demande au moteur de la session de l'arrêter. Le moteur dit au revoir au lecteur sur le canal de contrôle, comme pour un arrêt du service, puis s'en va, et la session se ferme d'elle-même. La connexion n'est fermée d'office que si le moteur ne peut pas être prévenu, ou n'a pas fini au bout de trois secondes. Pour cela le registre des ordinateurs connectés garde le moteur de chaque session avec sa connexion.

**Ce qui se voit.** Le client dit que l'hôte a mis fin à la session, et ne se reconnecte pas. Pour revenir, la personne le décide.

**Les essais.** Un moteur prévenu reçoit l'ordre d'arrêt, et une session dont le moteur n'est pas là ne peut pas être renvoyée par lui, ce qui ramène à la fermeture de la connexion. Le reste (l'au revoir du moteur, sa lecture par le lecteur, l'absence de reprise) l'était déjà, par les essais de bout en bout de `zyr-host` et ceux de `zyr-session`. Rien de tout cela n'a tourné sur un vrai Windows.

**Ce qui reste ouvert.** Le client peut toujours se reconnecter de lui-même à la main, et l'hôte ne garde pas la mémoire de l'avoir renvoyé : une exclusion qui dure, jusqu'à ce que l'hôte la lève, serait une autre décision, sur les appareils autorisés.

## D259. Passer à la résolution de l'hôte en pleine session ne fige plus l'image (2026-09-29, pendant MZ)

> Dit par Victor : en passant, pendant une session, de la résolution du client à celle de l'hôte, le flux a gelé. Les deux journaux, lus en entier, montrent un moteur qui refait sans fin la même duplication d'écran.

**Le constat.** Le menu passe à « hôte ». Le service de l'hôte rend son bureau et rendort l'écran virtuel, puis dit que l'ordinateur montre du 1920x1080. Côté moteur, la capture perd sa duplication à cet instant (`0x887A0026`, l'accès est perdu) et la reprend en quatre millisecondes. Ensuite il n'y a plus une seule image jusqu'à la fin de la session, dix-sept secondes plus tard, et le moteur perd et refait la duplication environ 680 fois par seconde (6 842 arrêts non dits en dix secondes). Le processeur du moteur monte à trois quarts d'un cœur, celui de `csrss` aussi. Rien n'est écrit des trois lignes qui suivent d'ordinaire un changement d'écran : le moteur n'a pas entendu « filme cet écran », n'a pas relu la liste des écrans, n'a pas changé de cible. Il refaisait la duplication de la sortie qu'il avait gardée.

**Ce que le code en dit, et c'est une lecture, pas une mesure.** Trois choses s'additionnent.

- Le service ne dit au moteur de filmer « l'écran principal » que si ce n'est pas ce qu'il lui a dit en dernier. Or tant que le bureau est sur l'écran virtuel, l'écran principal est celui-là : un moteur qui n'a jamais su nommer l'écran virtuel a entendu « l'écran principal » pendant toute la session. Au retour sur l'écran réel, rien n'est renvoyé, et sa capture reste sur la sortie de l'écran endormi.
- Une duplication qui meurt à sa première image était refaite aussitôt, sur la même sortie tant que les listes de DXGI se disaient à jour, sans pause ni fin.
- Rien de tout cela ne se voyait ailleurs que dans le processeur : la capture « en reprise » ne donne pas l'alarme d'un écran muet.

**Ce qui est fait.**

- Le service renvoie l'ordre de filmer l'écran principal chaque fois qu'une session cesse d'être servie par l'écran que l'ordinateur fait pousser, même si c'est ce que le moteur a entendu en dernier : l'écran principal n'est plus le même.
- Une duplication qui meurt avant sa première image n'est plus refaite en boucle. Les essais s'espacent dès la deuxième fois de suite (5 ms, puis 25 ms au bout de 400 ms). Dès la troisième, la liste des écrans est relue d'une fabrique DXGI neuve, sans croire sa parole d'être à jour, et une session qui a demandé « l'écran principal » filme l'écran principal du moment. Tous les dix arrêts, le périphérique Direct3D est refait aussi. Une duplication qui a donné une image, ou attendu la suivante sans se plaindre, ferme la série : un écran qui s'arrête à chaque image parce qu'un programme le tient garde le comportement d'avant.
- Chaque ordre de filmer relit les écrans d'une fabrique neuve.
- Une ligne du journal, à rythme mesuré, dit la série : combien de fois de suite, si la sortie est rattachée au bureau, sa taille et sa place, et le bureau où l'on est.

**Ce qui n'est pas prouvé.** Le journal montre l'ordre qui manque et la boucle, pas ce que Windows répondait à chaque duplication. Si l'image gèle encore après ce changement, la ligne nouvelle dit l'état de la sortie au moment où elle meurt, et c'est elle qu'il faut lire.

**Les essais.** Le service renvoie l'ordre à un moteur à qui l'on n'avait jamais nommé l'écran endormi, et pas à un moteur que rien n'a servi de l'écran virtuel. La règle des séries (espacement, relecture, périphérique refait une fois par dixième, série fermée par une duplication qui marche) est essayée avec l'heure donnée en argument. Rien de tout cela n'a tourné sur un vrai Windows.

**Ce qui se voit.** Passer à la résolution de l'hôte en pleine session remet l'image dans la seconde, et un écran qui refuse de se laisser dupliquer n'emballe plus le processeur.

## D260. Un curseur qu'un programme dessine lui-même passe par son image (2026-10-08, pendant MZ)

> Dit par Victor : avec les outils de développement de Chrome en mode mobile, le curseur de l'hôte devient une bulle ; Parsec la montre, ZyrDesk garde la flèche ordinaire.

**Ce que [D151](#d151-la-forme-du-curseur-voyage-à-côté-de-limage-2026-09-05-pendant-m6) avait choisi, et son prix.** Le curseur qu'on voit est celui de l'ordinateur qui regarde, dans la forme de celui d'en face, nommée parmi les douze du système : « un mot et jamais une image ». Le prix était écrit : un curseur qu'un programme dessine lui-même ne ressemble à aucune des douze et rend la flèche. C'est lui qui se voyait ici. Faire passer une image demandait alors de patcher des moteurs empruntés ; le moteur est maintenant le nôtre, et son hôte lisait déjà l'image exacte du curseur à chaque changement de forme, pour la dessiner dans l'image en mode jeu.

**Le mélange, choisi par Victor.** Parsec envoie l'image de tous les curseurs. ZyrDesk garde le nom pour les formes du système, que l'ordinateur qui regarde continue de dessiner lui-même, nettes et à sa taille, et n'envoie l'image que d'un curseur qu'aucune ne nomme. Le défaut de la route de Parsec, un curseur à la taille de l'écran d'en face, ne touche donc que ces curseurs-là, et il est corrigé : l'image est mise à l'échelle où l'écran d'en face est montré, comme ce qu'elle désigne, entre le quart et le quadruple de sa taille. Une image en couleurs est lissée ; un curseur qui inverse l'écran est agrandi pixel par pixel, un pixel entre deux inversions ne voulant rien dire.

**Comment.**

- À chaque changement de forme, le moteur hôte demande à Windows si le curseur est une des formes du système, comme le service le fait déjà pour la nommer (`zyr-system`). Si non, son image part au lecteur ; si oui, il dit seulement qu'il a un nom. Rien ne part tant que ça ne change pas : le sablier animé du système ne coûte rien.
- L'image voyage sur le flux de contrôle du moteur, en morceaux qui tiennent dans un message (`PointerNamed`, `PointerPiece`). `MEDIA_VERSION` passe à 3 : les deux PC se mettent à jour ensemble.
- Le lecteur rassemble l'image et en fait un curseur prêt pour Windows, à la bonne échelle. La fenêtre en fait un vrai curseur local, donc sans retard sur la main, une seule fois par image, et le met à la place de la forme nommée. Le mode jeu et le curseur que Windows dessine pendant qu'on déplace une fenêtre ([D152](#d152-le-curseur-den-face-réapparaissait-pendant-quon-déplace-une-fenêtre-et-cest-windows-qui-le-dessine-2026-09-06-pendant-m6)) passent avant.
- Le moteur hôte s'appuie maintenant sur `zyr-system`, ce que les couches permettent au moteur ; la carte de `zyr-layers` le dit.

**Ce qui se voit.** La bulle de Chrome, un pinceau, un viseur : le curseur a la forme que le programme lui donne, sans retard. Les curseurs ordinaires ne changent pas. Un curseur animé qu'un programme dessine envoie une image par étape de son animation, quelques kilo-octets chacune.

**Les essais, et ce qui n'est pas prouvé.** Une image plus grosse qu'un message traverse une vraie session, du moteur hôte au lecteur, et arrive entière ; la mise à l'échelle, les masques et le rassemblement des morceaux sont essayés à part. Rien n'a tourné sur un vrai Windows : la comparaison avec les formes du système dans le moteur hôte et la fabrication du curseur par Windows se vérifient à l'usage. Le journal du client dit, à rythme mesuré, « the far pointer is drawn by its program » avec la taille de l'image reçue, et celui de l'hôte compte en fin de session les fois où le curseur est devenu nommé ou dessiné (« pointer told »).

## D261. Les paquets d'une image passent les tubes locaux d'un seul coup (2026-10-10, pendant MZ)

> Première étape d'une passe sur la latence et la fluidité, surtout à travers Internet, demandée par Victor. Répond à la piste laissée par [D227](#d227-la-fluidité-se-mesure-image-par-image-à-chaque-étape-du-trajet-2026-09-25-pendant-mz) : « le moteur hôte écrit chaque paquet séparément dans le tube ».

**Le constat, lu dans le code.** Une image traverse deux tubes locaux : du moteur hôte au service de l'hôte, puis du service du client au lecteur. Les deux écrivaient paquet par paquet, une écriture pour chacun. Or sous Windows un tube nommé, tel que la bibliothèque des entrées et sorties le mène (`mio`), n'accepte qu'une écriture à la fois : la suivante attend que Windows ait dit, par la file des achèvements, que la précédente est finie, et que le fil soit revenu la chercher. Une image de 70 Ko, une soixantaine de paquets avec sa réparation, attendait donc une soixantaine de ces allers-retours sur chaque ordinateur ; une image clé de plusieurs centaines de paquets, autant de centaines. Le dernier paquet d'une image, celui qui la rend entière, sortait le dernier de cette file.

**Ce qui est fait.**

- Le lien local sait écrire plusieurs trames à la suite en une seule écriture (`send_all`). Le format sur le tube ne change pas : de l'autre côté, rien ne distingue une trame écrite seule d'une trame écrite avec d'autres.
- Le moteur hôte écrit tous les paquets d'une image d'un coup.
- Le service du client écrit d'un coup tout ce qui attend pour le lecteur, jusqu'à 256 Ko par écriture : ce qui sort ensemble du tunnel, une image qui arrive en rafale, passe ensemble.

**Ce qui se lit dans le journal.** La ligne `tunnel` du client dit maintenant en combien d'écritures les paquets sont passés vers le lecteur, et le temps de chacune : `onto the link 3600 datagrams, ... in 62 writes of 0.05/0.30 ms`. La ligne `link` de l'hôte, qui chronométrait déjà l'écriture d'une image entière, garde sa forme et devrait baisser.

**Les essais.** Des trames écrites ensemble arrivent une à une, dans l'ordre ; une trame trop longue au milieu d'un lot n'en laisse partir aucune. La file du client rend ce qui attend jusqu'à la limite demandée, la première trame quelle que soit sa taille. L'essai du moteur hôte dont le lien prend du retard attend maintenant trois secondes au lieu d'une avant de lire lentement : écrites d'un coup, les images remplissent moins vite la réserve du système sous Linux, et il fallait plus longtemps pour que le lien déborde.

**Ce qui n'est pas mesuré.** Le gain se lit sur un vrai Windows, dans les lignes `link` de l'hôte et `tunnel` du client ; il n'a pas pu l'être ici.

## D262. L'ordinateur qui regarde n'acquitte plus qu'un paquet sur seize (2026-10-10, pendant MZ)

> Deuxième étape de la passe sur la latence ([D261](#d261-les-paquets-dune-image-passent-les-tubes-locaux-dun-seul-coup-2026-10-10-pendant-mz)). Était écrit dans [NETWORK.md](NETWORK.md) comme reste à faire.

**Le constat.** QUIC fait acquitter un paquet sur deux. L'image n'en a aucun besoin, puisque rien ne la renvoie ; mais l'ordinateur qui regarde acquittait quand même, à 40 Mb/s, quelque deux mille cinq cents fois par seconde. Sur un câble, c'est du bruit. Sur un Wi-Fi, c'est un coût réel : l'air est partagé dans les deux sens, et chaque petit paquet montant attend son tour comme un paquet de l'image, qui attend d'autant. Les essais à travers Internet de [D228](#d228-les-images-saffichent-au-rythme-de-lécran-une-par-rafraîchissement-2026-09-25-pendant-mz) à [D230](#d230-le-wi-fi-reste-sur-son-canal-pendant-une-session-et-laffichage-ne-se-fie-plus-aux-numéros-de-windows-2026-09-25-pendant-mz) avaient justement le client en Wi-Fi.

**Ce qui est fait.** L'ordinateur qui envoie l'image (le service de l'hôte, et le relais pour ce qu'il porte) demande à celui qui la reçoit, par l'extension de fréquence d'acquittement de QUIC que les deux bouts connaissent, d'acquitter tous les seize paquets, tout de suite quand il en manque un, et au plus tard après le délai habituel de 25 ms. L'ordinateur qui regarde garde le réglage ordinaire pour ce qu'il envoie : ses touches et sa souris sont acquittées comme avant.

**Ce que ça coûte.** Rien à l'image. Les flux fiables (messages du moteur, canal ZyrDesk) peuvent attendre au plus les 25 ms habituels de plus avant qu'un paquet perdu soit renvoyé, ce que le transport faisait déjà pour un paquet seul. L'aller-retour mesuré par le transport retire le délai d'acquittement que l'autre bout déclare, et reste juste.

**Ce qui se lit dans le journal.** Dans la ligne `tunnel` du client, les paquets envoyés (« packets sent ») doivent tomber d'environ huit fois pendant qu'une image passe.

**Les essais.** Trois cents paquets arrivés un à un, comme une route plus étroite que l'ordinateur les livre, ne donnent plus qu'une trentaine de paquets en retour au plus ; sans le réglage, l'essai en compte cent cinquante-neuf et échoue.

**Ce qui n'est pas mesuré.** L'effet sur la régularité de l'image en Wi-Fi ne se mesure que sur les deux PC : les lignes `tunnel` et `wifi` du client le diront.

## D263. L'encodeur NVIDIA regarde l'image en quart de taille avant de l'encoder (2026-10-10, pendant MZ)

> Troisième étape de la passe sur la latence ([D262](#d262-lordinateur-qui-regarde-nacquitte-plus-quun-paquet-sur-seize-2026-10-10-pendant-mz)).

**Le constat.** NVENC encodait en une passe : son contrôle de débit découvre ce que contient une image en la dépensant. Une image qui change beaucoup d'un coup (une fenêtre qu'on ouvre, un défilement) sort alors plus grosse que sa part du débit, et part en une rafale qu'un lien étroit ne prend pas : c'est elle qui se perd en route, et sa perte coûte une image clé. Sunshine encode par défaut en deux passes, la première sur l'image en quart de taille, et sa documentation dit qu'une seule passe fait dépasser le débit et perdre des paquets. NVIDIA recommande la même chose pour le jeu à distance. La ligne `pace` de l'hôte compare déjà le débit produit au débit demandé ([D254](#d254-le-journal-de-lhôte-dit-ce-que-la-capture-et-lencodeur-ont-fait-de-chaque-seconde-2026-09-29-pendant-mz)).

**Ce qui est fait.** NVENC reçoit `multipass qres`. Une carte ou un pilote qui le refuse ouvre l'encodeur une seconde fois en une seule passe, comme avant, de la même façon qu'AMF et Quick Sync retentent déjà avec une option changée.

**Ce que ça coûte.** Un peu de temps d'encodage, la première passe portant sur un quart des pixels. Combien, rien ici ne le mesure : la ligne `pace` le dira dans le temps d'encodage de chaque image.

**Les essais.** Les options de NVENC contiennent la première passe pour les trois codecs, et la seconde tentative ne change que celle-là.

**Ce qui n'est pas mesuré.** Rien de cela n'a tourné sur une carte NVIDIA ici : la ligne `pace` de l'hôte dira le temps d'encodage, et si le débit produit colle mieux au débit demandé.

## D264. Le service passe devant les autres programmes pendant une session (2026-10-10, pendant MZ)

> Quatrième étape de la passe sur la latence ([D263](#d263-lencodeur-nvidia-regarde-limage-en-quart-de-taille-avant-de-lencoder-2026-10-10-pendant-mz)). Était écrit dans [NETWORK.md](NETWORK.md) comme reste à faire, pour les fils du tunnel.

**Le constat.** Chaque paquet d'une session traverse le service des deux ordinateurs : du tube du moteur au tunnel sur l'hôte, du tunnel au tube du lecteur sur le client. Le moteur hôte se met depuis longtemps devant les programmes de l'écran ([D255](#d255-le-journal-dit-ce-quest-lordinateur-et-ce-que-le-processus-a-obtenu-de-windows-2026-09-29-pendant-mz)) ; le service, lui, gardait la priorité ordinaire d'un service. Sur un hôte occupé, un jeu ou un rendu qui prend tous les processeurs, chaque image attendait donc son tour derrière lui dans le service, juste après en être passée devant dans le moteur. Windows 11 peut en plus prendre un programme sans fenêtre pour un programme dont la vitesse ne compte pas : il le fait tourner sur ses coeurs les plus lents, à fréquence réduite, et laisse ses minuteries se réveiller un tic entier en retard.

**Ce qui est fait.** Dès qu'une session s'ouvre, dans un sens ou dans l'autre, le service se met en priorité haute, comme le moteur hôte, demande à Windows de ne jamais le ralentir pour économiser l'énergie ni retarder ses minuteries, et demande des minuteries à la milliseconde. Après la dernière session, tout est rendu tel quel. C'est fait au même endroit que la demande faite au Wi-Fi ([D230](#d230-le-wi-fi-reste-sur-son-canal-pendant-une-session-et-laffichage-ne-se-fie-plus-aux-numéros-de-windows-2026-09-25-pendant-mz)), par la brique de plateforme (`zyr-system`), qui ne fait rien hors de Windows.

**Ce que ça coûte.** Le service ne travaille que quand un paquet passe : quelques pour cent d'un coeur à 40 Mb/s. Son fil qui compte la charge de l'ordinateur ([D252](#d252-le-journal-dit-ce-que-fait-lordinateur-lui-même-seconde-par-seconde-2026-09-29-pendant-mz)) reste le dernier du service.

**Ce qui se lit dans le journal.** Une ligne `priority` à l'ouverture de la première session : « set up for the sessions: before the computer's other programs, never slowed down to save power, timers to the millisecond », ou ce qui a été refusé.

**Les essais.** Sous Windows (CI) : deux sessions ouvertes mettent le programme en priorité haute, la fermeture de la première la garde, celle de la dernière rend la priorité d'avant.

## D265. Le débit suit ce que la route porte (2026-10-10, pendant MZ)

> Cinquième étape de la passe sur la latence ([D264](#d264-le-service-passe-devant-les-autres-programmes-pendant-une-session-2026-10-10-pendant-mz)), et la plus importante à travers Internet. Revient sur D11 (« pas de bitrate adaptatif en v1 »), décidé quand le protocole était celui de Moonlight, ce que [D219](#d219-zyrdesk-aura-son-propre-moteur-dédié-aux-performances-2026-09-23-pendant-m6) avait déjà rouvert.

**Le constat.** Le débit était celui du curseur, quoi que la route en dise. Quand une route porte moins, une box dont la montée est plus étroite, un Wi-Fi qui faiblit, un réseau partagé, le lien le plus étroit garde en file ce qu'il ne passe pas : chaque image arrive un peu plus tard que la précédente, jusqu'à ce que la file déborde et perde des images par paquets entiers, que la réparation ne rattrape pas et qui coûtent chacune une image clé, plus grosse, sur une route déjà pleine. Les 20 % de réparation ajoutent encore à ce qui ne passe pas. Rien dans le produit ne pouvait en sortir, sinon la main de la personne sur le curseur. Ni Moonlight ni Sunshine n'adaptent leur débit ; GeForce NOW, Parsec et Steam le font, sans dire comment.

**Ce qui est fait.** Le calcul publié par Tencent pour son jeu à distance (Pudica, NSDI 2024), simplifié, dans une brique pure, `zyr-media::road`, essayée contre une route simulée :

- Chaque image part de l'hôte d'un bloc. Le lecteur en connaît l'heure de départ, sur l'horloge de l'hôte, et l'heure d'arrivée de son premier et de son dernier paquet, sur la sienne. Le temps le plus court qu'un premier paquet a mis sur les dix dernières secondes est la route vide ; le temps du dernier paquet, moins celui-là, est ce que l'image a passé à attendre et à se faufiler dans le lien le plus étroit. Rapporté au temps entre deux images, c'est le remplissage de ce lien : au-delà de un, chaque image met plus longtemps à passer qu'il n'en faut à la suivante pour partir. Les deux horloges n'ont jamais à s'accorder, leur écart s'en allant avec le plus court.
- Trois images de suite au-delà de un, et la moyenne du dernier cinquième de seconde aussi, ou trois images perdues dans la seconde : le lecteur demande au moteur hôte de rester sous 85 % de ce qui arrive vraiment, en ne retirant jamais plus de la moitié ni moins de 15 % d'un coup, et jamais sous 3 Mb/s (sauf si la personne demande moins). Rien n'est redécidé pendant la demi-seconde qui suit, le temps que l'encodeur suive et que la file se vide.
- Les images qui attendent derrière une image clé, plusieurs images à elle seule, ne comptent pas contre la route tant qu'elles s'écoulent, une demi-seconde au plus.
- Une route calme fait remonter le plafond : de 25 % toutes les deux secondes loin de ce que la route a porté au dernier remplissage, de 8 % toutes les six secondes près de lui, jamais au-dessus de 95 % de ce débit pendant les trente secondes qui suivent ; un flux qui use son plafond sur une route presque vide oublie ce qu'elle a porté. Le plafond disparaît en atteignant le débit choisi.
- Changer le débit à la main efface le plafond, des deux côtés : le choix de la personne est à essayer.
- Le lecteur dit le plafond au moteur hôte par un message nouveau du flux de contrôle (`Ceiling`). `MEDIA_VERSION` passe à 4 : les deux PC se mettent à jour ensemble. Le moteur hôte encode sous le plus petit du débit voulu et du plafond, moins la réparation et le son, comme avant ; le tunnel suit ce qu'il sert.
- Pour 1/60 de seconde entre deux images au moins, même à 144 images par seconde : l'irrégularité propre d'une route y serait sinon prise pour une route pleine.

**Ce que ça coûte, et ce qui reste.** Rien sur une route qui porte le débit choisi : aucune décision : l'essai de bout en bout à 20 Mb/s en 1080p, sans perte provoquée, ne lit jamais la route à plus de 18 %. Sur une route qui ne le porte pas, l'image est moins nette, et fluide. Mais l'encodeur NVIDIA, tel que FFmpeg le mène, repart d'une image clé à chaque changement de débit : en attendant l'étape suivante, qui l'en dispense, chaque changement en coûte une, petite, puisque la réserve de l'encodeur tient une image. AMF et Media Foundation refont leur encodeur à chaque changement, comme quand la personne bouge le curseur.

**Ce qui se lit dans le journal.** Sous `player`, chaque changement et sa raison : « pictures kept arriving slower than they left, the road 134 % full: the host is asked to keep under 17250 kb/s, with 20300 kb/s arriving », ou « the road stayed calm: ... ». Chaque seconde, en chasse : « road: 60 pictures, the road 35 % full on average and 80 % at worst, 21400 kb/s arrived, no ceiling ». Sous `engine` côté hôte : « the player finds the road bears 17250 kb/s », puis la ligne habituelle du nouveau débit.

**Les essais.** Contre une route simulée : une route qui porte le débit ne change rien en trente secondes ; une route deux fois trop étroite fait tomber le plafond en moins d'un quart de seconde, sous ce qu'elle porte, et il y reste avec au plus trois changements en trente secondes ; une route qui s'élargit efface le plafond ; une image clé dix fois plus grosse ne fait rien tomber ; des images perdues le font tomber ; rien n'est décidé avant une demi-seconde de mesure ; le choix de la personne efface le plafond ; jamais sous 3 Mb/s ; les horloges qui reviennent à zéro ne changent rien. Côté hôte, une vraie session : le plafond baisse le débit sans refaire le flux, un plafond au-dessus du choix ne change rien, et le choix de la personne le lève. Le message fait l'aller-retour du flux de contrôle.

**Ce qui n'est pas mesuré.** Rien de cela n'a couru sur une vraie route étroite. Les seuils viennent de Pudica et de WebRTC, et se règlent sur les journaux : une ligne `road` qui dépasse souvent 100 % sans plafond, ou des plafonds sur une route qui portait tout, sont ce qu'il faut regarder.

## D266. Les prises du tunnel gardent aussi de la place pour ce qui part (2026-10-10, pendant MZ)

> Sixième étape de la passe sur la latence ([D265](#d265-le-débit-suit-ce-que-la-route-porte-2026-10-10-pendant-mz)). Complète [D251](#d251-la-connexion-directe-garde-de-la-place-pour-ce-qui-arrive-et-le-journal-dit-combien-2026-09-29-pendant-mz), qui ne l'avait fait que pour ce qui arrive.

**Le constat.** Une image est remise au système d'un bloc, une image clé de plusieurs centaines de paquets à la fois. Ce que la prise garde de ce qui part était laissé à la valeur du système, 64 Ko sous Windows : au-delà, le système répond qu'il ne prend plus rien, et le transport attend qu'on lui dise qu'il peut, paquet après paquet, pendant que la carte envoie ce qu'elle a. Sunshine demande un mébioctet pour ses images, après avoir mesuré des envois bloqués cinq à dix millisecondes avec la valeur du système.

**Ce qui est fait.** Toute prise du tunnel, de sa jonction et de ses branches de relais demande un mébioctet pour ce qui part, à côté des huit pour ce qui arrive. Le journal disait déjà ce que le système accorde dans les deux sens ; une ligne d'événement le dit désormais aussi quand il accorde moins que demandé pour ce qui part.

**Les essais.** Une prise du transport garde plus de place pour ce qui part qu'une prise ordinaire (échoue sans la demande) ; la phrase du journal passe en événement quand l'un des deux sens a moins que demandé.

**Ce qui n'est pas mesuré.** Sous Linux le système plafonne la demande, et l'essai le voit ; sous Windows, la ligne « the system holds ... of what leaves » de chaque ouverture dira ce qui est accordé.

## D267. Les enceintes de l'hôte se coupent aussi depuis le bouton flottant (2026-10-12, pendant MZ)

**Ce que Victor a demandé.** Pouvoir choisir pendant la session si le son sort ou non sur le PC physique de l'hôte, sans repasser par les réglages.

**Ce qui est fait.** Une ligne « Enceintes de l'hôte » (Allumées / Coupées) dans le menu du bouton flottant, entre le son d'ici et le clavier. Elle pose la même demande que celle de l'ouverture ([D64](#d64-couper-le-son-den-face-se-décide-du-côté-qui-regarde-2026-08-27-pendant-m4)), sur la même voie : rien ne change du mécanisme ni des dialogues entre deux versions.

**Ce qui se voit.** L'interrupteur part du réglage de l'accueil à chaque session. Il ne bascule que si l'hôte a obéi : un refus s'affiche et la ligne reste où elle était, pour ne jamais dire que la pièce est silencieuse quand elle ne l'est pas. Un changement fait ici est écrit dans le réglage de l'accueil, comme le presse-papiers, pour que les deux ne se contredisent pas.

## D268. L'hôte n'envoie jamais plus d'images par seconde que la session n'en demande (2026-10-12, pendant MZ)

**Ce que Victor a vu.** Le voyant du réseau allumé en permanence pendant une session en réseau local, avec des « pertes d'images ».

**Ce que le journal disait.** Aucune perte sur le chemin, 0,7 ms de réseau. Mais l'écran de l'hôte rendait 65 à 82 images par seconde, par rafales, pour une session à 60, et l'hôte en envoyait 65 à 68. La règle de la cadence laissait partir une image dès que sept huitièmes de période s'étaient écoulés depuis la précédente, ce qui plafonnait l'envoi à 8/7 de la cadence demandée, soit 68,6 images par seconde. Le lecteur n'en montre qu'une par rafraîchissement : les autres attendaient derrière, jusqu'à 25 ms de plus entre l'arrivée et l'écran (57 à 74 ms de la capture à l'écran, contre 40 dans la session suivante), puis étaient remplacées. Ces 9 à 12 % d'images remplacées comptent comme un réseau qui tremble, et allumaient le voyant.

**Décision : les images capturées tiennent la cadence sur la durée.** Chaque image qui part réserve une période sur une grille, et une image ne peut prendre qu'un quart de période d'avance sur cette grille. La règle des sept huitièmes reste pour l'écart entre deux images. Un écran au rythme demandé n'attend jamais : son irrégularité tient dans ce quart, et une image en retard déplace la grille plutôt que de faire attendre les suivantes. Un écran plus rapide, par rafales ou de peu, est envoyé à la cadence demandée et pas au-delà.

**Ce que ça change pour un écran à peine plus rapide.** Il prend de l'avance jusqu'à attendre, au plus une période, puis une image est laissée de côté. C'est l'image que le lecteur aurait jetée, avec la même attente : l'écran de l'ordinateur qui regarde ne montre pas plus d'images que son rafraîchissement. Rien n'est perdu, et l'encodage comme le débit de cette image sont économisés.

**Ce qui se voit.** Le voyant du réseau ne s'allume plus pour des images que l'hôte envoyait en trop. Dans le journal, la ligne `pace` de l'hôte compte 60 images par seconde au plus, et la ligne `flow` du lecteur ne compte presque plus d'images remplacées. Les essais de la cadence vérifient un écran à 144 Hz, un écran par rafraîchissement irrégulier, un écran à 60,1 Hz et une image en retard au milieu d'un écran régulier.

## D269. La grille de la cadence ne tient que l'écran qui déborde (2026-10-13, pendant MZ)

> Corrige [D268](#d268-lhôte-nenvoie-jamais-plus-dimages-par-seconde-que-la-session-nen-demande-2026-10-12-pendant-mz) : le plafond reste, mais seulement là où il sert.

**Ce que le journal suivant a montré.** Le voyant ne s'allume plus, et le lecteur ne remplace plus qu'une image par seconde. Mais l'hôte retenait parfois ses images 5 à 17 ms, une seconde durant, sur un écran qui donnait ses 60 images à l'heure. La grille de D268 garde la trace de chaque image partie : une seule image en retard la décale, et toutes les suivantes, à l'heure, l'attendent d'autant, jusqu'à ce que l'écran s'arrête. Une session à travers Internet a payé 4 à 5 ms de plus de la capture à l'écran pendant ces secondes-là.

**Décision : la grille ne vaut que pour un écran qui déborde.** Un écran déborde quand il a donné plus d'images que la cadence sur les huit dernières périodes, au quart de période près. Seul celui-là est tenu à la grille. Les autres reviennent à la règle d'avant D268 : une image part dès que sept huitièmes de période sont passés depuis la précédente, et la grille repart de chaque image partie, donc oublie aussitôt un retard. Un écran à peine plus rapide que la cadence ne déborde pas, et part comme il vient, comme avant D268.

**Ce qui se voit.** Les images retenues par l'hôte (`h` dans la ligne `pace`) ne reviennent que lorsque l'écran donne vraiment plus que la cadence. Un essai rejoue ce que le journal montrait : une rafale, puis l'écran à son rythme, et vérifie que les images d'après repartent sans attendre.

## D270. La cadence de l'hôte compte depuis l'image filmée, et l'affichage du client se mesure en deux temps (2026-10-13, pendant MZ)

> Reprend [D269](#d269-la-grille-de-la-cadence-ne-tient-que-lécran-qui-déborde-2026-10-13-pendant-mz).

**Ce que le journal a montré, côté hôte.** Des suites d'images retenues 12, puis 10, 8, 6 et 4 ms, une image sur deux ou trois, sur un écran qui tournait à 60 images par seconde. Deux causes. L'écran donne parfois une image en double, deux millisecondes après la précédente. La règle des sept huitièmes de période se comptait depuis le départ de l'image précédente, et une image retenue part en retard : la suivante, filmée à l'heure, attendait donc d'autant, la suivante un peu moins, sur une demi-douzaine d'images. Et une seule image en double suffisait à faire passer l'écran pour débordant, donc à le tenir à la grille de D268.

**Décision.**

- La règle se compte depuis le moment où l'image précédente a été filmée, et non depuis son départ. Une image filmée trop tôt attend une période entière après celle-là, et la suivante, si elle arrive à l'heure, la remplace : c'est l'image en double qui est laissée de côté, et le rythme ne bouge pas.
- Un écran ne déborde que s'il a donné au moins une image de plus que seize périodes n'en tiennent, au quart de période près. Une image en double de temps en temps n'y suffit plus ; une rafale ou un écran nettement plus rapide, oui.

**Côté client, ce qui manquait pour conclure.** Sur un des PC, afficher une image prend 16,7 ms à chaque fois, au lieu de 0,1 ms ailleurs, et les paquets attendent d'autant avant d'être lus. Le journal ne disait pas si c'est la préparation de l'image ou l'appel qui la remet à Windows qui attend. Une ligne `present:` par seconde, sous l'étiquette du lecteur, donne maintenant les deux temps à part, les codes que Windows a rendus autres qu'un simple succès, et pourquoi il refuse de dire ce que l'écran a montré. Une ligne à la création de l'affichage dit sur quel écran est la fenêtre, à quelle fréquence, et combien d'images la carte peut mettre en attente.

**Les essais.** Un écran à l'heure qui donne une image en double toutes les demi-secondes ne retient que ces images-là : 20 sur 10 secondes, contre 239 avant. L'essai échoue avec la règle d'avant.

## D271. Le client ne laisse jamais plus de deux images attendre l'écran (2026-10-13, pendant MZ)

> Reprend [D270](#d270-la-cadence-de-lhôte-compte-depuis-limage-filmée-et-laffichage-du-client-se-mesure-en-deux-temps-2026-10-13-pendant-mz).

**Ce que le journal a montré.** Sur le PC client où afficher une image prenait 16,7 ms, la préparation de l'image prend 0 ms : c'est l'appel qui la remet à Windows qui attend, un rafraîchissement d'écran entier, à presque chaque image. Ce PC ne dit pas non plus ce que l'écran a montré, si bien que la cadence du client présente chaque image dès qu'elle est décodée. L'écran y prend les images une par rafraîchissement, sans garder seulement la plus récente : la file que Direct3D permet, trois images, se remplit à la première rafale et ne se vide plus. Chaque image s'affiche alors jusqu'à trois rafraîchissements après avoir été prête, et le fil de l'image, bloqué dans l'appel, lit les paquets du réseau d'autant plus tard.

**Décision.**

- La fenêtre de session demande à Windows de lui signaler chaque image que l'écran a prise, et n'en laisse jamais plus de deux attendre : celle du prochain rafraîchissement, et celle qui la remplace quand la cadence le décide.
- Quand deux images attendent déjà, la suivante reste dans la cadence au lieu d'être remise à Windows. Le fil de l'image redemande à l'écran une milliseconde plus tard, sans jamais bloquer, et lit les paquets pendant ce temps. Si une image plus récente arrive entre-temps, c'est elle qui part.
- Seule l'image redessinée après un changement de taille de la fenêtre attend sur place, 100 ms au plus.

**Ce qui se voit.** Jusqu'à un rafraîchissement de délai en moins à l'écran sur un PC comme celui-ci, et des paquets lus dès qu'ils arrivent. Une image doublée par une plus récente avant d'avoir pu partir compte comme perdue, ce qu'elle est : l'écran n'aurait pas pu la montrer.

**Pour le prochain journal.** La ligne `present:` dit maintenant comment l'écran a montré les images (composées par Windows, posées directement sur l'écran, ou rien de dit), combien ont attendu de la place et combien de temps. La ligne qui dit sur quel écran est la fenêtre revient à chaque changement de taille, pour ne plus se perdre en tête d'un long journal.

**Les essais.** Une image qui trouve l'écran plein n'est pas dessinée, le fil se réveille une milliseconde plus tard, une image plus récente prend sa place, et elle part dès que l'écran a de la place.

## D272. Quand l'écran prend les images directement, une seule l'attend (2026-10-13, pendant MZ)

> Reprend [D271](#d271-le-client-ne-laisse-jamais-plus-de-deux-images-attendre-lécran-2026-10-13-pendant-mz).

**Ce que le journal a montré.** Sur le PC client concerné, toutes les images vont directement à l'écran, sans passer par le compositeur de Windows. L'appel qui remet une image à Windows y attend toujours un rafraîchissement entier, alors que le signal de D271 n'a jamais dit que la file était pleine : dans ce mode, ce signal ne suit pas ce que l'écran a vraiment pris. Les statistiques habituelles de la fenêtre restent vides, mais celles que Windows donne pour la vidéo répondent.

**Décision.**

- Quand Windows dit que l'écran prend les images directement, et qu'il a compté depuis moins d'un dixième de seconde la dernière image montrée, aucune image n'est remise tant qu'une autre attend encore l'écran. L'image suivante patiente dans la cadence, la plus récente remplaçant l'autre, comme en D271.
- Si Windows cesse de compter, la règle se tait d'elle-même : une image n'est jamais retenue sur un compte figé.

**Pour le prochain journal.** La ligne `present:` dit maintenant combien d'images attendaient l'écran après chaque envoi, combien de temps après un rafraîchissement l'appel est revenu, et combien de fois les statistiques de la fenêtre ont daté l'écran ou sont restées vides. Si la file ne se compte pas non plus dans ce mode, ces chiffres le diront, et la suite se décidera dessus.

## D273. Le client retire D271 et D272, et lit les temps de l'écran par les statistiques vidéo (2026-10-13, pendant MZ)

> Retire [D271](#d271-le-client-ne-laisse-jamais-plus-de-deux-images-attendre-lécran-2026-10-13-pendant-mz) et [D272](#d272-quand-lécran-prend-les-images-directement-une-seule-lattend-2026-10-13-pendant-mz).

**Ce que le journal a montré.** Sur le PC client où les images vont directement à l'écran, aucune image n'attend l'écran quand l'appel qui la remet à Windows revient : cet appel attend simplement que l'écran l'affiche, comme une synchronisation verticale. La file de trois images supposée par D271 n'existe pas. La règle de D272 a même ajouté un rafraîchissement de retard dans les secondes où elle s'est déclenchée (48 ms de la capture à l'écran au lieu de 34). Les statistiques habituelles de la fenêtre y restent vides, mais celles que Windows tient pour la vidéo datent bien l'écran.

**Décision.**

- Tout ce qu'avaient ajouté D271 et D272 est retiré : le signal de file pleine, l'attente de place et la règle d'une image à la fois.
- Quand les statistiques de la fenêtre restent vides, le client lit les mêmes informations dans les statistiques vidéo. Sa cadence connaît alors le rythme de l'écran, juge chaque image (à l'heure, en retard) et rattrape un rafraîchissement de retard quand il le peut, ce qu'elle ne faisait jamais sur ce PC.
- La cadence compte une image comme remise au moment où le client la confie à Windows, et non au retour de l'appel, qui peut attendre l'affichage.

**Pour le prochain journal.** La ligne `present:` dit combien de fois l'écran a été daté par la fenêtre, par les statistiques vidéo ou pas du tout, et la ligne `pacing` du client doit maintenant compter des images à l'heure ou en retard au lieu de zéros.

## D274. Une cadence que l'écran ne date plus est abandonnée (2026-10-13, pendant MZ)

> Reprend [D273](#d273-le-client-retire-d271-et-d272-et-lit-les-temps-de-lécran-par-les-statistiques-vidéo-2026-10-13-pendant-mz).

**Ce que le journal a montré.** Quand la fenêtre de session passe par le compositeur de Windows (au retour depuis la barre des tâches), l'écran date ses rafraîchissements et la cadence du client en apprend le rythme. Dès que la fenêtre repasse directement à l'écran, plus rien ne date l'écran, pas même les statistiques vidéo de D273, et la cadence gardait le rythme appris, que plus rien ne recalait. Elle retenait donc des images pour des fenêtres placées sur un rythme qui glissait doucement par rapport au vrai : la moitié des images attendaient un rafraîchissement de plus, et un saut de 26 ms revenait à peu près chaque seconde, quand les deux rythmes se croisaient. Dans ce mode, l'appel qui remet l'image à Windows attend de toute façon qu'elle soit affichée, ce qui suffit à n'en montrer qu'une par rafraîchissement.

**Décision.**

- Si l'écran n'a rien dit de ses rafraîchissements depuis une demi-seconde, la cadence oublie le rythme appris et présente chaque image dès qu'elle est décodée, la plus récente remplaçant celle qui attend encore. Elle le réapprend dès que l'écran date de nouveau ses rafraîchissements.
- Le repli de D273 sur les statistiques vidéo est retiré : il n'a jamais rien daté. On garde seulement ce qu'elles disent du mode d'affichage et du nombre d'images en attente, pour le journal.

**Ce qui se voit.** Plus de saut régulier toutes les secondes, et un rafraîchissement de retard en moins pour environ la moitié des images quand la fenêtre est affichée directement à l'écran.

## D275. Le client reprend le rafraîchissement de retard qu'il garde quand l'écran le fait attendre (2026-10-13, pendant MZ)

> Complète [D274](#d274-une-cadence-que-lécran-ne-date-plus-est-abandonnée-2026-10-13-pendant-mz).

**Ce que le journal a montré.** Avec la fenêtre affichée directement à l'écran, le client montre bien une image par rafraîchissement, mais pendant de longues secondes chaque image arrive alors que la précédente attend encore le sien : elle attend 6 à 14 ms que l'appel précédent rende la main, puis tout un rafraîchissement pour s'afficher. Il suffit que deux images arrivent dans le même rafraîchissement pour entrer dans cet état, et comme l'hôte et l'écran vont au même rythme, rien ne l'en fait sortir. Chaque image s'affiche alors un rafraîchissement plus tard qu'elle ne le pourrait : 17 ms de plus de la capture à l'écran.

**Décision.**

- Une image compte comme arrivée quand sa dernière part est arrivée, et non quand le fil de l'image, retenu par l'écran, a pu la décoder.
- Quand toutes les images des deux dernières secondes sont arrivées avant que l'appel précédent rende la main, la suivante dans ce cas est retenue, au plus un rafraîchissement, pour qu'une plus récente prenne sa place. Celle-ci part dès qu'elle arrive, et le retard disparaît. C'est le même rattrapage que celui de la cadence quand l'écran date ses rafraîchissements : une image sautée, une fois, contre un rafraîchissement de retard en moins pour toutes les suivantes. Si aucune image plus récente ne vient (écran immobile), celle retenue part quand même.
- Le journal le dit (« the next such is held for a newer one »), et la ligne `pacing` compte l'image sautée dans « dropped to take a refresh back ».

**Ce qui se voit.** Environ 17 ms de moins de la capture à l'écran pendant les moments où le client gardait ce retard, au prix d'une image sautée au plus toutes les deux secondes, et seulement quand il le gardait.

## D276. D275 est retiré : l'écran n'attendait que parce que le pilote limitait les images (2026-10-13, pendant MZ)

> Retire [D275](#d275-le-client-reprend-le-rafraîchissement-de-retard-quil-garde-quand-lécran-le-fait-attendre-2026-10-13-pendant-mz) et corrige ce que [D274](#d274-une-cadence-que-lécran-ne-date-plus-est-abandonnée-2026-10-13-pendant-mz) disait de l'affichage direct.

**Ce que le journal a montré.** Le PC client avait un plafond de 59 images par seconde réglé dans le pilote graphique, pour les jeux. C'est lui qui faisait attendre l'appel qui remet chaque image à Windows (16,7 ms à chaque image), et qui sautait une image par seconde. Plafond retiré, l'appel rend la main en 0,1 ms, chaque image arrivée est montrée, et la capture à l'écran tombe de 25 à 35 ms à 11 à 13 ms.

**Décision.**

- Le rattrapage de D275 est retiré : il ne visait qu'un retard créé par ce plafond, et ne se déclenche plus jamais sans lui.
- Ce que D274 disait de l'affichage direct est corrigé dans le code : l'appel n'y attend pas l'écran, rien n'y cadence encore les images, elles arrivent à l'écran aussi irrégulièrement qu'elles arrivent du réseau.

**Ce qui se voit.** Rien de plus que le retrait du plafond : la session suit l'image de l'hôte avec environ 20 ms de moins.

## D277. Le client date lui-même les rafraîchissements de l'écran quand sa fenêtre va droit à l'écran (2026-10-13, pendant MZ)

> Complète [D274](#d274-une-cadence-que-lécran-ne-date-plus-est-abandonnée-2026-10-13-pendant-mz) et [D276](#d276-d275-est-retiré--lécran-nattendait-que-parce-que-le-pilote-limitait-les-images-2026-10-13-pendant-mz).

**Ce que Victor a vu.** Plafond du pilote retiré, la capture à l'écran tombe à 12 ms, mais il reste de petits à-coups quand ça bouge, surtout en déplaçant des fenêtres ou pendant les animations de Windows. Le journal montre pourquoi : quand la fenêtre de session va droit à l'écran, sans le compositeur, Windows ne dit plus quand l'écran se rafraîchit. Chaque image part donc dès qu'elle est décodée, et les images arrivent du réseau tantôt à 6 ms, tantôt à 23 ms d'écart : deux tombent parfois sur le même rafraîchissement, la première n'est jamais vue, et le rafraîchissement d'après remontre l'ancienne.

**Décision.**

- Un fil du lecteur attend chaque rafraîchissement de l'écran où est la fenêtre (`WaitForVBlank` de sa sortie) et note quand il se réveille. La durée d'un rafraîchissement est le milieu des derniers écarts, chacun ramené au nombre de rafraîchissements qu'il couvre : un réveil en retard qui en saute un ne fausse ni le compte ni la durée. Le fil suit la fenêtre d'un écran à l'autre.
- Quand la fenêtre va droit à l'écran, ce que dit l'écran se réduit à ces rafraîchissements, sans ce qu'il a montré. La cadence s'en sert comme des autres : une image par rafraîchissement, dans l'ordre, avec le rattrapage habituel.
- Sans compositeur à attendre, la fenêtre d'un rafraîchissement se ferme 3 ms avant lui, et non 6, et n'en bouge pas : rien ne dit quand une image l'a manqué.
- Quand l'écran passe d'une façon de dire à l'autre (fenêtre composée, ou droit à l'écran), la cadence repart de zéro : les deux ne comptent pas les rafraîchissements de la même façon.
- Le journal dit chaque seconde la durée trouvée et l'écart des réveils (`refreshes: one every … ms, woken … ms off the rhythm`), et la ligne `pacing` repasse à « presented one a refresh ».

**Ce qui se voit.** Des mouvements réguliers, une image par rafraîchissement, au prix d'un peu d'attente pour les images arrivées dans les 3 dernières millisecondes avant un rafraîchissement.

## D278. Les outils et les dépendances remis à leur dernière version avant le nouvel accueil (2026-10-14, pendant MZ)

> Applique [D221](#d221-les-outils-et-les-dépendances-suivent-leur-dernière-version-stable-2026-09-24-pendant-m6).

**Pourquoi maintenant.** Le nouvel accueil va être écrit de zéro et essayé de bout en bout : c'est le moment de tout mettre à jour, pour ne pas avoir à tout réessayer plus tard à cause d'un outil resté en arrière.

**Le relevé du jour.** Rust 1.99.0, que `rust-toolchain.toml` (« stable ») et la CI prennent d'eux-mêmes ; aucune alerte nouvelle de clippy, ni pour Linux ni pour Windows. Dix bibliothèques avaient une version de retard, sans rien qui casse : `tokio` 1.53.3, `hyper` 1.12.0, `rustls` 0.23.46, `quinn-proto` 0.11.19, `mdns-sd` 0.21.5, `serde_json` 1.0.154, `sha2` 0.11.1, `toml` 1.1.8, `winresource` 0.1.34, `embed-resource` 3.0.12. `Cargo.lock` suit, `cargo deny` ne trouve rien. Les actions de la CI et `cargo-deny` 0.20.2 étaient déjà à jour.

**FFmpeg recompilé.** Les en-têtes AMD passent de 1.5.2 à 1.5.3, la seule source du moteur qui avait du retard : la différence se résume à l'identifiant d'une interface qu'AMD a corrigé. Les DLL de `vendor/ffmpeg` sont refaites par `packaging/ffmpeg/build.sh`, avec les mêmes outils qu'avant ; elles ont les mêmes tailles et demandent les mêmes bibliothèques à Windows. FFmpeg 9.0.2, x264, Opus 1.6.1 et libvpl 2.17.0 étaient déjà les derniers.

**Les retards qui restent, inchangés depuis D221.** `windows-core` et `windows-numerics` restent aux versions qu'exige `windows` 0.62.2, le plus récent ; la raison est désormais écrite aussi dans chaque manifeste qui les nomme. `generic-array` et `matchit` restent fixés par des bibliothèques tierces. Les en-têtes NVIDIA restent en 13.0, pour les GeForce 10.

**Ce qui se voit.** Rien : le produit fait la même chose, avec des fondations à jour.

## D279. La latence des ordinateurs du réseau local se mesure, sans un paquet de plus (2026-10-14, pendant MZ)

**Pourquoi.** Le nouvel accueil ([INTERFACE.md](INTERFACE.md) §6) montre sur chaque carte d'ordinateur la route qui y mène et son délai. Rien ne mesurait ce délai hors d'une session.

**Ce qui est fait.** Chaque ordinateur interroge déjà en face, toutes les trois secondes, chacun de ceux qu'il connaît sur le réseau local, pour s'assurer qu'il est toujours là ([D19](#d19-la-découverte-appelle-au-lieu-dattendre-dêtre-entendue-2026-08-19-pendant-m4)). Le temps entre cette question et sa réponse est maintenant gardé : c'est l'aller-retour de la route. Il se lisse, chaque mesure ne déplaçant la valeur que d'un quart du chemin, pour qu'un Wi-Fi qui trébuche une fois ne fasse pas sauter le chiffre de deux à quarante millisecondes. Une annonce par le réseau ne mesure rien et laisse la valeur connue en place. Le service la transmet à la fenêtre avec chaque ordinateur, arrondie à la milliseconde supérieure : une route de quatre dixièmes ne dure pas zéro.

**Le dialogue entre la fenêtre et le service passe en version 35** : un ordinateur porte désormais son délai (`rtt`). Une moitié plus ancienne l'ignore, ou ne l'envoie pas et la carte n'affiche alors aucun délai.

**Ce qui se voit.** Rien encore : le délai s'affichera sur les cartes du nouvel accueil. Un ordinateur que seul le compte ou une saisie à la main fait connaître n'a pas de délai, rien ne mesurant la route vers lui.

## D280. Le nouvel accueil remplace l'ancien, d'une seule pièce (2026-10-14, pendant MZ)

> Réalise le plan de [D242](#d242-le-doré-reste-et-le-nouvel-accueil-a-son-plan-2026-09-29-pendant-mz) et d'[INTERFACE.md](INTERFACE.md), sur la maquette choisie par Victor.

**Pourquoi.** Victor a lancé le chantier en demandant que l'ancien accueil parte en entier, que rien du nouveau ne s'appuie dessus, et que l'interface soit séparée du reste par une organisation qui tienne sur la durée.

**Ce qui part.** L'ancien accueil tenait en un fichier de cinq mille cinq cents lignes où se mêlaient ce qui est montré, le dessin, la souris, les champs de saisie et ce que fait chaque clic. Il est retiré, ses textes français en dur avec lui : l'exception que [D236](#d236-des-faits-plutôt-que-des-phrases-et-les-journaux-en-anglais-2026-09-28-pendant-mz) lui laissait n'a plus lieu d'être. Tout ce que l'accueil dit passe par `zyr-i18n`, l'anglais d'abord.

**Comment c'est rangé** (`crates/zyr-ui/src/home/`), chaque fichier pour une seule chose :

- `seen` : ce que l'accueil montre, rassemblé pour lui (le service, Windows, la personne, le fond d'écran) et redemandé toutes les trois secondes ; la fenêtre ne se redessine que si quelque chose a changé. `state` : ce dont la fenêtre se souvient d'une image à l'autre, et rien de ce qui appartient au produit.
- `ui` : les pièces dont tout est fait, dessinées une seule fois (carte, bouton, interrupteur, rangée de choix, étiquette, pastille, barre de défilement, champs), et les champs de saisie de Windows posés dans un cadre dessiné. `words` : les faits et les nombres mis en mots.
- `frame` : le cadre de chaque page (la barre de gauche, qui se replie derrière un bouton sous 1120 pixels, la barre du haut, le défilement) et ce qui passe par-dessus (le menu d'un ordinateur, un dialogue, l'ouverture d'une session, les avis, les bulles). `pages` : Accueil, Paramètres, À propos. `dialogs` : Ajouter un ordinateur, les détails de cet ordinateur, la connexion au compte, le renommage d'un appareil, le journal, le texte d'une licence, tous dans le même cadre. `opening` : l'écran d'une session qui s'ouvre ou revient.
- `window`, `input` et `act` : la fenêtre elle-même, la main et le clavier, et ce que fait chaque clic, toujours sans attendre.

L'interface ne décide rien. Où en est un ordinateur et par quelle route on le joint se décide dans `zyr-session` (`presence`, avec ses essais), ce qu'est cet ordinateur dans `zyr-system`, que la fenêtre utilise désormais (la carte des briques le dit). `zyr-control` nomme avec ses messages le mot qui dit si un appareil du compte accepte les sessions, pour que qui les lit n'ait besoin de rien d'autre.

**Comment ça se comporte.**

- Un seul passage dessine et note ce qui répond à la main ; le même passage, silencieux, mesure ce qu'un dialogue ou une carte va prendre.
- Ce qui bouge part toujours d'où il en est, jamais de son départ : une main qui passe et repasse ne fait rien sauter. Rien ne bouge quand la personne a demandé à Windows de ne pas animer. Hors mouvement, la fenêtre ne coûte rien : elle ne se redessine qu'à un geste, à un changement, ou à l'instant où une bulle doit s'ouvrir et un avis s'en aller. Ce calcul des valeurs qui bougent, essayé sur tout système, rejoint `zyr-draw`, qui portait déjà le rythme de ce qui bouge.
- Le clavier va partout : Tab d'une chose à la suivante, Entrée ou Espace pour la faire, Échap pour fermer, Page précédente, Page suivante, Début et Fin pour défiler. L'anneau qui montre où il est n'apparaît qu'une fois une touche utilisée.
- Ce qui détruit (oublier un ordinateur, vider un journal, se détacher du compte, révoquer un appareil) demande un second clic, et la demande s'éteint d'elle-même.
- Une session en cours se lit sur la carte de son ordinateur : la route (le relais ou en direct, et l'adresse dans la bulle), depuis combien de temps, et son délai.
- Une empreinte s'écrit et se lit par groupes de huit, comme deux personnes se la dictent ; tapée avec des espaces, elle est acceptée.
- Les licences se lisent en entier : chaque paragraphe, coupé pour un terminal dans les fichiers, est rejoint et mesuré une seule fois, et seul ce qui est à l'écran est dessiné. Un lien ne s'ouvre dans le navigateur que s'il est l'un de ceux du produit.

**Les ajustements autour.** La fenêtre s'ouvre en 1320 par 860, assez large pour montrer la barre de gauche, sans jamais prendre plus de 92 % de l'écran. Le sous-titre de la charte passe de 15 à 16 pixels. Les dégradés que le commit `6d72a5c` avait préparés, et six icônes, ne servaient à rien : ils sont retirés.

**Ce qui se voit.** L'accueil de la maquette, en clair et en sombre : le bandeau qui salue la personne et porte l'accès distant, la carte de cet ordinateur avec son fond d'écran, les cartes des autres avec leur route et leur délai, les actions rapides, et la page des paramètres et celle d'À propos dans le même style. Ce qui ne marche pas encore est à sa place, grisé, et dit « Bientôt » au survol. Aucun dialogue entre les composants ne change : les deux PC n'ont pas à être mis à jour ensemble pour cela.

## D281. Un compte se renomme sur le serveur, et ses appareils suivent (2026-10-14, pendant MZ)

**Pourquoi.** Victor avait appelé son premier compte « admin » pour essayer, et voulait le renommer sans tout rattacher à nouveau, depuis le script d'installation plutôt qu'en ligne de commande.

**Ce qui est fait.** `zyrdesk-server user rename <nom> <nouveau-nom>` change le nom d'un compte. Tout ce qui est à lui le suit : appareils, jetons, contacts et partages tiennent son identifiant, jamais son nom, donc personne n'est déconnecté. Le nouveau nom obéit aux mêmes règles qu'à la création, et un nom déjà pris est refusé ; le même nom écrit autrement (majuscules) reste le sien. `install.sh`, relancé sur un serveur installé, offre « Renommer un compte » : il liste les comptes, demande le nouveau nom, et redémarre le serveur.

**Comment les appareils l'apprennent.** Le mot d'accueil du canal vivant porte désormais le nom du compte (`username`). Un appareil dont le lien garde un autre nom l'écrit à la place, et la fenêtre le montre. Le redémarrage du script est ce qui fait reconnecter tout de suite les appareils connectés ; sans lui, ils l'apprennent à leur prochaine connexion.

**Le dialogue entre le service et le serveur passe en version 2.** Le serveur et les deux PC se mettent à jour ensemble : un PC plus ancien est refusé par le nouveau serveur, avec la version attendue.

**Ce qui se voit.** Le nouveau nom en bas à gauche de l'accueil, dans « Bonjour … ! » et dans la carte Compte des paramètres, quelques secondes après le renommage.

## D282. Les textes parlent un registre professionnel, et un même objet garde le même mot (2026-10-14, pendant MZ)

**Pourquoi.** Des phrases de la fenêtre sonnaient familières (« Prêt à être contrôlé », « Se connecter par ce réseau seulement »). ZyrDesk se mesure à des outils professionnels, et ses textes doivent le paraître.

**Ce qui est fait.** Chaque texte est repris en français sobre, qui vouvoie, et en anglais sobre, avec les mêmes clés et les mêmes valeurs : l'anglais reste la référence. Les mots se fixent : « ordinateur distant » pour l'autre machine, à la place de « d'en face » et de « hôte » ; « accepte les connexions » pour un ordinateur prêt ; « Réglages avancés » pour ce qui était « Plus de réglages ». « Local computer » et « This computer » ne sont plus qu'une seule phrase. L'installateur suit le même registre.

**Ce qui se voit.** Les phrases changent à l'écran, sans changer de place ni de fonction. Les tailles des boutons sont à vérifier sous Windows, le français étant souvent plus long que l'anglais.

## D283. Cet ordinateur rejoint le bandeau, et les ordinateurs joignables passent en tête (2026-10-14, pendant MZ)

**Pourquoi.** Victor, à l'usage : le bandeau disait déjà ce qu'est ce poste et comment il va, puis la carte « Cet ordinateur » le redisait juste en dessous. Et la liste des ordinateurs suivait l'ordre du service, un PC éteint pouvant passer devant celui qu'on veut joindre.

**Ce qui est fait.** Le bandeau porte cet ordinateur sous le message d'accueil : son fond d'écran, son nom et le crayon, ce qu'il est, l'état de son réseau et de ZyrDesk, et « Voir les détails ». La carte à part disparaît, et « Mes ordinateurs » prend toute la largeur. La liste se range par présence (session possible, ajouté manuellement, présent mais fermé, hors ligne), l'ordre d'arrivée étant gardé dans chaque groupe ; la règle vit dans `zyr-session`, avec son essai. Cela précise [D280](#d280-le-nouvel-accueil-remplace-lancien-dune-seule-pièce-2026-10-14-pendant-mz) sans changer le reste de la maquette.

**Ce qui se voit.** Un accueil plus court, sans doublon, et les ordinateurs en ligne en premier.

## D284. Le texte de l'accueil gagne en netteté et en contraste (2026-10-14, pendant MZ)

**Pourquoi.** Victor, à l'usage : le texte paraissait transparent et pas net.

**Ce qui est fait.** Deux causes, deux réponses. Le texte était lissé en niveaux de gris, parce que la toile de dessin garde une transparence ; une toile posée sur un fond opaque, comme l'accueil, lisse désormais son texte avec ClearType, comme Windows le fait pour le sien. Les fenêtres transparentes (bouton flottant, menu de session) gardent les niveaux de gris, seuls justes quand l'écran se voit au travers. Et les deux gris secondaires de la charte se rapprochent du texte principal, en sombre (`#bcc2cf`, `#8a92a4`) comme en clair (`#3a4150`, `#5f6778`) ; le script d'installation, qui reprend la palette, suit.

**Ce qui se voit.** Un texte plus noir en clair, plus blanc en sombre, et des lettres plus nettes dans l'accueil.

## D285. Le bandeau prend sa place, sans devise (2026-10-14, pendant MZ)

**Pourquoi.** Victor, sur un écran de 27 pouces : dans le bandeau, tout était coupé et trop petit pour être lu, alors que c'est la pièce maîtresse de l'accueil. Et la devise « Plus loin, ensemble » de la maquette n'apportait rien.

**Ce qui est fait.** Ce qu'écrit le bandeau prend toute la largeur que lui laisse le bloc « Accès distant », au lieu d'une largeur mesurée sur le message d'accueil : plus rien n'y est coupé. Il est écrit plus grand que le reste de la page : le message d'accueil passe à 34 pixels, le nom de cet ordinateur à la taille des titres, ses caractéristiques et ses états à celle des sous-titres, avec des icônes, un fond d'écran et un bouton plus grands ; le bloc « Accès distant » suit. La devise s'en va, et avec elle la police à empattements et la couleur qui ne servaient qu'à elle. Cela précise [D283](#d283-cet-ordinateur-rejoint-le-bandeau-et-les-ordinateurs-joignables-passent-en-tête-2026-10-14-pendant-mz).

**Ce qui se voit.** Un bandeau plus haut, dont tout se lit d'un coup d'œil.

## D286. L'accueil tient dans la fenêtre, sans défiler (2026-10-14, pendant MZ)

**Pourquoi.** Victor : sur l'accueil, il fallait faire défiler la page, ce qui n'est pas pratique pour l'écran qu'on ouvre le plus.

**Ce qui est fait.** La page d'accueil reçoit la hauteur que lui laisse la fenêtre et s'y range. Le bandeau garde sa taille ; il perd la phrase « Accédez à vos ordinateurs… », salue par « Bienvenue {prénom} », et « Voir les détails » passe à côté du nom de cet ordinateur. Les ordinateurs prennent autant de rangées que la place le permet ; s'ils ne tiennent pas tous, la dernière place dit combien d'autres il y a, les premiers étant ceux qu'on peut joindre ([D283](#d283-cet-ordinateur-rejoint-le-bandeau-et-les-ordinateurs-joignables-passent-en-tête-2026-10-14-pendant-mz)). La rangée du bas prend ce qui reste, entre 150 et 236 pixels, et s'efface quand il reste moins ; sur une page étroite, seules les actions rapides y restent, en une ligne. Seule une fenêtre trop basse pour le bandeau et une rangée d'ordinateurs défile encore. Une page devenue plus courte n'est plus laissée défilée au-delà de sa fin. Sous le nom de ZyrDesk, dans la barre de gauche, une ligne dit ce qu'il est : « Le bureau à distance open source. »

**Ce qui se voit.** Tout l'accueil d'un coup d'œil, quelle que soit la taille de l'écran.

## D287. La fenêtre recopie son image juste après le passage du compositeur (2026-10-14, pendant MZ)

**Pourquoi.** Victor voyait déchirer l'image de l'accueil, surtout le voile qui assombrit la page à l'ouverture d'un dialogue.

**Ce qui est fait.** L'accueil est dessiné par le processeur, et c'est voulu (l'en-tête de `crates/zyr-draw/src/canvas.rs` dit pourquoi) ; seule la recopie dans la fenêtre change. Elle se faisait au moment où le dessin finissait, et le compositeur de Windows pouvait prendre l'image à moitié recopiée. Elle attend maintenant qu'il vienne de poser une image à l'écran, puis se fait d'un trait, bien avant son passage suivant. Le bouton flottant et le menu de session, posés d'un seul geste par `lay_on`, n'étaient pas concernés.

**Ce qu'on mesure.** Un mouvement dont une image a mis au moins 12 millisecondes à se dessiner s'écrit dans le journal de la fenêtre, avec son nombre d'images, leur durée moyenne et la plus longue : un voile qui saccade encore se dira alors trop lent à dessiner, et non mal montré.

**Ce qui se voit.** Plus de déchirure dans l'accueil ni sur le voile des dialogues.

## D288. Les paramètres se rangent en onglets, et chaque réglage a son icône (2026-10-14, pendant MZ)

**Pourquoi.** Victor : les sections des paramètres s'empilaient sur une seule page, et les réglages, sans repère visuel, se lisaient mal.

**Ce qui est fait.** Une rangée d'onglets sous le titre (Général, Compte, Raccourcis clavier, Journal, Réglages avancés) montre une section à la fois ; l'onglet ouvert est souligné dans l'accent, et un onglet qui ne tient pas sur la largeur passe à la ligne au lieu d'être caché. « Réglages avancés » devient un onglet comme les autres et ne se replie plus : le repli de section et son chevron s'en vont. Chaque ligne de réglage porte son icône, dans une pastille à gauche. La rangée d'onglets est dessinée une fois, parmi les pièces de `home/ui/`, pour resservir ailleurs.

**Ce qui se voit.** Une page de paramètres courte, dont on choisit la section en haut.

## D289. Un dialogue s'ouvre sans redessiner la page qu'il couvre (2026-10-14, pendant MZ)

**Pourquoi.** Victor : l'ouverture d'un dialogue ramait. L'accueil est dessiné par le processeur, et chaque image de l'arrivée d'un dialogue redessinait toute la page en dessous, puis l'ombre du dialogue, faite d'une couche par pixel de flou, une trentaine pour un dialogue.

**Ce qui est fait.** Deux choses dessinées une fois au lieu de l'être à chaque image. Chaque ombre est dessinée une fois à sa taille, puis posée comme une photo, comme l'image du bandeau l'était déjà. Et ce qui se trouve sous un dialogue, ou sous l'écran d'ouverture d'une session, est gardé à la première image et reposé tel quel aux suivantes, tant que rien de ce dont il est tiré ne change : ce qui est montré (un compteur avance à chaque mise à jour), le thème, l'échelle et la taille de la fenêtre. Sous un dialogue rien ne répond à la main, donc rien n'y bouge de lui-même. La mesure de [D287](#d287-la-fenêtre-recopie-son-image-juste-après-le-passage-du-compositeur-2026-10-14-pendant-mz) dira ce qu'il en reste.

**Ce qui se voit.** Un dialogue qui glisse et un voile qui s'assombrit au rythme de l'écran.

## D290. La fenêtre d'accueil est dessinée par la carte graphique (2026-10-14, pendant MZ)

**Pourquoi.** Les mesures de [D287](#d287-la-fenêtre-recopie-son-image-juste-après-le-passage-du-compositeur-2026-10-14-pendant-mz), sur l'écran de Victor (2286 x 1441 pixels à 175 %) : chaque image de l'accueil coûtait 12 à 17 millisecondes au processeur, page gardée sous le dialogue comprise ([D289](#d289-un-dialogue-souvre-sans-redessiner-la-page-quil-couvre-2026-10-14-pendant-mz)), avant même d'être recopiée. Un rafraîchissement dure 16,7 millisecondes : tout ce qui bougeait le faisait à mi-cadence, et l'ouverture d'un dialogue ramait. À cette taille, aucun réglage du dessin par le processeur ne suffit.

**Ce qui est fait.** La toile a deux sorties. Des pixels en mémoire, dessinés par le processeur, pour ce qu'on voit pendant une session (le bouton flottant, son menu, les voyants, l'icône) : rien n'y change, et la raison d'origine tient, la carte graphique décodant alors l'image. Et une fenêtre que la carte graphique dessine elle-même, pour l'accueil, qui ne bouge pas pendant une session : elle est montrée au rafraîchissement de l'écran, sans déchirure, ce qui remplace l'attente du compositeur de D287. Si le pilote graphique redémarre et que la carte perd ce qu'elle tenait, la toile est refaite à l'image suivante, et le journal le dit. La mesure de D287 reste et compte désormais le temps de poser l'image, avant que la carte la montre.

**Ce qui se voit.** Un accueil qui bouge au rythme de l'écran : survols, dialogues, voile.

## D291. Un dialogue arrive en grandissant (2026-10-14, pendant MZ)

**Pourquoi.** Un dialogue montait de quelques pixels depuis le bas en s'ouvrant. Victor trouve ce mouvement étrange : un dialogue n'arrive de nulle part, il apparaît devant la page.

**Ce qui est fait.** Le dialogue part de 94 % de sa taille, autour de son centre, et grandit jusqu'à la sienne en passant du transparent à l'opaque, pendant que le voile s'assombrit. La toile sait dessiner ainsi n'importe quoi (`growing`), et les champs de saisie, qui sont des fenêtres de Windows posées par-dessus, suivent la place que le grossissement leur donne. La transparence passe par un calque, seulement le temps de l'arrivée : une fois ouvert, le dialogue se dessine directement.

**Ce qui se voit.** Les dialogues s'ouvrent par un léger zoom en fondu, au lieu de monter.

## D292. Les ombres retrouvent la force prévue (2026-10-14, pendant MZ)

**Pourquoi.** Victor trouve les ombres bien trop grosses, sous les bulles comme sous le bloc d'accès. Elles l'étaient : faites de dizaines de couches de quelques pour cent chacune, chaque couche était arrondie à un pas de couleur entier et comptait presque double, et l'ombre partait de toute sa force sur le bord même de la carte.

**Ce qui est fait.** Les couches sont dessinées pleines, l'ombre entière est posée ensuite à sa propre force, et le dégradé va de l'intérieur à l'extérieur du bord, à moitié sombre sur le bord lui-même, comme une ombre floutée. La grande ombre de la charte se resserre (14 pixels de flou en sombre, 16 en clair, 4 pixels de décalage).

**Ce qui se voit.** Des ombres discrètes, qui posent les cartes, les bulles et les dialogues sans les entourer d'un halo.

## D293. La version descend dans la barre de gauche (2026-10-14, pendant MZ)

**Pourquoi.** Le numéro de version, seul en bas à droite de l'accueil, prenait une ligne à la page et ne se lisait pas d'un coup d'œil avec sa compilation entre parenthèses. Le slogan, aligné à gauche sous le nom, paraissait de travers.

**Ce qui est fait.** La version est écrite tout en bas de la barre de gauche, « ZyrDesk » et le numéro sur une ligne, la compilation dessous ; quand le service ne tourne pas la même compilation que la fenêtre, la seconde ligne le dit en ambre. L'accueil récupère la ligne qu'elle prenait. Le slogan est centré sous la marque.

**Ce qui se voit.** Une barre de gauche qui se termine par la version, et un slogan centré.

## D294. Les paramètres grandissent avec la fenêtre (2026-10-14, pendant MZ)

**Pourquoi.** Sur le grand écran de Victor, la page des paramètres restait à sa taille, une colonne étroite et un texte petit au milieu d'une grande surface vide.

**Ce qui est fait.** La page se dessine plus grande quand la fenêtre a la place : à 860 pixels de large ou moins, elle garde sa taille ; au-delà, tout grandit ensemble (texte, icônes, interrupteurs, marges) jusqu'à remplir la largeur, et au plus d'un tiers de plus (1,3 fois). Le peintre sait dessiner une partie de la fenêtre à une échelle plus grande que celle de l'écran (`enlarged`), sans rien changer à la façon dont chaque pièce est dessinée.

**Ce qui se voit.** Des paramètres lisibles sur un grand écran, inchangés sur un petit.

## D295. Les détails de cet ordinateur se rangent en trois tableaux (2026-10-14, pendant MZ)

**Pourquoi.** La fenêtre « Voir les détails » alignait une dizaine d'étiquettes grises et de valeurs sur deux colonnes, sans rien pour guider l'œil ; la carte graphique, avec une ligne par carte et son pilote collé au nom, se lisait mal au premier regard.

**Ce qui est fait.** Sous l'empreinte, trois groupes : « Sur ZyrDesk » (nom, accès distant, version), « Système et matériel » (système, processeur, mémoire, alimentation, cartes graphiques) et « Réseau » (connexion, adresses). Chacun a un titre avec son icône dorée et un tableau encadré, deux faits par rangée séparés par des filets. Chaque fait a son icône dans un disque doré, son étiquette, sa valeur en gras et, en dessous et plus petit, ce qui la précise (version de Windows, nombre de fils, pilote, compilation). Un état (accès distant, connexion) a sa pastille de couleur. Les cartes graphiques prennent toute la largeur, une par entrée, le pilote sous le nom.

**Ce qui se voit.** Une fenêtre de détails qui se parcourt d'un coup d'œil.

## D296. L'accueil repose sur une image de fond, sous du verre dépoli (2026-10-14, pendant MZ)

**Pourquoi.** Victor voulait un accueil plus « premium » : une image sur toute la fenêtre plutôt que dans le seul bandeau, la barre de gauche et le bandeau en verre dépoli par-dessus, à la manière de la maquette qu'il a fait dessiner. Plusieurs images dessinées par ZyrDesk lui-même ont été essayées (soie, réseau de nœuds, courants, fibres, fleur) sans le convaincre ; il a fait faire l'image par un outil de génération d'images, en clair et en sombre.

**Ce qui est fait.** Les deux images sont dans `crates/zyr-draw/backdrop/`, en JPEG, un format que Windows lit toujours (le WebP dépend d'une extension qui peut manquer), et compilées dans le programme : rien ne peut manquer à côté de lui. Elles sont lues une fois, la première fois qu'une fenêtre en demande une. La page repose sur celle du thème, qui couvre toute la fenêtre. La barre de gauche (et le tiroir qui la remplace en fenêtre étroite) et le bandeau sont en verre : la même image, floutée, sous une teinte de la charte (`--glass`, `--glass-edge`, `--glass-blur`). Le flou est celui de la carte graphique (l'effet de flou gaussien de Direct2D), fait une fois sur l'image à sa propre taille puis posé à celle de la fenêtre, ce qui coûte moins et revient au même ; il n'est refait que quand la fenêtre change de taille. Une carte qui ne sait pas flouter montre l'image nette sous la teinte. L'image abstraite que ZyrDesk dessine reste celle des cartes des ordinateurs sans fond d'écran ; ce qui ne servait qu'au bandeau (ses crêtes abaissées à gauche, son voile côté texte) est retiré.

**Ce qui se voit.** Un accueil posé sur des courants dorés, clair ou sombre selon le thème, avec une barre de gauche et un bandeau en verre dépoli. Les images font 1672 pixels de large : sur un très grand écran, elles sont agrandies, ce que leur flou naturel rend peu visible.

## D297. L'image de fond se voit à travers un verre léger (2026-10-14, pendant MZ)

**Pourquoi.** Posée nette sous la page ([D296](#d296-laccueil-repose-sur-une-image-de-fond-sous-du-verre-dépoli-2026-10-14-pendant-mz)), l'image de fond rendait mal : ses traits et ses points lumineux se mêlaient aux titres écrits dessus.

**Ce qui est fait.** Toute la page voit désormais l'image à travers un verre léger : floutée un peu (`--frost-blur`, 18 pixels) et sous une teinte légère (`--frost`), assez pour que les écritures se lisent, pas assez pour effacer l'image. La barre de gauche et le bandeau gardent leur verre plus marqué par-dessus. Le flou de chaque verre est fait une fois par la carte graphique et gardé, les deux côte à côte, jusqu'à ce que la fenêtre change de taille.

**Ce qui se voit.** Une image de fond adoucie partout, et des panneaux en verre plus dépoli.

## D298. Des rubans de satin habillent le bandeau et la barre de gauche (2026-10-14, pendant MZ)

**Pourquoi.** Ni l'image de fond sur toute la fenêtre ([D296](#d296-laccueil-repose-sur-une-image-de-fond-sous-du-verre-dépoli-2026-10-14-pendant-mz)) ni son verre léger ([D297](#d297-limage-de-fond-se-voit-à-travers-un-verre-léger-2026-10-14-pendant-mz)) n'ont plu à Victor, pas plus que les fonds essayés ensuite (chargé, mat) ou des rubans dessinés par le code. Il a trouvé ce qu'il cherchait : une page unie, et des rubans de satin ivoire bordés d'or sur le bandeau et la barre de gauche, dans une image qu'il a fait faire.

**Ce qui est fait.** Les deux décisions précédentes sont défaites : la page retrouve son fond uni, et le verre, son flou par la carte graphique et ses couleurs quittent la toile et la charte. Les rubans sont quatre images dans `crates/zyr-draw/ribbons/`, compilées dans le programme et lues une fois : celle de Victor pour le bandeau en clair ; pour le sombre, la même tirée vers l'or sur bleu nuit (ses parties dorées gardent leur or, le reste passe du bleu nuit à l'ardoise selon sa clarté) ; et pour la barre de gauche, chacune redressée d'un quart de tour, pour que les deux se lisent comme une même étoffe. Chacune couvre sa place comme un fond d'écran couvre un écran, recadrée au besoin. Une image qui ne pourrait pas être lue laisse la couleur de surface d'avant.

**Ce qui se voit.** Une page claire et unie, un bandeau et une barre de gauche drapés de rubans de satin, ivoire et or en clair, or sur bleu nuit en sombre.

## D299. Les rubans sont floutés et voilés (2026-10-14, pendant MZ)

**Pourquoi.** Nets ([D298](#d298-des-rubans-de-satin-habillent-le-bandeau-et-la-barre-de-gauche-2026-10-14-pendant-mz)), les rubans se mêlaient au texte du bandeau et au menu de la barre de gauche : on ne lisait plus rien.

**Ce qui est fait.** Les rubans sont floutés dans les images elles-mêmes (un flou gaussien de 14 pixels de l'image pour le bandeau, de 20 pour la barre, plus petite à l'écran), fait une fois en les préparant : à l'affichage, il ne coûte rien. Un voile de la charte (`--ribbon-veil`, blanc en clair, bleu nuit en sombre, à 40 %) se pose par-dessus, pour qu'on puisse le doser sans refaire les images.

**Ce qui se voit.** Des rubans doux, au loin, sous un texte qui se lit.

## D300. Le bandeau et la barre de gauche brillent de halos dégradés (2026-10-14, pendant MZ)

**Pourquoi.** Les rubans, nets ([D298](#d298-des-rubans-de-satin-habillent-le-bandeau-et-la-barre-de-gauche-2026-10-14-pendant-mz)) puis floutés ([D299](#d299-les-rubans-sont-floutés-et-voilés-2026-10-14-pendant-mz)), n'ont pas plu. Victor demande des halos dégradés aux couleurs de ZyrDesk.

**Ce qui est fait.** Les images des rubans quittent le dépôt, et avec elles ce qui ne servait qu'à elles : la lecture d'une image portée par le programme. Le bandeau et la barre de gauche gardent leur surface, et la toile y pose des halos, des dégradés circulaires d'une couleur vers rien (`Canvas::halo`) : l'or du logo (`--halo-gold`) en haut à droite du bandeau et en haut de la barre, et un bleu qui lui répond (`--halo-cool`) en bas. Dessinés à chaque image, ils ne coûtent qu'un remplissage chacun, sont nets à toute taille et suivent le thème.

**Ce qui se voit.** Un bandeau et une barre de gauche baignés d'une lumière dorée et bleutée, discrète, sous un texte qui se lit.

## D301. Les halos passent aux jaunes, et bien plus forts (2026-10-14, pendant MZ)

**Pourquoi.** Les halos de [D300](#d300-le-bandeau-et-la-barre-de-gauche-brillent-de-halos-dégradés-2026-10-14-pendant-mz) étaient trop pâles : le bandeau et la barre de gauche restaient presque blancs, dans une fenêtre déjà blanche partout autour.

**Ce qui est fait.** Le bleu s'en va : trois halos, tous des jaunes, posés sur la surface. Un lavis qui couvre toute la pièce (`--halo-wash`), l'or du logo en haut à droite du bandeau et en haut de la barre (`--halo-gold`), et un ambre plus profond en bas (`--halo-amber`), deux à trois fois plus forts qu'avant. En sombre, les mêmes, plus retenus, sur le bleu nuit.

**Ce qui se voit.** Un bandeau et une barre de gauche franchement dorés, qui tranchent sur la page.

## D302. Les halos jaunes s'adoucissent de moitié (2026-10-14, pendant MZ)

**Pourquoi.** Aux forces de [D301](#d301-les-halos-passent-aux-jaunes-et-bien-plus-forts-2026-10-14-pendant-mz), le jaune couvrait le bandeau et la barre de gauche d'un aplat trop opaque.

**Ce qui est fait.** Les trois halos gardent leurs places et leurs couleurs, à environ la moitié de leur force : une teinte dorée légère plutôt qu'un aplat.

**Ce qui se voit.** Un bandeau et une barre de gauche teintés d'or, sans être jaunes.

## D303. Un paysage de dunes habille le bandeau et la barre de gauche (2026-10-14, pendant MZ)

**Pourquoi.** Les halos ([D300](#d300-le-bandeau-et-la-barre-de-gauche-brillent-de-halos-dégradés-2026-10-14-pendant-mz) à [D302](#d302-les-halos-jaunes-sadoucissent-de-moitié-2026-10-14-pendant-mz)) n'ont pas plu, ni des dunes dessinées par le code. Victor a fait faire deux images d'un même paysage de dunes : sous un soleil voilé, et sous la lune.

**Ce qui est fait.** Les halos quittent la toile et la charte. Les deux images sont dans `crates/zyr-draw/scenery/`, en JPEG, compilées dans le programme et lues une fois ; la lecture d'une image portée par le programme revient pour elles. Le bandeau et la barre de gauche montrent la même image du thème, chacun la recadrant pour couvrir sa place, si bien que les deux se lisent comme un même paysage. Un voile de la charte (`--scenery-veil`, blanc léger en clair, bleu nuit en sombre) se pose par-dessus pour que le texte se lise. Une image qui ne pourrait pas être lue laisse la couleur de surface d'avant.

**Ce qui se voit.** Un bandeau et une barre de gauche ouverts sur des dunes dorées le jour, argentées la nuit.

## D304. Le voile du paysage se fait dégradé, fort sous les mots (2026-10-14, pendant MZ)

**Pourquoi.** Le paysage de dunes ([D303](#d303-un-paysage-de-dunes-habille-le-bandeau-et-la-barre-de-gauche-2026-10-14-pendant-mz)) plaît, mais sous un voile égal partout, les mots du bandeau et le menu de la barre de gauche se lisaient mal sur les dunes claires.

**Ce qui est fait.** Le voile n'est plus égal : il suit une ligne, fort là où sont les mots et léger ailleurs, comme les affiches de films posent leur titre. Dans le bandeau, de gauche à droite : plein derrière le message, le portrait et les caractéristiques de l'ordinateur, puis il s'efface vers la droite, où les dunes et le soleil (ou la lune) restent visibles. Dans la barre de gauche, de haut en bas : fort derrière le menu, léger au milieu, et fort de nouveau en bas derrière la personne et la version. Sa couleur est celle de la charte (`--scenery-veil`), crème en clair et bleu nuit en sombre, et chaque endroit dit sa force en quelques paliers. La toile sait remplir une forme d'un dégradé de couleurs (`Canvas::gradient`).

**Ce qui se voit.** Des mots nets sur le paysage, et des dunes qui se montrent là où il n'y a rien à lire.

## D305. La barre de gauche range ses mots sur deux plaques de verre (2026-10-14, pendant MZ)

**Pourquoi.** Malgré le voile en dégradé ([D304](#d304-le-voile-du-paysage-se-fait-dégradé-fort-sous-les-mots-2026-10-14-pendant-mz)), les pages de la barre de gauche manquaient encore de netteté sur les dunes. Victor demande un cadre en verre pour les pages, et un pour le bas.

**Ce qui est fait.** Deux plaques de verre dépoli dans la barre : l'une sous les pages, l'autre sous la personne, l'état et la version. Le verre montre le paysage flouté, à sa place exacte derrière la plaque, sous une teinte de la charte (`--glass`) et un liseré de lumière (`--glass-edge`). Le flou est fait une fois, dans une copie floutée de chaque image livrée avec elle (`scenery/*-frosted.jpg`) : à l'affichage, une plaque ne coûte qu'une image posée. La toile sait poser un morceau d'image couvrant une place plus grande, à sa place (`Canvas::picture_within`). Le voile de la barre s'allège, les plaques portant désormais les mots.

**Ce qui se voit.** Des pages et un pied de barre nets, sur deux plaques de verre entre lesquelles les dunes se montrent.

## D306. Les dunes partout : bloc d'accès en verre, cartes sans fond d'écran, caractéristiques entières (2026-10-14, pendant MZ)

**Pourquoi.** Le paysage de dunes et ses plaques de verre ([D303](#d303-un-paysage-de-dunes-habille-le-bandeau-et-la-barre-de-gauche-2026-10-14-pendant-mz) à [D305](#d305-la-barre-de-gauche-range-ses-mots-sur-deux-plaques-de-verre-2026-10-14-pendant-mz)) plaisent. Restaient trois choses : le bloc « Accès distant », plein, jurait dans le bandeau ; les cartes des ordinateurs sans fond d'écran portaient encore les crêtes abstraites, d'un autre style ; et le nom du processeur était coupé d'une ellipse.

**Ce qui est fait.** Le bloc « Accès distant » est une plaque de verre comme celles de la barre de gauche, sur les dunes floutées du bandeau. Les cartes sans fond d'écran montrent un morceau des dunes, agrandi deux fois et un peu plus, à un endroit tiré de l'empreinte de l'ordinateur : deux cartes voisines ne montrent jamais la même vue, et une carte garde la sienne d'un jour à l'autre. Le dessin des crêtes abstraites (`art.rs`), sa mémoire dans la toile et ses couleurs dans la charte quittent le dépôt : plus rien ne s'en sert. Les caractéristiques de cet ordinateur, deux par deux, ne se partagent plus la largeur à parts égales : la première colonne prend ce que ses mots demandent, la seconde tout le reste, et un nom de processeur long y tient en entier.

**Ce qui se voit.** Un bloc d'accès en verre, des cartes aux dunes toutes différentes, et le processeur écrit en entier.

## D307. Le paysage passe à une version plus nette (2026-10-14, pendant MZ)

**Pourquoi.** Les images du paysage ([D303](#d303-un-paysage-de-dunes-habille-le-bandeau-et-la-barre-de-gauche-2026-10-14-pendant-mz)) faisaient 1672 pixels de large et se voyaient agrandies sur un grand écran. Victor les a agrandies proprement.

**Ce qui est fait.** Les deux images sont remplacées par leurs versions agrandies, telles qu'elles sont arrivées (2000 pixels de large). Leurs copies floutées, pour le verre, sont faites au quart de cette taille : floutée, une image ne perd rien à être petite, et elle tient seize fois moins de place en mémoire.

**Ce qui se voit.** Des dunes plus nettes dans le bandeau, la barre de gauche et les cartes.

## D308. Le paysage en vraie 4K (2026-10-14, pendant MZ)

**Pourquoi.** Les images de [D307](#d307-le-paysage-passe-à-une-version-plus-nette-2026-10-14-pendant-mz) avaient été réduites à 2000 pixels de large en passant par la conversation ; Victor a fait parvenir les originales agrandies, de 6688 pixels.

**Ce qui est fait.** Elles sont ramenées à 3840 pixels de large, la 4K : plus qu'aucun écran n'en montre dans le bandeau, et lues entières, une image de 6688 pixels tiendrait une centaine de mégaoctets de mémoire pour rien. Les copies floutées restent au quart. Une image de cette taille prend un moment à lire : celle du thème est lue dès le démarrage, loin du fil qui dessine, avec ce qui ne change pas de toute la vie du programme, pour que la première image de la fenêtre ne l'attende pas.

**Ce qui se voit.** Des dunes nettes même sur un grand écran.

## D309. Le paysage est gardé à trois tailles, pour ne jamais créneler (2026-10-14, pendant MZ)

**Pourquoi.** Passé en 4K ([D308](#d308-le-paysage-en-vraie-4k-2026-10-14-pendant-mz)), le paysage s'est couvert de crénelage : posé dans le bandeau, il est réduit de plus de moitié, et bien davantage dans les cartes. La toile ne lisse une image qu'en la réduisant de moitié au plus ; au-delà, les fines rides du sable se cassent en marches.

**Ce qui est fait.** L'image de chaque thème est gardée à trois tailles, 3840, 1920 et 960 pixels de large, chacune lue une fois et réduite par le système avec tout le soin qu'il met à réduire une photo. À chaque endroit, la toile pose la plus petite qui reste aussi large que ce qu'elle couvre : elle n'a jamais à la réduire de plus de moitié. Le choix est un calcul simple, essayé sur tout système. Les trois tailles du thème sont lues dès le démarrage, loin du fil qui dessine.

**Ce qui se voit.** Des dunes lisses, sans marches, dans le bandeau, la barre de gauche et les cartes.

## D310. La page « Ordinateurs », la recherche, le filtre et les deux vues (2026-10-14, pendant MZ)

**Pourquoi.** L'accueil ne montre que les ordinateurs qui tiennent dans la fenêtre ; « Voir tout », la recherche, le filtre et les vues de la barre du haut étaient dessinés grisés depuis [D280](#d280-le-nouvel-accueil-remplace-lancien-dune-seule-pièce-2026-10-14-pendant-mz).

**Ce qui est fait.**
- Une page « Ordinateurs » dans la barre de gauche : tous les ordinateurs connus, avec « Ajouter un ordinateur ». Les cartes, la vue en liste et les menus vivent dans `home/pages/computers.rs`, que l'accueil et cette page partagent.
- La recherche est un vrai champ de Windows, posé dans la barre du haut pour toute la vie de la fenêtre, à côté de ceux des dialogues qui naissent et meurent avec eux. Ctrl+K y mène. Tant qu'un dialogue ou la barre de gauche dépliée la couvre, le champ est rangé et son texte dessiné à sa place : un champ du système passerait par-dessus. Entrée mène à la page « Ordinateurs », Échap vide la recherche. Tapée depuis une page sans ordinateurs, elle mène aussi à leur page.
- Le filtre ouvre un menu : tous, en ligne, hors ligne, réseau local, Internet. En ligne et hors ligne suivent la pastille de la carte. Choisi autre que « Tous », le filtre se colore.
- Chaque mot tapé doit se trouver dans le nom ou l'adresse, sans tenir compte des majuscules. Ce tri est un calcul pur, rangé avec la présence dans `zyr-session` et essayé sur tout système.
- Deux vues : la grille de cartes, ou une liste de lignes (image, nom, étiquettes, menu, « Se connecter »). Le choix est gardé dans `home-layout.conf`, lu au démarrage et écrit loin du fil qui dessine.
- La recherche et le filtre s'appliquent aussi aux ordinateurs de l'accueil ; quand ils n'en laissent aucun, une carte le dit, avec « Tout afficher ». La dernière place de l'accueil, quand tout ne tient pas, mène à la page.
- Le texte de la recherche ne parle plus de contacts : ils viendront avec le partage entre comptes.

**Ce qui se voit.** « Ordinateurs », « Voir tout », la recherche, le filtre et les deux vues perdent leur gris.

## D311. L'historique des sessions, les sessions récentes et la page « Activité » (2026-10-14, pendant MZ)

**Pourquoi.** Le bloc « Sessions récentes » de l'accueil et la page « Activité » attendaient que les sessions soient gardées quelque part.

**Ce qui est fait.**
- Le service écrit chaque session quand elle se termine, dans `data/session-history.txt` : dans quel sens (cet ordinateur en a contrôlé un autre, ou l'inverse), l'empreinte de l'autre, son adresse, l'heure du début en temps universel et la durée. Rien de ce qu'elle a transporté. Une voie sortante compte quand un lecteur l'a tenue, une session entrante quand un moteur l'a servie : une simple question, le journal ou la taille d'un écran, n'est pas une session.
- Une session qui tombe et se reprend d'elle-même reste une seule session : celle qui commence avec le même ordinateur, dans le même sens, moins d'une minute après la fin de la précédente la prolonge. Les 200 dernières sont gardées. Ce calcul est essayé sur tout système.
- La fenêtre les demande par un nouveau message du tube, `history`, qui répond une session par ligne (`past`) : le protocole passe de 35 à 36. Le même écrit sert au fichier, qui se lit et se corrige à la main.
- Chaque session porte le nom que l'ordinateur a aujourd'hui (sur l'accueil ou sur le compte), à défaut son adresse. L'heure est celle de l'horloge de cet ordinateur, heure d'été comprise, que `zyr-system` demande à Windows.
- L'accueil montre les dernières, autant que la carte en tient, avec « Voir tout » vers la page « Activité », qui les range jour par jour (« Aujourd'hui », « Hier », puis la date). L'action rapide « Voir l'activité » y mène aussi.

**Ce qui se voit.** « Sessions récentes », « Activité » et « Voir l'activité » perdent leur gris. Les deux PC se mettent à jour ensemble : une fenêtre nouvelle face à un service ancien voit un historique vide.

## D312. Le vrai fond d'écran des autres ordinateurs sur leurs cartes (2026-10-14, pendant MZ)

**Pourquoi.** Les cartes des autres ordinateurs montraient une vue des dunes ([D306](#d306-les-dunes-partout--bloc-daccès-en-verre-cartes-sans-fond-décran-caractéristiques-entières-2026-10-14-pendant-mz)) en attendant que chaque ordinateur envoie le sien.

**Ce qui est fait.**
- Le canal ZyrDesk du tunnel gagne une question, `wallpaper` : l'ordinateur d'en face répond une vignette de ce que montre le bureau de la personne devant son écran, ou rien. Le dialecte passe de la version 22 à 23.
- Ce fond, le service le lit lui-même, sans la fenêtre : la copie que Windows garde de l'image affichée dans le profil de la personne connectée à l'écran (`TranscodedWallpaper`), qui suit un fichier, un diaporama ou l'image du jour. `zyr-system` la trouve par le jeton de cette personne ; ailleurs que sous Windows, il répond qu'il n'y en a pas.
- La vignette est l'image ramenée à couvrir 400 sur 225 pixels, écrite en simple fichier bitmap : n'importe quel lecteur l'ouvre, et rien n'a à l'encoder. C'est `zyr-draw` qui sait lire une image, et le service s'en sert désormais pour cela : la carte de `zyr-layers` le dit.
- Dix secondes après l'ouverture de chaque session, quand l'ordinateur d'en face a fini de lancer son moteur, le service lui demande sa vignette et la garde dans `data/wallpapers/`, un fichier par empreinte ; une réponse « aucune » efface celle d'avant. Rien n'est demandé hors d'une session : ouvrir une connexion juste pour cela ferait apparaître, une seconde, un ordinateur « en train de contrôler » sur l'écran d'en face.
- Chaque ordinateur de la liste du service porte l'heure à laquelle sa vignette est arrivée (`wallpaper=`), et la fenêtre ne la redemande (message `wallpaper` du tube) que quand cette heure change. C'est une page de pixels sur le tube, comme le journal : quelques centaines de kilo-octets, une fois par session, et non le presse-papiers, qui n'y passe toujours pas. Le protocole du tube passe de 36 à 37.
- La carte montre la vignette, ou les dunes avant une première session, avec une bulle qui le dit.

**Ce qui se voit.** Après une session avec un ordinateur, sa carte porte son vrai fond d'écran. Les deux PC se mettent à jour ensemble.

## D313. « Réveiller » un ordinateur éteint, par le réseau local (2026-10-14, pendant MZ)

**Pourquoi.** La carte d'un ordinateur hors ligne portait un bouton « Réveiller » grisé depuis [D280](#d280-le-nouvel-accueil-remplace-lancien-dune-seule-pièce-2026-10-14-pendant-mz).

**Ce qui est fait.**
- Un ordinateur éteint se réveille par un paquet qui porte l'adresse matérielle de sa carte réseau, qu'il n'annonce pas. Le service l'apprend tant que les deux s'entendent : toutes les trente secondes, pour chaque ordinateur vu sur le réseau local, il lit dans la table des voisins de Windows la carte qui répond à son adresse (`zyr-system`, « pas ici » ailleurs que sous Windows). Il la garde dans `data/cards-to-wake.conf`, une ligne par ordinateur, pour le jour où il sera éteint. Rien ne change de ce que les ordinateurs se disent : un ordinateur d'une version plus ancienne se réveille aussi.
- Le paquet (six octets à 255, puis seize fois la carte) part de `zyr-lan`, vers tout le réseau de chacune des cartes de cet ordinateur, et vers tout le réseau. Le calcul du paquet et la lecture du fichier sont essayés sur tout système.
- La fenêtre le demande par un message du tube, `wake`, et chaque ordinateur de la liste dit s'il peut être réveillé (`wake=yes`) : le protocole passe de 37 à 38.
- Sur la carte d'un ordinateur hors ligne, « Réveiller » marche dès que sa carte est connue, et dit en bas de la fenêtre que le signal est parti ; avant, il reste grisé, avec une bulle qui dit pourquoi.
- Limite : le réveil ne passe pas Internet, et un ordinateur seulement vu sur le réseau local disparaît de l'accueil quand il s'éteint. « Réveiller » sert donc aux ordinateurs du compte, qui restent à l'écran hors ligne, et qui ont été vus allumés sur ce réseau. La carte réseau doit aussi accepter le réveil (réglage du BIOS et de Windows).

**Ce qui se voit.** « Réveiller » allume un ordinateur du compte éteint sur le même réseau. Les deux PC se mettent à jour ensemble.

## D314. Réordonner les ordinateurs en les faisant glisser (2026-10-14, pendant MZ)

**Pourquoi.** La poignée dessinée dans le coin de chaque carte attendait sa fonction depuis [D280](#d280-le-nouvel-accueil-remplace-lancien-dune-seule-pièce-2026-10-14-pendant-mz).

**Ce qui est fait.**
- La poignée d'une carte, ou celle qui ouvre une ligne en vue liste, se prend à la souris : la carte suit la main, soulevée par son ombre, et les autres glissent pour lui faire de la place là où elle tomberait. Lâchée, elle y reste ; Échap, ou une fenêtre qui prend la souris, la remet à sa place.
- L'ordre est gardé par empreinte dans `home-layout.conf`, avec la vue ([D310](#d310-la-page--ordinateurs--la-recherche-le-filtre-et-les-deux-vues-2026-10-14-pendant-mz)), écrit loin du fil qui dessine. Les ordinateurs rangés viennent d'abord, dans leur ordre ; un ordinateur jamais rangé vient après, à la place que lui donne sa présence. Un rangement fait sous une recherche ou un filtre range ceux qui se voient et garde les autres derrière. Ces deux calculs sont purs, rangés avec la présence dans `zyr-session`, et essayés sur tout système.
- Toutes les cartes glissent désormais vers leur place au lieu d'y sauter, ce qui se voit aussi quand un filtre ou la largeur de la fenêtre les déplace.

**Ce qui se voit.** La poignée marche, sur l'accueil comme sur la page « Ordinateurs », et l'ordre choisi revient à chaque ouverture.

## D315. Des cartes d'ordinateur sans menu, au fond d'écran entier, et un verre qui se détache (2026-10-15, pendant MZ)

**Pourquoi.** Sur les cartes des autres ordinateurs, l'image était bien plus large qu'un écran : le fond d'écran rapporté ([D312](#d312-le-vrai-fond-décran-des-autres-ordinateurs-sur-leurs-cartes-2026-10-14-pendant-mz)) n'y tenait pas entier. Ce que la carte offrait d'autre qu'une session se cachait derrière un menu à trois points. Et les plaques de verre ([D305](#d305-la-barre-de-gauche-range-ses-mots-sur-deux-plaques-de-verre-2026-10-14-pendant-mz)), teintées des couleurs mêmes des dunes, s'y fondaient.

**Ce qui est fait.**
- L'image d'une carte prend le format d'un écran, 16 sur 9, sur toute la largeur de la carte, et la carte grandit d'autant : la vignette du fond d'écran, faite au même format, s'y voit entière.
- Le menu à trois points disparaît. Ce qu'il offrait (par le réseau local seulement, son journal, mettre fin à sa session, l'oublier) devient une rangée de boutons à icône à côté de « Se connecter », nommés au survol, et dans la vue liste à gauche de ce bouton. Mettre fin à une session et oublier un ordinateur demandent un second clic, comme les autres gestes qu'on ne défait pas, puisqu'ils ne sont plus qu'à un clic. Le bouton principal ne garde que son icône quand son mot n'a plus la place. Le seul menu qui reste est celui du filtre.
- Un bouton peut ne porter qu'une icône et une bulle : la pièce commune de `home/ui/` le sait, au lieu d'un bouton de plus dessiné à part. Le « Réveiller » grisé passe par elle aussi.
- Le verre gagne trois rôles de la charte, dans les deux thèmes : un contour sombre et chaud qui le sépare des dunes (`--glass-edge`, qui était un trait blanc), un reflet clair juste à l'intérieur (`--glass-shine`) et une ombre douce qui le soulève (`--shadow-glass`). Sa teinte est un peu plus dense.

**Ce qui se voit.** Le fond d'écran d'un ordinateur se voit entier sur sa carte, ses gestes sont sous la main sans ouvrir de menu, et la barre de gauche comme le bloc « Accès distant » se détachent nettement des dunes.

## D316. « Ajouter un ordinateur » comme « Voir les détails », et quatre retouches de l'accueil (2026-10-15, pendant MZ)

**Pourquoi.** La fenêtre « Ajouter un ordinateur » restait une colonne de champs quand « Voir les détails » range tout en groupes encadrés. Les paramètres grandissaient trop sur un grand écran ([D294](#d294-les-paramètres-grandissent-avec-la-fenêtre-2026-10-14-pendant-mz)). Le slogan centré sous la marque ([D293](#d293-la-version-descend-dans-la-barre-de-gauche-2026-10-14-pendant-mz)) partait à gauche du nom. Et les cartes d'ordinateur ayant grandi ([D315](#d315-des-cartes-dordinateur-sans-menu-au-fond-décran-entier-et-un-verre-qui-se-détache-2026-10-15-pendant-mz)), les actions rapides, plus basses, posaient leur texte sur leur icône.

**Ce qui est fait.**
- « Ajouter un ordinateur » prend la largeur et la forme de « Voir les détails » : l'encadré de cet ordinateur, puis le groupe « L'autre ordinateur », ses champs dans un cadre (l'empreinte en travers, l'adresse et le nom côte à côte), puis le groupe des ordinateurs ajoutés manuellement, chacun avec son icône, son nom, son adresse et « Oublier ». Le titre d'un groupe, son cadre et la pastille d'une icône sont désormais des pièces communes aux fenêtres, au lieu d'être propres aux détails.
- Les paramètres grandissent au plus d'un dixième, et non plus d'un tiers.
- Le slogan commence sous le nom « ZyrDesk », aligné à gauche avec lui.
- Une action rapide trop basse pour mettre son icône au-dessus de ses mots les pose côte à côte, le bouton rond au bout.

**Ce qui se voit.** Deux fenêtres qui se ressemblent, des paramètres à une taille raisonnable, un slogan aligné sur le nom, et des actions rapides lisibles à toutes les hauteurs.

## D317. Réorganiser à la demande, boutons teintés, champs qui s'éclairent (2026-10-15, pendant MZ)

**Pourquoi.** Retours de Victor sur l'accueil : les poignées des cartes, toujours là, encombraient ([D314](#d314-réordonner-les-ordinateurs-en-les-faisant-glisser-2026-10-14-pendant-mz)) ; la pastille de présence empilait un disque blanc, un halo et un point ; les boutons secondaires, gris et cerclés, faisaient daté ; le halo d'un champ actif se détachait de son contour ; le pointeur ne devenait pas un curseur de texte sur les champs ; le slogan n'était centré ni sur la marque ni sur le nom ([D316](#d316-ajouter-un-ordinateur-comme-voir-les-détails-et-quatre-retouches-de-laccueil-2026-10-15-pendant-mz)) ; et il fallait rester plus de dix secondes dans une session pour que la carte reçoive le fond d'écran ([D312](#d312-le-vrai-fond-décran-des-autres-ordinateurs-sur-leurs-cartes-2026-10-14-pendant-mz)).

**Ce qui est fait.**
- Un bouton « Réorganiser » rejoint la barre du haut, à côté des deux vues. Allumé, il fait paraître la poignée de chaque carte ; éteint, ou par Échap, elles disparaissent. Les boutons allumés ou éteints de la barre sont une seule pièce.
- La pastille de présence quitte l'image d'une carte, que le fond d'écran se voie sans rien dessus : c'est un simple point, sans halo, devant le nom de l'ordinateur, sur la carte comme dans la vue liste.
- Les boutons secondaires (`Kind::Quiet`) sont teintés du doré et écrits en doré, avec un contour doré léger qui se renforce au survol. Le teint est mêlé à la surface et non posé dessus, pour se lire pareil sur une image.
- Un champ actif prend un contour doré entouré d'une lueur douce qui en part directement, au lieu d'un anneau séparé. La recherche et les champs des fenêtres partagent ce dessin.
- Le cadre d'un champ répond à la main : un clic y met le clavier, et le pointeur y devient celui du texte. Au-dessus d'un champ du système, la fenêtre le laisse montrer son propre pointeur.
- Le slogan est centré, en largeur et dans ses lignes, sous la marque et le nom pris ensemble.
- Le fond d'écran est demandé deux secondes après l'ouverture d'une session, au lieu de dix : une session courte le rapporte aussi.

**Ce qui se voit.** Des cartes dégagées, un fond d'écran sans rien dessus, la présence devant le nom, des boutons dans le thème, des champs qui s'éclairent proprement, et le fond d'écran sur la carte presque aussitôt.

## D318. La fenêtre se rouvre agrandie si on l'a laissée agrandie (2026-10-15, pendant MZ)

**Pourquoi.** La fenêtre s'ouvrait toujours à sa taille de départ, même pour quelqu'un qui la garde agrandie : il fallait l'agrandir à chaque ouverture.

**Ce qui est fait.** Chaque fois que la fenêtre passe d'agrandie à normale ou l'inverse, `main_window` l'écrit dans `window.conf` (`maximized = yes` ou `no`), seulement quand l'état change. Rien n'est écrit tant qu'elle est cachée (elle prend sa taille une première fois avant d'être montrée) ni pendant le plein écran d'une session, qui n'est pas une façon de laisser la fenêtre ; en sortir rend l'état d'avant, qui est celui qu'on garde. Au démarrage, l'état est lu avant l'ouverture et la fenêtre se montre agrandie ou non.

**Ce qui se voit.** ZyrDesk se rouvre comme on l'a laissé : agrandi ou à sa taille.

## D319. Les contacts façon Parsec, réglés ordinateur par ordinateur (2026-10-15, pendant MZ)

**Pourquoi.** Victor veut les amis de Parsec : une demande qu'on accepte, des droits par ami (manette, clavier, souris, « peut se connecter sans mon accord ») et, sur l'ordinateur joint, une question « Accepter » ou Ctrl+F1. Mais réglés ordinateur par ordinateur : chez Parsec, un ami qui a une permission vise tous les PC du compte. C'était déjà la ligne de [D122](#d122-un-contact-nouvre-rien--les-partages-sont-explicites-nommés-et-se-retirent-2026-09-02-clôture-de-o2) : un contact n'ouvre rien, et un partage nomme une machine. Cette décision la réalise, et lève les deux réserves de D122 : les droits fins sont respectés, et l'accord à chaque session existe.

**Ce qui est fait.**
- **La page Contacts** n'est plus grisée. On y invite quelqu'un par son nom d'utilisateur, on accepte ou refuse une demande reçue, on retire une demande envoyée. Chaque contact a sa carte, et dans sa carte chaque ordinateur du compte a son interrupteur : prêté ou non. Prêté, une ligne dit ce que le contact peut y faire : clavier, souris, « Sans mon accord ». Mettre fin à un contact demande un second clic et reprend tout ce qui lui était prêté. À l'accueil, le bloc « Contacts et accès partagés » montre les vrais contacts, et « Inviter un contact » marche, en action rapide comme dans le bloc.
- **Prêter un ordinateur, c'est un partage du serveur** (SERVER.md §5) : l'interrupteur le crée ou le retire, et ses droits se changent en place. Voir et entendre vont avec tout ordinateur prêté (`connect`, `audio`) : c'est l'équivalent de la manette seule de Parsec, puisqu'il n'y a pas de manette ici. Le clavier, la souris et une permission nouvelle, `unattended` (« Sans mon accord »), se règlent. La manette est montrée avec « Bientôt » : le produit n'en transmet pas (D10). Pas de durée pour l'instant, comme chez Parsec ; le modèle garde l'expiration.
- **Les rôles de la maquette** (Admin, Contrôle, Lecture) deviennent ces interrupteurs : « Lecture » est un ordinateur prêté sans clavier ni souris. « Admin » n'avait rien de défini, il est retiré.
- **L'ordinateur prêté fait respecter les droits.** Son service sait qui est entré (`visitor.rs`) : un ordinateur du compte, un ordinateur écrit à la main ou vu sur un réseau local de confiance peuvent tout, même s'ils sont aussi celui d'un contact ; le ticket d'un contact nomme son partage. Pour un contact, le clavier et la souris sont retenus dans le tunnel, par un tamis que le service donne au côté hôte (`zyr_tunnel::Sieve`) : le flux du lecteur y est découpé en messages entiers (`zyr_media::control::Frames`), et chacun passe intact ou pas du tout, selon son genre. Le moteur ne sait rien des contacts. Un droit repris en pleine session relâche d'abord tout ce qui était appuyé ; les droits sont relus chaque seconde, et un partage repris ferme la session. Un contact ne reçoit jamais le journal, les mesures ni le fond d'écran ; le presse-papiers, les fichiers, Ctrl+Alt+Suppr et le verrouillage demandent le clavier.
- **L'accord.** Un contact sans « Sans mon accord » attend à la porte, sa session pas encore ouverte (`accord.rs`). La fenêtre lit ce qui attend deux fois par seconde, passe devant avec la question, et le dit aussi en bulle près de l'horloge. « Accepter » ou Ctrl+F1, de n'importe où, le laisse entrer ; « Refuser » le renvoie ; sans réponse dans la demi-minute, il est refusé. Ctrl+F1 n'est pris au système que pendant qu'une demande attend. Le PC qui voulait entrer dit que la personne a dit non, ou que personne n'a répondu (`reach.declined`, `reach.unanswered`), et ne réessaie pas.
- **Être prévenu.** Un chiffre doré sur « Contacts » compte les demandes reçues, et une bulle près de l'horloge dit chaque demande nouvelle ; celles qui attendaient déjà au démarrage restent au chiffre.
- **Corrigé au serveur.** Retirer un contact révoquait ses partages sans le dire à personne et laissait tourner une session ouverte sous l'un d'eux. Redonner l'accès à un ordinateur dont le partage avait expiré ressuscitait l'ancien. Une demande et sa réponse ne prévenaient qu'un compte : tous les PC des deux comptes le sont désormais. Côté appareil, un ordinateur que le compte prête ne revient plus comme « partagé par » soi-même.
- **Les dialectes montent ensemble** : le serveur passe à 3 (une permission qu'une moitié ne connaît pas se lit et n'accorde rien), le tube à 40, le canal ZyrDesk à 24 (un refus dit par la personne voyage comme un fait). Le serveur se met à jour avec les deux PC.

**Ce qui se voit.** Une page Contacts complète, un interrupteur par ordinateur et par contact, un contact qui ne touche que ce qu'on lui a prêté, et une question « Accepter » ou Ctrl+F1 quand il veut entrer.

## D320. Une pause du Wi-Fi n'est pas une route pleine (2026-10-16, pendant MZ)

> Revient sur [D265](#d265-le-débit-suit-ce-que-la-route-porte-2026-10-10-pendant-mz), dont la dernière ligne disait quoi surveiller : « des plafonds sur une route qui portait tout ».

**Le constat.** En réseau local, un portable en Wi-Fi 6 face à un PC en câble, Victor voyait l'image devenir floue, redevenir nette, puis floue encore, en boucle, avec le voyant de connexion allumé. Aucune perte, un signal à 99 %. Le journal le dit : la carte Wi-Fi se tait par moments soixante à soixante-dix millisecondes (« longest silence out of it 62.2 ms », l'aller-retour qui passe de 2 à 8 ms), puis livre d'un bloc les quatre ou cinq images retenues. Chacune a « attendu » plus qu'un intervalle, le lecteur y lisait une route pleine, et le plafond tombait de moitié (de 15 à 7,7 Mb/s), pour remonter de 25 % toutes les deux secondes, une vingtaine de secondes jusqu'au débit choisi, et retomber à la pause suivante. La route, elle, portait tout.

**Ce qui est fait.** Une image qui arrive après la précédente en moins de la moitié du temps qui les a séparées au départ est passée avec elle : la route les a retenues ensemble et lâchées ensemble. Une route pleine les fait passer l'une après l'autre, pas plus vite qu'elles ne partent. Seule la première image retenue compte donc contre la route ; les suivantes, quand elles ont attendu, ne comptent ni pour ni contre, comme celles qui suivent une image clé. C'est la façon dont WebRTC regroupe une rafale après une pause. Une route vraiment pleine reste trouvée pleine, pause ou non : les images qu'elle laisse passer une à une continuent de compter.

**Ce qui se voit.** Plus de flou en boucle sur un Wi-Fi qui marque des pauses sans rien perdre. Le voyant peut encore s'allumer pendant une pause : elle est réelle, et une image arrive en retard.

**Ce qui se lit dans le journal.** La ligne `road` de chaque seconde dit, quand il y en a eu, combien d'images ont été lâchées ensemble après une pause : « road: 57 pictures, the road 9 % full on average and 40 % at worst, 3 more held by a pause and let through together, ... ».

**Les essais.** Une route large qui s'arrête un dixième de seconde chaque seconde ne fait rien tomber, et sa lecture compte les images lâchées ensemble. Une route trop étroite qui marque aussi une pause est toujours trouvée pleine. Rien d'autre ne change : seul le lecteur décide, le dialogue avec l'hôte reste le même.

## D321. Une route large qui cale n'est pas une route pleine (2026-10-22, pendant MZ)

> Complète [D320](#d320-une-pause-du-wi-fi-nest-pas-une-route-pleine-2026-10-16-pendant-mz), qui ne couvrait que la pause franche.

**Le constat.** En réseau local, les deux PC en câble, l'image devenait floue par à-coups et le voyant de connexion restait allumé. Aucune perte, une carte à un gigabit. Le journal du lecteur le dit : plusieurs fois par seconde, l'arrivée cale trente à cent millisecondes, puis ce qui a été retenu arrive au compte-gouttes, une image toutes les dix à vingt millisecondes, avant de rattraper d'un coup. D320 ne reconnaissait que la rafale franche après une pause ; ici les images arrivent l'une après l'autre, chacune en retard, et le lecteur lisait une route pleine (« 211 % »), alors qu'il arrivait plus que le débit choisi. Le plafond tombait, remontait deux secondes plus tard, retombait. Et chaque changement de débit coûte une image clé à l'encodeur NVIDIA (FFmpeg le relance à chaque fois, D265), serrée dans la place d'une image ordinaire : c'est elle, floue, qu'on voyait à chaque à-coup.

**Ce qui est fait.** Le lecteur mesure aussi la largeur de la route. Les paquets d'une image partent ensemble de l'hôte ; le temps entre le premier et le dernier arrivé est ce que le lien le plus étroit a mis à la faire passer (la dispersion d'un train de paquets, qui sert ailleurs à mesurer la capacité d'un chemin). Pour chaque image d'au moins 16 Kio, cette vitesse est notée ; la largeur est la médiane de la dernière seconde, crue à partir de dix images. Une route qui passe les images au moins trois fois plus vite que le flux n'arrive n'est pas celle qui déborde : ce qui y attend a attendu un calage, et le plafond ne bouge pas. Une route étroite, ou partagée avec d'autres, fait passer les images à peu près au rythme où elles arrivent, et la chute se décide comme avant. Les pertes font toujours tomber le plafond, quelle que soit la largeur.

**Ce que ça coûte.** Une route très large qui se rétrécit d'un coup est reconnue un peu plus tard : le temps que les images lentes deviennent la majorité de la seconde. Sur une route cinquante fois plus large que le flux qui tombe à la moitié du débit, la première chute vient au bout de vingt et une images, un tiers de seconde.

**Ce qui reste.** Les calages eux-mêmes. Ils sont réels, et ce sont eux qui allument le voyant : des images arrivent en retard. Leur origine n'est pas encore établie, entre le service de l'hôte, la route et la réception du client ; le journal du service de l'ordinateur regardé, qui le dirait, ne portait pas ses propres lignes dans le relevé de ce jour.

**Ce qui se lit dans le journal.** La ligne `road` du lecteur dit la largeur : « ..., pictures passing at 750000 kb/s, 42500 kb/s arrived, ... ». Une route lue pleine à son pire mais large ne fait plus bouger le plafond.

**Les essais.** Une route large qui cale chaque seconde puis laisse filer au compte-gouttes ce qu'elle a retenu ne fait rien tomber, et sa lecture dit sa largeur ; sans la largeur, ce même essai faisait tomber le plafond. Une route large qui se rétrécit est trouvée pleine en moins d'une demi-seconde. Les essais de D265 et D320 passent inchangés.

## D322. Le serveur du compte dit s'il répond, en bas de la barre de gauche (2026-10-22, pendant MZ)

**Le constat.** Le serveur de Victor n'était plus à jour depuis le passage aux contacts ([D319](#d319-les-contacts-façon-parsec-réglés-ordinateur-par-ordinateur-2026-10-15-pendant-mz)). Le service ne recevait donc plus la liste des ordinateurs du compte : les ordinateurs éteints avaient disparu de l'accueil, et « Réveiller » avec eux. Rien ne le disait, sauf une ligne dans les paramètres, qu'il fallait aller lire.

**Ce qui est fait.** Sous le nom de la personne, en bas de la barre de gauche, un point précède le nom du serveur : vert quand il répond ; orange, avec « {serveur} est injoignable » en orange, quand il ne répond pas. La bulle au survol dit pourquoi, avec les mêmes mots que les paramètres (« le serveur et cet ordinateur n'ont pas la même version : mettez l'un des deux à jour »). Les deux endroits tirent leur phrase d'une seule aide (`home/words.rs`).

**Ce qui se voit.** On sait d'un coup d'œil, depuis n'importe quelle page, si le compte est en ligne.

## D323. Le point du serveur sur les initiales, et l'en-tête de la barre centré (2026-10-22, pendant MZ)

> Retouche [D322](#d322-le-serveur-du-compte-dit-sil-répond-en-bas-de-la-barre-de-gauche-2026-10-22-pendant-mz) le jour même.

**Ce qui est fait.** Le point devant le nom du serveur prenait la place du nom, coupé (« ZyrDesk-VRO… »). Il passe sur les initiales, en bas à droite, détaché par un anneau de la couleur du fond, et la ligne sous le nom retrouve toute sa largeur : le nom du serveur quand il répond, « Hors ligne » en orange quand il ne répond pas (« injoignable » en entier ne tenait pas), la raison restant dans la bulle. En haut de la barre de gauche, le logo, le nom et le slogan forment un bloc centré sur la largeur de la barre, au lieu de partir du bord gauche.

**Ce qui se voit.** Un nom de serveur entier, un point d'état comme sur une messagerie, et un en-tête au milieu de la barre.

## D324. La ligne `vitals` dit qui occupe la carte graphique (2026-10-24, pendant MZ)

> Complète la ligne de chaque seconde décrite plus haut (tri `vitals`).

**Le constat.** Pendant une session, le Gestionnaire des tâches de l'ordinateur regardé montrait la partie 3D de sa carte graphique occupée à plus de 90 %, au nom du moteur hôte. Le dessin que le moteur demande à la carte se mesure pourtant en centièmes de milliseconde par image, et l'encodage a sa partie à lui (« Video Encode »). Le journal ne disait rien de la carte : ni quelle partie était occupée, ni par quel programme.

**Ce qui est fait.** La ligne `vitals` de chaque seconde dit aussi, pour chaque partie de chaque carte graphique occupée au moins 2 % du temps, combien elle l'a été, et par quels programmes (jusqu'à quatre, au moins 2 % chacun, avec leur numéro). Ce sont les compteurs que lit le Gestionnaire des tâches (« GPU Engine », « Utilization Percentage »), lus par le service, sur le fil qui lit déjà le reste, à la plus basse priorité. Windows fait lui-même le calcul entre deux lectures. Un Windows sans ces compteurs n'écrit simplement pas cette partie.

**Ce qui se voit.** Rien à l'écran. À la fin de la ligne `vitals` : « ; graphics engines 3D 94 % (zyrdeskd.exe (2210) 93 %), VideoEncode 9 % (zyrdeskd.exe (2210) 9 %) ».

## D325. Le moteur hôte attend l'écran sans le harceler (2026-10-24, pendant MZ)

**Le constat.** Le journal du moteur hôte comptait chaque seconde plus de 8 000 attentes de l'écran qui ne donnaient rien (« 8088 waits gave nothing »), pour soixante images. L'attente de Windows (la duplication du bureau) se compte en millisecondes entières, et le moteur arrondissait vers le bas ce qui restait avant l'image suivante : sous une milliseconde, il ne restait rien, et le moteur redemandait l'écran sans attendre, en boucle, jusqu'à l'heure de l'image. Une centaine d'appels pour rien avant chaque image, quelques pourcents d'un cœur, et le premier suspect des plus de 90 % de 3D que le Gestionnaire des tâches mettait au nom du moteur ([D324](#d324-la-ligne-vitals-dit-qui-occupe-la-carte-graphique-2026-10-24-pendant-mz)).

**Ce qui est fait.** Moins d'une milliseconde restante s'attend comme une milliseconde. Une image nouvelle de l'écran met toujours fin à l'attente aussitôt : elle part sans un instant de plus. Seule une image qui part sans nouveauté de l'écran (une image renvoyée à l'identique, ou une image retenue par la cadence) peut partir jusqu'à une milliseconde plus tard qu'avant ; la cadence se compte sur l'heure prévue, pas sur l'heure de départ, et ce retard ne s'additionne pas.

**Ce qui se voit.** Rien à l'écran. Dans le journal `pace`, quelques centaines d'attentes vides par seconde au lieu de milliers, et des images renvoyées un peu moins ponctuelles (« repeats ... ms late »). La ligne `vitals` dit si la partie 3D de la carte retombe.

## D326. Le moteur hôte dit combien de temps il attend l'écran (2026-10-24, pendant MZ)

> Fait suite à [D325](#d325-le-moteur-hôte-attend-lécran-sans-le-harceler-2026-10-24-pendant-mz), dont le suspect est écarté.

**Le constat.** Après D325, le moteur hôte ne demande plus l'écran que cent cinquante fois par seconde au lieu de huit mille, et prend moins de processeur. La partie 3D de la carte, elle, reste occupée de 90 à 96 % à son nom (ligne `vitals`, D324), alors que ses deux passes de dessin par image ne coûtent presque rien. La boucle n'était donc pas la cause.

**La piste.** Entre deux images, le moteur passe presque tout son temps dans l'attente de Windows (la duplication du bureau), qui rend la main à la prochaine image de l'écran. Si Windows compte cette attente comme du travail 3D, la part 3D du moteur doit suivre le temps passé à attendre, image ou pas, et non ce qu'il dessine.

**Ce qui est fait.** La ligne `capture` de chaque seconde (tri `pace`) dit le temps passé à attendre l'écran : « ..., 0 pointer only, 870 ms spent waiting on the screen; encoder: ... ». Mise en regard de la part 3D de la ligne `vitals` de la même seconde, elle confirme ou écarte la piste avant de toucher à la façon d'attendre.

**Ce qui se voit.** Rien à l'écran.

## D327. Une attente de l'écran qui n'attend pas ne fige plus la session (2026-10-25, pendant MZ)

**Le constat.** En réseau local, la session se figeait régulièrement et il fallait se déconnecter pour repartir. Le journal du lecteur le dit : les images arrivent toutes, entières, et sont décodées, mais plus aucune n'est affichée (« shown 0 », toutes remplacées par la suivante). Juste avant, le fil qui date les rafraîchissements de l'écran écrivait « one every 0.000 ms, 10332899 passed over unwoken » : l'attente de Windows (`WaitForVBlank`) rendait la main sans attendre, des millions de fois par seconde. Tant que la fenêtre passait par le compositeur, ce fil ne servait pas et rien ne se voyait ; dès qu'elle est passée directement à l'écran, le lecteur a pris ce rafraîchissement de durée nulle pour l'écran, et aucune image n'est plus jamais arrivée à son heure.

**Ce qui est fait.** Un réveil moins d'une milliseconde après le précédent n'est pas un rafraîchissement : il n'est pas compté. Huit d'affilée et l'écran est lâché, ses rafraîchissements tus, le lecteur affichant alors les images comme lorsqu'il ne connaît pas l'écran ; le fil réessaie un dixième de seconde plus tard, comme quand l'attente échoue.

**Ce qui se voit.** La session ne se fige plus dans ce cas. Dans le journal (tri `picture`), la ligne des rafraîchissements compte les réveils qui n'ont pas attendu (« ..., 0 wakes that did not wait »), et une ligne dit quand l'écran est lâché pour cette raison.

## D328. La ligne `vitals` dit ce qu'est la carte réseau, d'après son pilote (2026-10-25, pendant MZ)

**Le constat.** Sur les deux ordinateurs, la ligne `vitals` nommait « VROOT » la carte qui portait une session en réseau local, une carte virtuelle (type 53) annoncée à 100 Gb/s, alors que le VPN de ce nom est coupé depuis des mois selon son propriétaire. Le nom d'une carte est choisi par la personne ; il ne dit pas si c'est une carte réelle, un tunnel ou un commutateur virtuel.

**Ce qui est fait.** La ligne dit aussi ce que le pilote dit de la carte : « card VROOT (WireGuard Tunnel, type 53, 100000 Mb/s, up) ».

**Ce qui se voit.** Rien à l'écran. Dans le journal, tri `vitals`, on sait par quelle carte passe vraiment une session.

## D329. Le service et le moteur écrivent dans leur journal ce qui les fait tomber (2026-10-26, pendant MZ)

**Le constat.** En pleine session, le service de l'hôte s'est arrêté net : plus d'image, l'ordinateur parti du réseau local puis du serveur, son moteur arrêté au même instant, et il a fallu remettre le service en route. Son journal ne dit rien : pas de ligne d'arrêt, et le redémarrage trouve un bureau laissé « par une exécution qui n'a pas fini ». L'Observateur d'événements de Windows dit ce qui s'est passé : une faute d'accès mémoire (0xc0000005) dans `ntdll.dll`, après 29 heures de marche. Il ne dit pas d'où venait l'appel. Un service n'a pas de console : ce que Rust dit d'une panique part sur une sortie que personne ne lit, et une faute que Windows attrape ne laisse que cette ligne-là.

**Ce qui est fait.** `zyr-system` (`felled.rs`) prend, pour qui le demande, chaque panique et chaque faute que rien ne traite, et les dit en lignes avant de laisser le programme finir comme il l'aurait fait (Windows garde son propre rapport). Pour une faute : son code, le module et l'endroit où elle a eu lieu, ce qui a été touché ; pour les deux : la pile, en modules et décalages, puis en fonctions et lignes. Le service et chaque moteur le demandent, chacun dans son journal, rouvert pour chaque ligne afin que rien ne dépende de l'état du programme qui tombe. La version finale garde les lignes du code (`debug = "line-tables-only"`) ; `zyrdeskd` n'est pas dépouillé, et Windows pose son `.pdb` à côté du programme, sans le grossir. Les autres programmes restent dépouillés comme avant.

**Ce qui se voit.** Rien à l'écran. Dans le journal, tri `service` ou `engine` : « panicked in thread ... at ... », ou « fault 0xc0000005 in thread ... at ntdll.dll+0x..., writing 0x... », puis « its stack then: ... » et « and as functions: ... ». Un programme dont le tas est déjà abîmé peut tomber à nouveau en écrivant ces lignes : il finit alors comme avant, sans elles.

## D330. Un ordinateur du compte se révoque depuis sa carte (2026-10-28, pendant MZ)

**Le constat.** Révoquer un ordinateur du compte demandait d'aller dans les Paramètres, onglet Compte, et d'y retrouver la bonne ligne parmi les appareils, alors que l'ordinateur est déjà là, avec sa carte, dans la page Ordinateurs.

**Ce qui est fait.** La carte (et la ligne de la liste) d'un ordinateur qui fait partie du compte offre « Révoquer du compte », un bouton à icône parmi ceux qui sont à côté de « Se connecter ». Comme mettre fin à une session ou oublier un ordinateur, il demande un second clic (D315). C'est la même demande au service que depuis les Paramètres, qui la gardent. Cet ordinateur-ci n'a pas de carte et ne se révoque donc pas de là.

**Ce qui se voit.** Sur la carte d'un ordinateur du compte, une icône de sortie ; au survol « Révoquer du compte », au premier clic « Confirmer », au second l'ordinateur quitte le compte.

## D331. La barre d'ouverture arrondie de bout en bout, et les mots des chiffres du menu sur une ligne (2026-10-28, pendant MZ)

**Le constat.** Pendant l'ouverture d'une session, le morceau doré qui va et vient sur le fil était coupé net aux deux bouts du fil, carré au lieu d'arrondi, et le fil, de 4 px, était trop fin pour que ses bouts arrondis se voient. Dans le menu du bouton flottant, « Encodage distant » ne tenait pas dans sa colonne de 78 px : le mot passait sur deux lignes et sa seconde ligne tombait sur le chiffre.

**Ce qui est fait.** Le morceau raccourcit en arrivant au bout du fil au lieu d'y être coupé, et reste arrondi à ses deux bouts tout du long ; le fil passe à 6 px. Chaque colonne des chiffres du menu prend au moins 78 px, et la largeur de son mot quand il est plus large ; la carte s'élargit d'autant.

**Ce qui se voit.** Une barre d'ouverture entièrement arrondie, fil et morceau. Dans le menu, « Encodage distant » sur une ligne, au-dessus de « 2.52 ms ».

## D332. Un journal qui ne prend plus ses lignes se rouvre et dit pourquoi (2026-10-31, pendant MZ)

**Le constat.** Trois fois, sur deux hôtes, le service a passé des heures de session sans qu'une seule de ses lignes arrive dans son journal : ni `tunnel`, ni `vitals`, ni la demande de journal venue de l'autre ordinateur, alors que l'image passait parfaitement et que les aides qu'il lance (presse-papiers, bureau), qui ouvrent le même fichier chacune de leur côté, y écrivaient les leurs. Deux de ces trois fois, le service est ensuite tombé (D329), sans que ses lignes de chute n'apparaissent. Le journal ne disait pas pourquoi il se taisait : une écriture refusée était ignorée, et un verrou laissé par un fil tombé taisait toutes les suivantes.

**Ce qui est fait.** `Log` garde le chemin de son fichier. Une ligne que le fichier ouvert refuse fait rouvrir le fichier par ce chemin ; la nouvelle ouverture dit d'abord « the journal's open file stopped taking lines (raison), and was opened again », puis la ligne, et c'est par elle que tout passe ensuite. L'ancienne poignée est lâchée sans être fermée : si elle a cessé de marcher, son numéro est peut-être déjà celui d'autre chose dans le programme. Un verrou laissé par un fil tombé est dit une fois, et le journal continue. Chaque ligne part en un seul morceau, pour qu'une ligne d'un autre programme ne tombe plus au milieu.

**Ce qui se voit.** Rien à l'écran. Dans le journal du service, une ligne « stopped taking lines » ou « a thread fell while it held this journal » quand cela arrive, avec la raison donnée par Windows, et les lignes du service qui reprennent. Cela ne corrige pas encore la chute : cela dit ce qui l'annonce.

## D333. Ce qui fait tomber un programme est dit sans demander de mémoire (2026-10-31, pendant MZ)

**Le constat.** Le service d'un hôte est retombé après 52 heures de marche, d'une faute d'accès mémoire dans `ntdll.dll` (0xc0000005), à un autre endroit que la fois d'avant. Le programme qui est tombé portait déjà le filtre de D329, et le journal n'en a gardé aucune ligne. Ce filtre composait chaque ligne en demandant de la mémoire au tas, et rouvrait le journal pour chacune, ce qui en demande aussi. Or une faute dans `ntdll`, à des endroits qui changent, est la marque d'un tas déjà abîmé : la première demande refait tomber le programme avant qu'il ait rien dit.

**Ce qui est fait.** `Log::last_words` écrit une ligne sans rien demander au tas : elle est composée dans une place fixe (`Room`, 8 Ko au plus, coupée au-delà sur une lettre entière) et passe par un fichier déjà ouvert, sans être raccourci ni rouvert. Le fichier n'est attendu qu'un instant, puisque le fil qui tombe peut être celui qui le tient. Le service et chaque moteur ouvrent, dès leur départ, un journal à part pour cela seul, au lieu de le rouvrir à chaque ligne comme le disait D329. Le filtre compose dans une place fixe la faute (son code, le numéro du fil, le module et le décalage, ce qui a été touché) puis la pile en modules et décalages. Il les écrit avant la seule étape qui demande de la mémoire, la pile en fonctions, qui vient en dernier et nomme aussi le fil. Si le tas est cassé, c'est elle seule qui manque.

**Ce qui se voit.** Rien à l'écran. Dans le journal, après une chute : « fault 0xc0000005 in thread 1234 at ntdll.dll+0x..., reading 0x... », puis « its stack then: ... », puis, si le programme tient jusque-là, « and as functions, in thread ...: ... ».

## D334. La bibliothèque Wi-Fi reste chargée une fois trouvée (2026-10-31, pendant MZ)

**Le constat.** Une relecture de tout le code du service qui parle directement à Windows, à la recherche de ce qui abîme sa mémoire au fil des jours (D332, D333), n'a trouvé aucun défaut certain. Elle a relevé un seul suspect. `wlanapi.dll` était chargée à l'ouverture de la première session et déchargée à la fin de la dernière, après un abonnement aux nouvelles des cartes. L'ordre de fermeture est juste, mais Windows ne promet pas qu'une bibliothèque a tout lâché de ce qu'elle a mis en place pour une poignée une fois celle-ci fermée. Un reste de son travail touchant une bibliothèque partie ferait tomber le service bien plus tard, dans `ntdll`, à un endroit chaque fois différent. C'est le seul code du service qui charge et décharge une bibliothèque en boucle. Au passage, le déchargement prévu quand une fonction manque ne pouvait jamais avoir lieu.

**Ce qui est fait.** La bibliothèque est cherchée la première fois qu'on en a besoin, puis gardée pour toute la vie du programme, comme celles de `connectivity.rs` et `attention.rs`. Une poignée reste ouverte le temps des sessions, puis se ferme comme avant.

**Ce qui se voit.** Rien. C'est une précaution, pas une cause démontrée.

## D335. Le service a sa console, dans un fichier (2026-11-01, pendant MZ)

**Le constat.** Le service d'un hôte est retombé en pleine session, cette fois avec un journal qui écrivait normalement jusqu'au bout : à la dernière seconde, tout le service s'est figé près de 370 ms, puis plus rien. Ni « panicked », ni « fault » : le filtre de D333, qui n'a pourtant plus besoin de mémoire, n'a pas été appelé. Un programme peut finir sans passer par lui. Rust l'arrête de lui-même quand la mémoire lui est refusée, quand une pile déborde, ou quand son propre fonctionnement renonce. Windows l'arrête de même quand il trouve son tas abîmé. Dans les trois premiers cas, Rust dit une dernière phrase, sur la console et nulle part ailleurs. Le moteur a la sienne dans `engine-console.log` depuis longtemps ; le service, démarré par Windows, n'en a aucune, et ces mots partaient dans le vide.

**Ce qui est fait.** `zyr-system` (`felled.rs`) fait aboutir, pour le programme qui le demande, sa sortie d'erreur à la fin d'un fichier, après une ligne qui marque le début de cette exécution, comme pour le moteur. Le service le demande à son départ, dans `service-console.log`, à côté de son journal. Le journal le rassemble avec les autres, sous « The service's console », et « Vider » le vide avec eux.

**Ce qui se voit.** Dans le journal, une section de plus : en temps normal, une ligne « --- service starting --- » par démarrage ; après une chute de ce genre, la phrase de Rust, par exemple « memory allocation of ... bytes failed » ou « has overflowed its stack ». Le cas du tas abîmé ne dit rien ici ; l'Observateur d'événements le nomme (0xc0000374).

## D336. Le travail du service a sa propre pile, et ses derniers mots n'en demandent presque pas (2026-11-01, pendant MZ)

**Le constat.** Les symboles publics de Microsoft placent les trois chutes du service dans `ntdll.dll`, chaque fois dans ce qui gère une faute ou la pile : `RtlpUnwindPrologue`, `RtlDispatchException` et `_alloca_probe`. C'est la marque d'une pile épuisée : Windows tombe en traitant la faute, faute de place pour la traiter, et rien de ce qui devait la dire (le filtre de D333, la phrase de Rust de D335) n'a la place de tourner. Le fil sur lequel Windows appelle le service n'est pas créé par Rust : sa pile est celle par défaut du programme, un mégaoctet, et rien n'y est gardé en réserve pour dire qu'elle déborde. Les fils créés par Rust gardent 20 Ko en réserve. Le filtre de D333 en demandait davantage à lui seul, avec ses trois places de 4 et 8 Ko.

**Ce qui est fait.** Le travail du service (`zyr_service::run`) tourne sur un fil créé pour lui, `zyrdeskd-service`, avec une pile de 8 Mo, réservée et prise au fur et à mesure. Si elle déborde quand même, Rust nomme le fil dans la console du service. `Log::last_words` n'assemble plus sa ligne : il écrit l'en-tête, les mots puis la fin de ligne, chacun depuis l'endroit où il se trouve, sans limite de longueur. Le filtre se contente de places de 512 et 2048 octets. Après un débordement de pile, il ne nomme plus les fonctions, ce qui demande trop de place.

**Ce qui se voit.** Rien à l'écran. Si la pile du travail du service était trop petite, les chutes cessent. Sinon, la prochaine laisse dans la console du service « thread '...' has overflowed its stack », et dans son journal « fault 0xc00000fd ... » suivi de la pile, ce qui nomme ce qui s'empile. La cause exacte n'est pas encore démontrée.

## D337. Une porte fermée lâche les sessions qu'elle attendait, et une attente sans réponse finit (2026-11-03, pendant MZ)

**Le constat.** Au démarrage d'un hôte, l'accès à distance est resté sur « démarrage en cours » : toutes les cinq secondes, le tunnel ne s'ouvrait pas, son port étant « déjà utilisé » (10048). Deux demandes de session du portable, arrivées pendant que la porte était ouverte, attendaient toujours le portable, avec des centaines de sondes sans réponse. Pour attendre une session, l'aiguilleur garde une branche de relais, et cette branche tient une copie de l'aiguilleur, donc de sa socket et de son port. La porte s'est fermée (ZyrDesk n'était pas encore à l'écran), mais les deux attentes ont gardé le port, et la porte n'a jamais pu se rouvrir. Deux défauts se cumulaient. Fermer la porte n'oubliait pas les sessions qu'elle attendait. Et une attente ne finissait que lorsqu'elle n'avait plus aucune route, alors que la dernière route n'est jamais abandonnée, pour qu'une session ait toujours de quoi envoyer : un ordinateur qui n'est jamais venu restait attendu tant que le service tournait.

**Ce qui est fait.** La porte qui se ferme fait oublier à son aiguilleur tous ceux qu'il attendait (`Junction::forget_everyone`), ce qui met fin aux branches de relais et rend le port. Une attente finit deux minutes après la dernière réponse d'une de ses routes, qu'il lui reste une route ou non. La patience de D130 ne change pas : chaque réponse la renouvelle, et une session vivante n'est jamais touchée.

**Ce qui se voit.** L'accès à distance s'ouvre dès que ZyrDesk est à l'écran, même après des tentatives de connexion restées sans suite. Le journal ne se remplit plus de sondes vers un ordinateur qui n'est jamais venu.

## D338. Une image sort des tubes locaux d'un seul coup (2026-12-22, pendant MZ)

> Achève [D261](#d261-les-paquets-dune-image-passent-les-tubes-locaux-dun-seul-coup-2026-10-10-pendant-mz), qui n'avait réglé que l'écriture. Première étape d'une revue complète du code demandée par Victor, pour jouer en streaming.

**Le constat.** Une image traverse deux tubes locaux, du moteur hôte à son service, puis du service du client au lecteur. Depuis D261 elle y entre d'un seul coup, mais elle en ressortait par miettes : sous Windows, la bibliothèque des entrées et sorties (`mio`) lit un tube par morceaux de 4 Ko, quelle que soit la place qu'on lui donne, et ne demande le suivant qu'une fois celui-ci pris. Une image de 100 Ko coûtait donc vingt-cinq tours de la boucle, sur chaque ordinateur. Le tube ne gardait de plus que 64 Ko : écrire une image plus grosse attendait que l'autre bout en ait lu une partie, à ce même rythme.

**La mesure.** Le banc (`zyr-cli bench`) écrit maintenant comme le moteur, et GitHub le lance à chaque envoi sur un vrai Windows, en version finale. Entre l'envoi d'avant et celui de ce changement, l'aller-retour médian ajouté par les tubes et le tunnel est passé de 4,4 à 3,5 ms à 40 Mb/s, et de 6,2 à 5,5 ms à 80 Mb/s. Ces chiffres sont trop hauts dans l'absolu : ce jour-là le banc comptait aussi une attente à lui, corrigée depuis (son moteur de remplacement attendait un tic de l'horloge de Windows, jusqu'à 16 ms). La première version de cette décision l'attribuait aux tubes, à tort.

**Ce qui est fait.** Le lien local a ses propres lectures et écritures sous Windows (`zyr-link`, `windows_stream.rs`) : une lecture prend tout ce que le tube contient, jusqu'à 256 Ko, et le tube garde 512 Ko, de quoi prendre une image entière sans attendre. La plupart des opérations se terminent sur place, sans un tour de boucle ; pour les autres, un fil du système attend et réveille la tâche. Le format sur le tube ne change pas, ni qui peut l'ouvrir. Le tube de commande de la fenêtre, qui ne porte pas d'image, garde la bibliothèque.

**Les essais.** Tous ceux du lien passent sur les vrais tubes de Windows ; un de plus vérifie qu'une attente abandonnée ne prend rien à la suivante.

**Ce qui se voit.** Rien à l'écran, sinon une image un peu plus tôt et plus régulière. Dans le journal, les écritures de la ligne `tunnel` du client et de la ligne `link` de l'hôte. Le gain se lit d'un envoi à l'autre à l'étape « Mesurer ce que coûte le tunnel » de GitHub.

**Mesuré depuis, le banc corrigé.** Sur le même Windows de GitHub, les tubes et le tunnel ajoutent en tout 0,6 à 0,7 ms à un aller-retour à 40 Mb/s, et 0,8 à 0,9 ms à 80 Mb/s, sans un paquet perdu.

## D339. Changer de débit ne coûte plus d'image clé sur une carte NVIDIA (2026-12-22, pendant MZ)

> Finit ce que [D265](#d265-le-débit-suit-ce-que-la-route-porte-2026-10-10-pendant-mz) laissait à « l'étape suivante », et que [D321](#d321-une-route-large-qui-cale-nest-pas-une-route-pleine-2026-10-22-pendant-mz) a retrouvé dans un journal : c'est cette image clé, floue, qu'on voyait à chaque à-coup.

**Le constat.** Quand le débit demandé change, FFmpeg remet l'encodeur NVIDIA à zéro et lui demande une image clé. Une image clé pèse plusieurs images ordinaires, et l'encodeur n'a la place que d'une : elle sort floue, et l'image met un moment à se refaire. Depuis que le débit suit la route, cela arrive à chaque ajustement, donc justement quand le réseau hésite.

**Ce qui est fait.** Notre FFmpeg est corrigé (`packaging/ffmpeg/patches/nvenc-rate-without-key-frame.patch`) : l'encodeur prend le nouveau débit à l'image suivante et continue de la précédente. NVIDIA le permet pour un débit seul, et son propre exemple à faible latence fait ainsi. C'est le premier changement que ZyrDesk apporte à FFmpeg ; il s'applique à la compilation, sans aucune tolérance, et s'il ne s'applique plus à une version future, la compilation s'arrête. Les DLL de `vendor/ffmpeg` sont refaites.

**Une source AMD qui a changé sous le même nom.** L'archive d'en-têtes AMD 1.5.3 n'a plus l'empreinte notée en octobre : elle a été remplacée après sa publication. Le script l'a refusée, comme il le doit. Les mêmes en-têtes sont désormais pris dans le dépôt officiel d'AMD, au commit de cette version, dont l'empreinte ne peut pas changer. Ce que notre FFmpeg en emploie est identique dans les deux.

**Ce qui n'est pas vérifié ici.** Aucune carte NVIDIA n'est disponible sur la machine de développement. Dans le journal `pace` de l'hôte, les images clés sont comptées par raison : la raison « l'encodeur lui-même » doit disparaître aux changements de débit (lignes « stream ... now at ... kb/s »). Si la carte refusait le nouveau débit, `engine` dirait « failed to reconfigure nvenc ».

**Ce qui se voit.** Plus de flou d'un instant quand le débit s'ajuste ou quand on bouge le curseur de débit, sur un hôte NVIDIA.

## D340. Une vraie carte passe toujours devant un VPN (2026-12-22, pendant MZ)

> Répond à [D328](#d328-la-ligne-vitals-dit-ce-quest-la-carte-réseau-daprès-son-pilote-2026-10-25-pendant-mz), qui trouvait deux ordinateurs du même réseau reliés par une carte « WireGuard Tunnel ». Revient sur D83, qui comptait sur la course entre les adresses pour écarter le détour.

**Le constat.** Un ordinateur qui a un VPN a plusieurs adresses, et rien ne préférait la bonne. Tout se jouait à qui répond le premier, puis la route choisie n'était presque plus jamais quittée :

- les aller-retours étaient mesurés en millisecondes entières : un câble à 0,3 ms et un VPN à 0,6 ms valaient tous les deux zéro ;
- une route qui a déjà porté de l'image gardait sa place contre toute autre, quoi que l'autre mesure ;
- par le bouton du réseau local, toutes les adresses étaient essayées en même temps et la première gagnait, sans changement possible ensuite.

Un VPN entre deux ordinateurs du même bureau répond presque aussi vite que le câble qu'il emprunte. Il pouvait donc prendre la session une fois sur deux, et la garder : chaque paquet de l'image était chiffré une seconde fois par un programme qui les rend par à-coups. C'est une explication possible des calages de [D321](#d321-une-route-large-qui-cale-nest-pas-une-route-pleine-2026-10-22-pendant-mz), pas une preuve.

**Ce qui est fait.** Windows sait par quelle carte part un paquet, et si cette carte est réelle (`zyr-system`, `leaving.rs`). L'aiguilleur range donc les routes directes en trois : vraie carte, carte virtuelle, VPN. La mieux rangée qui répond prend la session aussitôt, et ne la perd pour un détour que si elle ne répond plus du tout. À rang égal, la plus courte, mesurée désormais à la microseconde. La question est reposée toutes les cinq secondes : un VPN s'allume et s'éteint pendant une session. Par le bouton du réseau local, les adresses qui passent par un VPN partent 0,4 seconde après les autres. Un ordinateur nomme enfin jusqu'à seize de ses adresses au lieu de huit : rangées par numéro, une pile de cartes virtuelles pouvait cacher la vraie.

**Ce qui reste.** Si un VPN capte tout le réseau local (il annonce `192.168.x.x` comme sien), Windows y envoie tout, et il n'y a pas de route droite à choisir. Le journal le dit alors : « by a VPN » suit l'adresse. Il faut le régler dans le VPN.

**Ce qui se voit.** Rien à l'écran. Dans le journal du service, « now through 192.168.1.20:47000, 0.42 ms, instead of 10.0.0.2:47000 by a VPN ».

## D341. Une session ne meurt plus d'une question posée à côté, ni du serveur (2026-12-22, pendant MZ)

**Le constat, lu dans le code.** Deux façons de tuer une session saine ouverte par le compte :

- *Demander le journal de l'ordinateur d'en face pendant qu'on le regarde.* La question est une petite session à part, mais l'aiguilleur ne gardait qu'une adresse de carte par ordinateur : la question prenait celle de l'image, et l'emportait en finissant. L'image se figeait, et la session par le relais mourait en trente secondes.
- *Perdre le lien avec le serveur du compte.* Une box qui redémarre, un Wi-Fi qui change, et le serveur annonçait à l'autre ordinateur que la session était finie ; celui-ci rendait la route, alors que l'image passait toujours. C'est le contraire de ce que promet [SERVER.md](SERVER.md) §2 : « ce qui ne passe pas par lui continue ».

**Ce qui est fait.** Chaque session a sa carte. Le serveur ne dit plus à personne qu'une session est finie parce qu'un appareil a perdu son lien : il attend deux minutes, puis oublie en silence ce qu'il gardait de lui. Une session finie par quelqu'un, un appareil révoqué ou un partage retiré la terminent comme avant. Et un ordinateur dont les paquets arrivent n'est plus oublié faute de réponse aux sondes.

**Deux choses de plus au même endroit.** Une session par le relais gardait 256 paquets en attente, trente millisecondes d'image à 80 Mb/s, et perdait le reste sans le dire : elle en garde désormais autant qu'une session directe, et ce qui se perd est écrit. Un ordinateur ne peut plus faire retenir plus de 32 routes vers lui.

**Le serveur est à mettre à jour** pour la seconde moitié. Un ancien serveur continue de marcher, avec l'ancien défaut. Aucun dialogue ne change.

**Les essais.** Le vrai câble prend la session au VPN qui la tenait, ne la lui rend pas pour une sonde manquée, et la perd si un VPN s'en empare ; deux sessions vers le même ordinateur ne se touchent pas ; le lien perdu en pleine session n'est annoncé que comme une absence, et révoquer l'appareil la termine toujours.

## D342. Le service ne charge plus le code des autres : les compteurs de la carte graphique partent (2026-12-22, pendant MZ)

> Retire la mesure de [D324](#d324-la-ligne-vitals-dit-qui-occupe-la-carte-graphique-2026-10-24-pendant-mz). Suite de [D329](#d329-le-service-et-le-moteur-écrivent-dans-leur-journal-ce-qui-les-fait-tomber-2026-10-26-pendant-mz), [D333](#d333-ce-qui-fait-tomber-un-programme-est-dit-sans-demander-de-mémoire-2026-10-31-pendant-mz), [D335](#d335-le-service-a-sa-console-dans-un-fichier-2026-11-01-pendant-mz) et [D336](#d336-le-travail-du-service-a-sa-propre-pile-et-ses-derniers-mots-nen-demandent-presque-pas-2026-11-01-pendant-mz).

**Le suspect.** Tout le code du service qui parle à Windows a été relu : aucune faute de mémoire de notre côté. Mais entre le 22 et le 25 octobre, une seule chose nouvelle est entrée dans le service : la lecture, chaque seconde, des compteurs de performance de Windows pour la carte graphique. La première chute date du 26, après 29 heures de marche ; je n'en trouve aucune trace avant. Ces compteurs ne se lisent pas comme les autres : Windows charge dans le programme qui les demande les bibliothèques de ceux qui en publient (pilotes, logiciels installés), et une faute dans l'une d'elles fait tomber ce programme. Cela explique tout ce qui a été vu, à commencer par des fautes à des endroits chaque fois différents de `ntdll`, un journal dont le fichier cesse de prendre des lignes ([D332](#d332-un-journal-qui-ne-prend-plus-ses-lignes-se-rouvre-et-dit-pourquoi-2026-10-31-pendant-mz)), et un détecteur de chute jamais appelé. **C'est le meilleur suspect, pas une preuve.**

**Ce qui est fait.** La mesure est retirée entièrement. Elle n'avait plus d'usage : la question qu'elle posait est suivie autrement depuis [D326](#d326-le-moteur-hôte-dit-combien-de-temps-il-attend-lécran-2026-10-24-pendant-mz). Le service n'a plus aucun chemin vers ces compteurs, et le commentaire du fichier dit pourquoi. À la place, la ligne `vitals` dit ce que le service tient lui-même : « this program holds 512 handles, 24 threads and 90 MB ». Un chiffre qui monte d'heure en heure dirait une fuite, l'autre façon pour un service de tomber au bout d'un jour.

**Ce qu'il faut regarder.** Si le service tient plusieurs jours, le suspect était le bon. S'il retombe, les lignes `vitals` des heures d'avant disent si quelque chose montait.

**Ce qui se voit.** Rien à l'écran. Le Gestionnaire des tâches de Windows montre toujours qui occupe la carte.

## D343. Rien ne passe plus à côté de l'image qui la gêne (2026-12-22, pendant MZ)

**Le constat.** Une relecture de ce que le service fait pendant une session, à côté du transport de l'image, a trouvé cinq choses qui lui prennent du temps ou de la route :

- *Le réseau local balayé toutes les trente secondes.* Tant qu'aucun autre ZyrDesk n'est connu sur le réseau, donc pendant toute session à travers Internet, le service frappait à ses 254 adresses d'un coup. Pour chaque adresse vide, Windows demande à tout le réseau à qui elle est, et en Wi-Fi ces questions partent à la vitesse la plus lente : l'air est pris pendant un bon dixième de seconde.
- *Le journal écrit sur place, un à la fois.* Chaque ligne attendait le disque, et l'antivirus derrière ; et quand le fichier passe 12 Mo, six mégaoctets sont recopiés pendant que tout ce qui a quelque chose à dire attend, y compris le code qui reçoit les paquets.
- *Le presse-papiers relu en entier quatre fois par seconde.* Une grande capture d'écran laissée là était relue et empreinte deux fois à chaque tour.
- *La lecture des compteurs passait devant le jeu.* Son fil était « au plus bas », mais au plus bas d'un service qui passe devant tout le monde pendant une session ([D264](#d264-le-service-passe-devant-les-autres-programmes-pendant-une-session-2026-10-10-pendant-mz)).
- *Un fichier collé envoyé par morceaux de 256 Ko* : sur une ligne à 50 Mb/s, chaque morceau retenait trois images.

**Ce qui est fait.**

- Pas de balayage tant qu'une session est ouverte. Les annonces et les questions aux ordinateurs connus continuent.
- Le journal du service, celui de chaque moteur et celui de la fenêtre sont écrits par un fil à eux : celui qui parle continue aussitôt. L'ordre et la date de chaque ligne ne changent pas, et ce qui a été dit est écrit avant que le programme finisse. Les derniers mots d'un programme qui tombe gardent leur chemin direct.
- Les octets du presse-papiers ne sont relus que quand la ligne qui les nomme change.
- Les compteurs ne sont lus que quand rien d'autre ne veut le processeur.
- La taille des morceaux de fichier suit la route : de 32 à 256 Ko, plus petits dès qu'un morceau met plus de 20 ms. Un collage va aussi vite qu'avant sur un réseau local, et laisse passer l'image ailleurs. Au passage, un ordinateur d'en face ne peut plus demander un morceau de plusieurs gigaoctets, ce qui aurait fait tomber le service.

**Ce qui se voit.** Rien à l'écran, sinon des à-coups en moins, surtout en Wi-Fi et à travers Internet. Ce n'est pas mesuré ici.

**Ce qui reste.** Pendant une session, l'hôte relance toutes les sept secondes deux petits programmes d'aide (le pointeur et le presse-papiers). Un seul, gardé le temps de la session, ferait moins de bruit ; il demande de revoir comment ils finissent.

## D344. Le clavier et la souris arrivent tels qu'ils sont partis (2026-12-22, pendant MZ)

> Suite de la revue de [D338](#d338-une-image-sort-des-tubes-locaux-dun-seul-coup-2026-12-22-pendant-mz). Tous ces défauts ont été trouvés en lisant le code, aucun n'avait été rapporté.

**Verr. Num et Pause étaient pris l'un pour l'autre.** Windows annonce ces deux touches à une fenêtre avec le même numéro, distinguées par une marque, et le clavier les numérote à l'envers de cette marque. Le numéro voyageait tel que la fenêtre l'avait reçu et était rejoué comme si un clavier l'avait envoyé : Verr. Num ne faisait rien en face, et Pause basculait Verr. Num. Le moteur hôte rejoue désormais Verr. Num par sa place et Pause par son nom, la seule façon que Windows offre. Rien ne change dans ce qui voyage.

**Un bouton de souris pouvait rester enfoncé dans un jeu.** En mode Jeu, la fenêtre n'écoute la souris que lorsque le pointeur est sur l'image. Un bouton appuyé sur l'image et relâché ailleurs (menu ouvert au milieu d'un tir, fenêtre passée devant) n'était donc jamais relâché en face. Son relâchement part maintenant où que soit la main, et lui seul.

**Le menu ouvert dans un jeu.** La main qui va vers le menu ne joue plus : le jeu ne reçoit ni ses mouvements ni ses clics, et le pointeur se voit. Un clic sur l'image referme le menu sans tirer, et le pointeur est repris au centre aussitôt, là où il fallait jusqu'à une seconde pendant laquelle il pouvait sortir de l'image. De même quand la souris passe au jeu par le raccourci.

**Une souris de gaucher** l'est aussi en mode Jeu : la souris y est lue directement, sans le réglage de Windows qui échange les boutons.

**Une souris très rapide.** Certaines envoient huit mille relevés par seconde, et chacun faisait un paquet pour les deux services. Ceux qui se suivent à moins d'une demi-milliseconde sont additionnés. Une souris à mille relevés, la plus courante chez les joueurs, n'attend jamais, et une touche, un bouton ou la molette emporte aussitôt ce qui attendait.

**Vérifié.** Par des essais, dont un où huit cents relevés à cette cadence passent par un vrai lien : la distance arrive entière, le clic à sa place, dans trois fois moins de messages. Ce que Windows fait des deux touches ne se vérifie qu'à la main.

## D345. Une image qui revient est la même session (2026-12-22, pendant MZ)

> Complète [D138](#d138-la-patience-dune-session-est-un-seul-nombre-et-les-moteurs-ne-décident-plus-seuls-2026-09-04-pendant-m6) et les reprises automatiques.

**Le constat.** Quand une session tombe et que son image revient d'elle-même, tout était relu dans les réglages. Ce qui avait été choisi pendant la session et n'est écrit nulle part était perdu : la souris repassait du jeu au bureau sous la main, un son coupé ici reprenait, le bandeau de statistiques et les voyants disparaissaient, un bouton flottant caché revenait.

**Ce qui est fait.** Ces choix restent où la personne les a laissés jusqu'à la fin de la session. Une nouvelle session repart des réglages, comme avant.

**L'ordinateur qui regarde sert la session d'abord.** La fenêtre passe devant les autres programmes le temps d'une session, comme le service et le moteur hôte le font déjà ; le fil qui écoute les touches réservées de Windows passe devant ceux qui dessinent. L'écran ne s'éteint plus et l'ordinateur ne s'endort plus pendant une session : regarder un film en face, ou jouer sans toucher à la souris d'ici, ne disait rien à ce Windows.

**L'accueil ne bat plus sous l'image.** Son animation d'ouverture, cachée par l'image, continuait de réveiller la fenêtre à chaque image de l'écran, toute la session. Elle s'arrête quand l'image la couvre.

**L'écran qui change en plein écran.** Une définition ou une échelle qui change sous une session en plein écran laissait la fenêtre à l'ancienne taille : elle reprend l'écran entier.

## D346. Le son ne prend plus de retard, et un trou ne claque plus (2026-12-22, pendant MZ)

**Le retard qui s'installait.** Le son attend dans une petite réserve de 20 ms. Après un à-coup du réseau, plusieurs tranches arrivent d'un coup et la réserve grossit, jusqu'à 60 ms ; rien ne la ramenait, et le son restait derrière l'image toute la session. Une horloge un peu plus rapide en face faisait pareil lentement, jusqu'au moment où cinq tranches étaient jetées d'un coup, ce qui s'entend. Désormais, une réserve qui n'est jamais redescendue pendant deux secondes perd une tranche, en fondant deux tranches en une : le son revient avec l'image sans que rien ne s'entende. Une route qui tremble et se sert de cette réserve la garde.

**Le claquement.** Une tranche manquante était remplacée par un silence net. Ce n'est pas le silence qu'on entend, c'est la coupure. Le son d'avant s'éteint maintenant sur cinq millisecondes, celui d'après remonte sur deux, et de même quand le son s'arrête ou reprend.

**Ce qui se voit.** Dans la ligne de mesures du lecteur, « melted » compte les tranches fondues. Quelques-unes après un à-coup sont normales ; un flot continu dirait que la route tremble plus que la réserve ne le croit.

## D347. Le compte remarque un serveur qui se tait, et ne laisse plus de porte ouverte pour personne (2026-12-22, pendant MZ)

> Suite de la revue de [D338](#d338-une-image-sort-des-tubes-locaux-dun-seul-coup-2026-12-22-pendant-mz). Défauts trouvés en lisant, jamais rapportés.

**Un serveur muet n'était jamais remarqué.** Le lien au serveur devait se rouvrir après une minute et demie de silence. Mais ce compte repartait de zéro à chaque battement que cet ordinateur envoyait lui-même, toutes les trente secondes : il n'arrivait jamais au bout. Un serveur disparu sans un mot (box redémarrée, coupure) laissait donc l'ordinateur se croire relié jusqu'à ce que Windows s'en aperçoive. Le compte part maintenant du dernier mot entendu.

**Une réponse arrivée trop tard.** Quand le serveur répondait après que la personne avait renoncé, l'ordinateur d'en face gardait sa porte ouverte pour une session où personne ne venait. Le serveur est maintenant prévenu.

**Un nom qui mène à plusieurs adresses.** Seule la première était essayée, et rien ne dit que c'est la bonne : toutes le sont. Pour savoir sous quelle adresse la box le montre, l'ordinateur interroge le serveur en IPv4 quand il le peut, puisque c'est la seule qu'une box change.

**Le serveur ne dit plus quels noms existent.** Un mot de passe refusé répondait bien plus vite pour un nom inconnu que pour un nom connu, malgré l'intention écrite dans le code : la vérification échouait avant de calculer. Elle calcule maintenant autant dans les deux cas. Il faut mettre le serveur à jour pour en profiter.

## D348. L'ordinateur regardé ne lance plus un programme toutes les trois secondes (2026-12-22, pendant MZ)

**Le constat.** La forme du pointeur et le presse-papiers ne se lisent que depuis la session de l'écran, donc par un petit programme lancé là. Ces aides vivaient dix secondes et une neuve partait toutes les sept, pour qu'aucune ne survive au service. Pendant une session, l'ordinateur regardé lançait ainsi jusqu'à deux programmes toutes les sept secondes, un millier par heure. Lancer un programme coûte bien plus que ce que celui-ci vient lire : Windows lit le registre, l'antivirus regarde le programme, et tout cela au milieu du jeu de quelqu'un.

**Ce qui est fait.** Une aide est lancée une fois et gardée. Elle est liée au service de la même façon que le moteur hôte : le service la lâche ou tombe, elle s'arrête aussitôt. Une autre prend sa place si elle a disparu, si l'écran est passé à une autre session de Windows, et de toute façon toutes les dix minutes, parce qu'un programme qui ne répond jamais de ce qu'il a copié peut retenir celle qui le lit. Celle qui tient les fichiers de l'ordinateur d'en face n'est jamais remplacée tant qu'elle les tient.

**Ce qui n'est pas vérifié ici.** La façon de garder est essayée, le lancement dans la session de l'écran demande le service installé sous Windows. À regarder : le pointeur change de forme pendant une session, et un copier-coller passe dans les deux sens, texte, image et fichiers. Dans le journal, « reading it from the session that owns the screen » (étiquettes `pointer` et `clipboard`) une fois par session, et aucune ligne « what reads it has gone ». L'effet sur les à-coups est attendu, pas mesuré.

## D349. La découverte par annonce n'avait jamais fonctionné (2026-12-22, pendant MZ)

> Corrige [D17](#d17-sur-un-réseau-local-plus-rien-à-recopier-ni-à-taper-2026-08-18-pendant-m4), et le diagnostic de [D19](#d19-la-découverte-appelle-au-lieu-dattendre-dêtre-entendue-2026-08-19-pendant-m4), qui accusait les box.

**Le constat.** Chaque ordinateur s'annonçait sous son empreinte entière, soit soixante-quatre lettres. Un nom d'annonce en porte soixante-trois au plus : le message partait, et aucun ordinateur ne pouvait le lire. Deux ZyrDesk annoncés sur la même machine ne se voyaient pas ; avec une lettre de moins, ils se voient en moins d'une seconde. C'est donc l'appel direct de D19, et lui seul, qui a toujours trouvé les ordinateurs. Les box qui laissent tomber ces annonces existent, mais rien ne dit que celle de l'époque en était.

**Ce qui est fait.** Le nom d'annonce est la première moitié de l'empreinte ; l'empreinte entière voyage à côté, comme avant, et c'est toujours elle qui est vérifiée. Les deux chemins remplissent la même liste. Comme une annonce nomme toutes les adresses d'un ordinateur sans dire laquelle est joignable, toutes sont interrogées, et celle d'où il répond devient la sienne. Son adresse interne n'est plus nommée.

**Ce qui se voit.** Un ordinateur du réseau apparaît plus vite, et sur les grands réseaux que l'appel direct ne parcourt pas. Dans le journal, « found ... on the local network », qui n'y était jamais.

## D350. Rien de ce qui vient d'Internet n'est pris pour un voisin (2026-12-22, pendant MZ)

> Tient la promesse de [D17](#d17-sur-un-réseau-local-plus-rien-à-recopier-ni-à-taper-2026-08-18-pendant-m4) : « rien venu d'ailleurs que du réseau local n'entre par là ». Le code ne la tenait pas.

**Le constat.** « Faire confiance à mon réseau local » admet, sans rien demander, les ordinateurs entendus sur ce réseau. Mais rien ne vérifiait d'où venait ce qui était entendu. Deux ports écoutent, et l'un des deux aussi en IPv6, où beaucoup d'ordinateurs sont joignables directement depuis Internet quand la box ne filtre pas ce côté-là. Un seul message suffisait alors à un inconnu pour être tenu pour un voisin, et donc pour prendre la main sur cet ordinateur. Trouvé en lisant ; rien ne dit que cela ait servi à quelqu'un.

**Ce qui est fait.** L'annonce ne se fait plus qu'en IPv4, et la règle du pare-feu de Windows ne laisse entrer sur son port que ce qui vient des réseaux de cet ordinateur. L'appel direct n'écoute que les adresses privées, celles des VPN comprises, et celles des réseaux de ses propres cartes ; le reste n'est ni noté ni même répondu, et le journal le dit une fois. La liste des voisins a une taille maximale.

**Ce qui reste, et qui est un choix à faire.** Sur un réseau qui n'est pas à soi (hôtel, café, école), l'interrupteur activé admet toujours n'importe quel ordinateur présent qui s'annonce comme un ZyrDesk. C'est ce que D17 assumait. Ne faire confiance qu'aux réseaux que Windows classe « privés » le fermerait, au prix d'un réglage de Windows à corriger chez ceux dont le réseau de la maison est classé « public ».

## D351. Un appareil révoqué perd sa session en cours, et ce qu'une relecture a repris de la nuit (2026-12-22, pendant MZ)

> Une relecture indépendante de tous les changements de cette revue. Corrige des points de [D340](#d340-une-vraie-carte-passe-toujours-devant-un-vpn-2026-12-22-pendant-mz), [D341](#d341-une-session-ne-meurt-plus-dune-question-posée-à-côté-ni-du-serveur-2026-12-22-pendant-mz), [D343](#d343-rien-ne-passe-plus-à-côté-de-limage-qui-la-gêne-2026-12-22-pendant-mz) et [D345](#d345-une-image-qui-revient-est-la-même-session-2026-12-22-pendant-mz).

**Révoquer un appareil ne coupait pas sa session en cours.** C'est le plus grave, et c'était vrai avant cette revue. Le serveur annonçait la fin de la session, mais les paquets vont d'un ordinateur à l'autre sans passer par lui, et la connexion continuait sur la route directe. Un portable volé, sa session ouverte, gardait donc l'écran et le clavier. L'ordinateur regardé s'en charge maintenant lui-même, comme il le fait déjà pour un contact : chaque seconde, il regarde si l'appareil est toujours de son compte, et le renvoie sinon. Un serveur injoignable ne révoque personne. Un ordinateur écrit à la main, ou présent sur un réseau de confiance, reste admis à ce titre.

**Une route qui répond sans rien porter** (un câble derrière un boîtier qui laisse passer les petits paquets et jette les gros) était quittée au bout de vingt secondes, puis reprise aussitôt, parce qu'elle est la plus droite. Elle passe maintenant après toutes les autres pendant une demi-heure, ou jusqu'à ce que quelque chose de vrai la traverse.

**Les fichiers collés par Internet** avançaient au pas : la taille des morceaux se réglait sur le temps qu'ils mettaient, distance comprise, et une distance de plus de vingt millisecondes les gardait au plus petit. Seul compte maintenant le temps au-delà de la distance.

**La mesure de l'ordinateur ne tourne plus tout au bout de la file.** À cette place, un jeu qui prend tout le processeur pouvait l'arrêter pendant qu'elle tenait un verrou dont l'image a besoin. Elle passe simplement après les autres fils du service, et reprend son souffle tous les seize programmes pour ne jamais prendre plus d'une fraction de milliseconde à la fois.

**Le reste.** Un tube local attend le signal de fin d'une opération avant d'en commencer une autre. Une session finie pendant une coupure du serveur lui est dite au retour. Le serveur ne compte une absence que depuis la dernière. La liste des adresses à essayer fait de la place aux nouvelles. Verr. Num et Pause envoyés par un clavier à l'écran sont aussi distingués. Un bouton flottant caché le reste au retour de l'image. Ce qui empêche la fenêtre de démarrer est toujours écrit dans le journal.

## D352. La confiance s'arrête aux réseaux « privés » de Windows (2026-12-22, pendant MZ)

> Tranche ce que [D350](#d350-rien-de-ce-qui-vient-dinternet-nest-pris-pour-un-voisin-2026-12-22-pendant-mz) laissait à choisir, sur décision de Victor. Restreint [D17](#d17-sur-un-réseau-local-plus-rien-à-recopier-ni-à-taper-2026-08-18-pendant-m4).

**Le constat.** « Ordinateurs du réseau local » laissait entrer, sans rien demander, tout ZyrDesk présent sur le même réseau. Chez soi, c'est le but. Sur le Wi-Fi d'un hôtel ou d'un café, c'est n'importe qui.

**Ce qui est fait.** Un voisin n'est admis que si l'on arrive à lui par un réseau que Windows classe « privé », ou celui d'une entreprise. Un réseau « public », ou que Windows ne connaît pas, ne donne confiance à personne. C'est regardé deux fois : quand la liste des admis est refaite, puis à l'arrivée, à l'adresse d'où l'ordinateur parle vraiment, puisqu'une annonce peut nommer n'importe laquelle. Windows répond lui-même, par sa propre interface (`zyr-system`, `networks.rs`) ; le PowerShell que le service lançait à chaque démarrage pour le demander disparaît.

**Ce que ça ne change pas.** Le compte, les partages et les ordinateurs ajoutés à la main entrent comme avant, sur tous les réseaux. Un ordinateur s'affiche toujours à l'écran, quel que soit le réseau.

**Ce qui se voit.** Un réseau de la maison classé « public », ou un VPN que Windows classe ainsi, ne donne plus la confiance : il se passe en « privé » dans les réglages de Windows. Le journal du service le dit : « ... is on a network Windows does not class as private », et une ligne « network » par réseau au démarrage.

## D353. L'installateur est complet, et reprend un ZyrDesk compilé à la main (2026-12-22, pendant MZ)

> Première étape des mises à jour depuis ZyrDesk, demandées par Victor pour ne plus avoir à compiler.

**Ce qui manquait.** L'installateur posait le service et la ligne de commande, jamais la fenêtre : il n'était pas utilisable.

**Ce qui est fait.** Il pose tout le produit, avec ses raccourcis, en anglais ou en français selon Windows. Lancé par-dessus une version installée, il la remplace : le service s'arrête, les fichiers sont remplacés, le service repart. Chaque ancien fichier est renommé avant d'être remplacé et reprend son nom si le nouveau ne passe pas : une installation ratée laisse l'ancienne en marche. C'est aussi lui, en silence, qui fera les mises à jour, pour qu'il n'y ait qu'une façon de poser les fichiers.

**L'ordinateur reste le même.** À la première installation, `zyrdeskd move-in` reprend tout ce qu'avait gardé le ZyrDesk que Windows lance jusque-là, compilé dans un dossier : identité, compte, réglages, ordinateurs connus. Il copie, l'ancien dossier reste entier, et ne touche à rien si la copie installée a déjà servi. L'écran virtuel est prévenu du nouveau dossier, et le démarrage avec Windows suit.

**Les droits.** Le dossier de données est dans `Program Files`, où seuls les administrateurs écrivent, et la fenêtre y garde ses réglages : tous les comptes de l'ordinateur peuvent y écrire, comme dans le dossier d'un projet compilé. La clé privée, elle, n'est plus lisible que du service et des administrateurs, ce qui n'était pas le cas avant.

**Les numéros.** Une version publiée porte le numéro de la compilation de GitHub, un de plus à chaque envoi : 0.1.752 après 0.1.751. Une version compilée à la main reste 0.1.0.

**Vérifié.** Sous Wine avec le vrai service, et à chaque envoi sur un vrai Windows par GitHub : installation, mise à jour par-dessus, service en marche, même identité, désinstallation.

## D354. Chaque envoi qui passe tous les essais devient une version publiée (2026-12-22, pendant MZ)

> Deuxième étape des mises à jour, après [D353](#d353-linstallateur-est-complet-et-reprend-un-zyrdesk-compilé-à-la-main-2026-12-22-pendant-mz).

**Ce qui est fait.** Quand un envoi sur `develop` passe tout ce que GitHub vérifie, l'installateur qu'il vient de fabriquer et d'essayer est publié dans les « Releases » du dépôt, sous `windows-0.1.N`, avec les titres de ce qui a changé depuis la version d'avant. Rien n'est publié si un seul essai échoue.

**Des versions préliminaires, au sens de GitHub.** Le script d'installation du serveur demande à GitHub « la dernière version » : celles de Windows ne doivent jamais prendre cette place, et n'ont pas les fichiers qu'il cherche.

**Les sources de FFmpeg.** Sa licence demande de fournir le code exact à qui reçoit le programme. `packaging/ffmpeg/build.sh sources` le rassemble, modifications comprises ; il est publié une fois par FFmpeg, et chaque version dit où le trouver.

**Pas de clé de signature.** La question s'est posée. Tout vient du même dépôt GitHub : une clé rangée dans ses réglages serait à la portée de qui le contrôle, et ne protégerait que de ce que protègent déjà la liaison chiffrée et l'empreinte que GitHub donne de chaque fichier. Elle deviendra utile le jour où les fichiers passeront par ailleurs. **Ce qui protège les ordinateurs, c'est donc le compte GitHub** : qui le tient peut publier une version.

## D355. ZyrDesk se met à jour depuis sa fenêtre (2026-12-22, pendant MZ)

> Troisième étape, après [D353](#d353-linstallateur-est-complet-et-reprend-un-zyrdesk-compilé-à-la-main-2026-12-22-pendant-mz) et [D354](#d354-chaque-envoi-qui-passe-tous-les-essais-devient-une-version-publiée-2026-12-22-pendant-mz). Donne sa fonction au « Tout est à jour » grisé du plan de l'accueil. Le relais par le serveur, envisagé, est écarté par Victor : GitHub suffit.

**Ce qui se voit.** En bas de la barre de gauche, une ligne dit où en est cet ordinateur : « Tout est à jour », « Mise à jour disponible », le pourcentage du téléchargement. Un clic ouvre le reste : la version installée, ce que change la nouvelle, et « Mettre à jour ». ZyrDesk télécharge, se ferme, s'installe et se rouvre tout seul en disant que c'est fait. Une bulle près de l'horloge prévient une fois par version, la fenêtre étant le plus souvent fermée.

**Rien ne s'installe sans un clic, ni pendant une session.** Une session ouverte dans un sens ou dans l'autre fait attendre la mise à jour, téléchargement compris, et elle part toute seule à la fin. On peut donc la demander depuis une session sur l'ordinateur d'en face.

**Qui fait quoi.** Une brique nouvelle, `zyr-update`, sait lire les versions publiées et rapporter un installateur ; elle a sa raison d'être, parler à GitHub, et n'exécute rien. Le service cherche (à son démarrage, puis toutes les quatre heures), décide et lance l'installateur, ce que Windows lui permet sans demander d'autorisation. La fenêtre montre et transmet (`PROTOCOL` 41).

**Ce qui est vérifié avant d'installer.** Le fichier vient du dépôt de ZyrDesk, par une liaison chiffrée, pèse ce que GitHub annonce et porte l'empreinte que GitHub donne ; sinon il est jeté. Il est posé à côté des programmes et non dans les données, où tous les comptes de l'ordinateur peuvent écrire.

**Si l'installation échoue**, l'ancienne version repart ([D353](#d353-linstallateur-est-complet-et-reprend-un-zyrdesk-compilé-à-la-main-2026-12-22-pendant-mz)). Le service qui s'arrête laisse une note de la version où il allait ; celui qui démarre la lit, dit si c'est fait ou non, et rouvre la fenêtre.

**Un ZyrDesk compilé à la main ne se met pas à jour** : il le dit, et mène aux versions publiées.

## Décisions ouvertes (défauts proposés, à confirmer avant le jalon concerné)

- O1 (avant M5). Concurrence de sessions : défaut = 1 spectateur entrant actif avec reprise possible (takeover), plusieurs sessions sortantes autorisées.
- ~~O2 (avant M5). Modèle de confiance.~~ Clos le 2026-09-02 par D122 : appareils du même compte sans approbation, partages explicites par machine, approbation à la session plus tard ; activation de l'hôte réservée aux administrateurs et TOTP obligatoire à la bêta, inchangés.
- ~~O3 (avant M6). Politique du relais hébergé.~~ Close le 2026-09-03 par le relais lui-même : il vit dans le binaire du serveur (D120), s'auto-héberge, se débraye par `[relay] enabled`, et porte ses quotas par session. Un serveur officiel, s'il vient, sera une instance de ce même binaire avec des quotas par compte, et son hébergement le seul coût d'infrastructure du projet.
- O4 (avant M4). Posture de crédit : défaut = moteurs invisibles dans l'expérience, crédités clairement dans « À propos » et la documentation.
- ~~O5 (avant M2). Choix final iroh contre quinn.~~ Clos le 2026-08-07 par D13.
