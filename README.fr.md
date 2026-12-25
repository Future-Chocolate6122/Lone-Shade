<div align="center">

<img src="assets/lone-shade-logo.png" alt="Logo de Lone Shade" width="160">

# Lone Shade

**Demon's Souls de la PS5, sur votre PC**

Portage non officiel pour Windows avec plus d'ips, un launcher en quatre langues et des améliorations pour les cartes de 8 Go.

[![Télécharger](https://img.shields.io/badge/T%C3%A9l%C3%A9charger-derni%C3%A8re_version-d9743f?style=for-the-badge)](../../releases/latest)
[![Windows 10 et 11](https://img.shields.io/badge/Windows-10_et_11-1f4e5f?style=for-the-badge)](#configuration-requise)
[![Vulkan 1.3](https://img.shields.io/badge/Vulkan-1.3-1f4e5f?style=for-the-badge)](#configuration-requise)
[![Licence GPL-3.0](https://img.shields.io/badge/Licence-GPL--3.0-1f4e5f?style=for-the-badge)](LICENSE)

[English](README.md) · [Español](README.es.md) · **Français** · [Deutsch](README.de.md)

[Nouveautés](#nouveautés) · [Configuration requise](#configuration-requise) · [Premiers pas](#premiers-pas) · [Options](#options) · [Problèmes connus](#problèmes-connus) · [Documentation](#documentation)

<img src="docs/images/fr/launcher-play.png" alt="Page d'accueil du launcher" width="820">

</div>

<br>

> [!IMPORTANT]
> **Le jeu n'est pas inclus.** Il vous faut votre propre copie extraite (PPSA01341 ou PPSA01342).

Lone Shade exécute le programme d'origine du jeu à partir de votre copie, sans émuler le processeur, et l'affiche avec Vulkan. C'est une version modifiée de [Regaliant](https://github.com/SulphurS16/Regaliant) 0.2.3, de SulphurS16.

## Performances

| En marchant dans le niveau 1-1 | Regaliant 0.2.3 | Lone Shade 0.9.0 |
| :--- | :---: | :---: |
| Ips moyennes | 48 | **54** |
| Ips dans le pire passage | 37 | **40** |
| Images de moins de 25 ms | 78 % | **90 %** |

<sub>Ryzen 7 5800X et RTX 5060 Ti de 8 Go, en 1440p avec DLSS Équilibré, textures réduites et sans Frame Generation. Moyenne de trois parcours avec Regaliant, compilé depuis son code, et de quatre avec Lone Shade.</sub>

## Nouveautés

**Version 0.9.2 :** le launcher ne prive plus le jeu de 300 Mo de mémoire de la carte graphique.

**Version 0.9.1 :** le launcher et ses textes, aussi en français, en anglais et en allemand.

**Version 0.9.0**, avec tout ce qui a changé depuis la 0.4.0 :

- **Plus fluide avec Frame Generation sur les cartes NVIDIA :** la mémoire du jeu est copiée vers la carte pendant l'affichage, et les shaders sont plus rapides.
- **Plus de coupures du son**, comme celles de la 0.4.0.
- **Environ 400 Mo de mémoire vidéo en moins** en 1440p, avec les mêmes textures. Lors des tests avec 8 Go, les ips ne chutent plus fortement au changement de carte.
- **Donner la priorité au jeu :** réduit les autres fenêtres pendant que vous jouez pour lui laisser la mémoire vidéo.
- **Toutes les options PC dans le launcher**, et changer Frame Generation n'oblige plus à préparer à nouveau les shaders.
- **F10** affiche et masque les performances pendant la partie.

Tous les changements sont dans le [journal des modifications](CHANGELOG.md) (en anglais).

## Configuration requise

| | |
| :--- | :--- |
| **Système** | Windows 10 ou 11 64 bits, à jour |
| **Carte graphique** | Vulkan 1.3 et au moins 6 Go de mémoire |
| **Processeur** | Avec AVX2 : AMD Ryzen, ou Intel depuis 2013 |
| **RAM** | 32 Go recommandés |
| **Disque** | Environ 5 Go pour les shaders, en plus du jeu |
| **Jeu** | Demon's Souls pour PS5, version 01.007.000, déchiffré ([détails](docs/install.md), en anglais) |

## Premiers pas

1. **Téléchargez** `LoneShade-<version>.zip` depuis la [dernière version](../../releases/latest) et extrayez-le dans un dossier.
2. **Ouvrez** `LoneShade.exe`. Si Windows vous avertit, cliquez sur **Informations complémentaires** puis **Exécuter quand même** : le programme n'est pas signé.
3. **Choisissez** le dossier du jeu.
4. **Cliquez sur Jouer.**

> [!NOTE]
> La première fois, les shaders sont préparés : environ 25 minutes ou plus, selon le PC. Ensuite, le jeu s'ouvre directement.

## Options

<div align="center">
<img src="docs/images/fr/launcher-graphics.png" alt="Page Graphismes du launcher" width="49%">
<img src="docs/images/fr/launcher-settings.png" alt="Page Paramètres du launcher" width="49%">
</div>

<br>

| Option | Effet | Par défaut |
| :--- | :--- | :--- |
| **Langue du launcher** | Français, anglais, espagnol ou allemand | Celle de Windows |
| **Anticrénelage et mise à l'échelle** | DLSS, FSR, XeSS, le TAA du jeu ou aucun | DLSS sur les RTX |
| **Frame Generation** | Ajoute des images générées. Le rendu est plus fluide, mais les commandes ne répondent pas plus vite | Activé : NVIDIA sur les RTX 40 et 50, AMD sur les autres |
| **Textures** | Réduites de 6 à 10 Go, Complètes à partir de 12 Go | Selon votre carte |
| **Donner la priorité au jeu** | Réduit les autres fenêtres quand vous jouez et les rétablit à la fin | Désactivé |
| **Passer les cinématiques de démarrage** | Supprime les logos et coupe la vidéo d'introduction | Désactivé |

Les fichiers de DLSS ne sont pas inclus : le launcher propose de les télécharger auprès de NVIDIA si vous acceptez leur licence. La souris et les touches se règlent dans le jeu, dans **SETTINGS > PC**.

| Touche | Dans le jeu |
| :--- | :--- |
| **F10** | Affiche ou masque les performances |
| **Maj + F10** | Enregistre 60 images, pour signaler un défaut d'affichage |
| **Alt + Entrée** | Bascule entre fenêtre et plein écran |

## Problèmes connus

- Les 60 ips ne sont pas stables dans les zones les plus chargées.
- De brèves saccades sont possibles la première fois que vous arrivez dans une zone.
- Le brouillard peut scintiller sur l'écran de chargement et, parfois, teinter l'image. Cette teinte disparaît en redémarrant le jeu.
- Non testé sur des cartes AMD ou Intel, ni sur une partie complète.
- Il n'y a pas de jeu en ligne.

Il y en a d'autres dans la [liste complète](docs/known-issues.md) (en anglais). Vous en avez trouvé un autre ? Voyez [comment le signaler](docs/report-a-bug.md) (en anglais) et ouvrez-le dans ce dépôt, pas dans celui de Regaliant.

## Documentation

| | |
| :--- | :--- |
| [Installer, mettre à jour et désinstaller](docs/install.md) (en anglais) | [Compiler le projet](docs/building.md) (en anglais) |
| [Commandes](docs/controls.md) (en anglais) | [Réglages](docs/settings.md) (en anglais) |
| [Configuration détaillée](docs/requirements.md) (en anglais) | [Fonctionnement](docs/how-it-works.md) (en anglais) |

## Crédits et licence

Le mérite du portage revient à **SulphurS16** et à ceux qui ont contribué à Regaliant. Toutes les personnes et tous les projets, avec leurs licences, sont dans [CONTRIBUTORS.md](CONTRIBUTORS.md) (en anglais).

Lone Shade est un logiciel libre sous [GNU GPL version 3](LICENSE) ou ultérieure, avec une autorisation supplémentaire pour DLSS et XeSS ([détails](docs/license.md), en anglais).

<sub>Projet ni affilié à Sony Interactive Entertainment, Bluepoint Games ou FromSoftware, ni approuvé par eux. Il n'a pas non plus de lien avec Lone Hunter. Demon's Souls est une marque de Sony Interactive Entertainment.</sub>
