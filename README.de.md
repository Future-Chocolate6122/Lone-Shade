<div align="center">

<img src="assets/lone-shade-logo.png" alt="Logo von Lone Shade" width="160">

# Lone Shade

**Demon's Souls für PS5, auf deinem PC**

Inoffizielle Portierung für Windows mit mehr FPS, einem Launcher in vier Sprachen und Verbesserungen für Karten mit 8 GB.

[![Download](https://img.shields.io/badge/Download-neueste_Version-d9743f?style=for-the-badge)](../../releases/latest)
[![Windows 10 und 11](https://img.shields.io/badge/Windows-10_und_11-1f4e5f?style=for-the-badge)](#voraussetzungen)
[![Vulkan 1.3](https://img.shields.io/badge/Vulkan-1.3-1f4e5f?style=for-the-badge)](#voraussetzungen)
[![Lizenz GPL-3.0](https://img.shields.io/badge/Lizenz-GPL--3.0-1f4e5f?style=for-the-badge)](LICENSE)

[English](README.md) · [Español](README.es.md) · [Français](README.fr.md) · **Deutsch**

[Neuigkeiten](#neuigkeiten) · [Voraussetzungen](#voraussetzungen) · [Erste Schritte](#erste-schritte) · [Optionen](#optionen) · [Bekannte Probleme](#bekannte-probleme) · [Dokumentation](#dokumentation)

<img src="docs/images/de/launcher-play.png" alt="Startseite des Launchers" width="820">

</div>

<br>

> [!IMPORTANT]
> **Das Spiel ist nicht enthalten.** Du brauchst deine eigene ausgelesene Kopie (PPSA01341 oder PPSA01342).

Lone Shade führt das Originalprogramm des Spiels aus deiner Kopie aus, ohne den Prozessor zu emulieren, und zeichnet es mit Vulkan. Es ist eine veränderte Version von [Regaliant](https://github.com/SulphurS16/Regaliant) 0.2.3 von SulphurS16.

## Leistung

| Beim Laufen durch Level 1-1 | Regaliant 0.2.3 | Lone Shade 0.9.0 |
| :--- | :---: | :---: |
| Durchschnittliche FPS | 48 | **54** |
| FPS im schlechtesten Abschnitt | 37 | **40** |
| Bilder unter 25 ms | 78 % | **90 %** |

<sub>Ryzen 7 5800X und RTX 5060 Ti mit 8 GB, in 1440p mit DLSS Ausgewogen, reduzierten Texturen und ohne Frame Generation. Durchschnitt aus drei Durchläufen mit Regaliant, aus dem Quellcode kompiliert, und vier mit Lone Shade.</sub>

## Neuigkeiten

**Version 0.9.2:** Der Launcher nimmt dem Spiel keine 300 MB Grafikspeicher mehr weg.

**Version 0.9.1:** Launcher und Texte jetzt auch auf Deutsch, Englisch und Französisch.

**Version 0.9.0** mit allem, was sich seit 0.4.0 geändert hat:

- **Flüssiger mit Frame Generation auf NVIDIA-Karten:** Der Speicher des Spiels wird während des Zeichnens auf die Karte kopiert, und die Shader laufen schneller.
- **Keine Tonaussetzer mehr** wie in 0.4.0.
- **Etwa 400 MB weniger Grafikspeicher** in 1440p bei gleichen Texturen. In den Tests mit 8 GB brechen die FPS beim Kartenwechsel nicht mehr stark ein.
- **Dem Spiel Vorrang geben:** minimiert die anderen Fenster, während du spielst, damit ihm der Grafikspeicher bleibt.
- **Alle PC-Optionen im Launcher**, und nach einem Wechsel von Frame Generation müssen die Shader nicht mehr neu vorbereitet werden.
- **F10** blendet die Leistungsanzeige im Spiel ein und aus.

Alle Änderungen stehen im [Änderungsprotokoll](CHANGELOG.md) (auf Englisch).

## Voraussetzungen

| | |
| :--- | :--- |
| **System** | Windows 10 oder 11, 64 Bit, aktuell |
| **Grafikkarte** | Vulkan 1.3 und mindestens 6 GB Speicher |
| **Prozessor** | Mit AVX2: AMD Ryzen oder Intel ab 2013 |
| **RAM** | 32 GB empfohlen |
| **Festplatte** | Etwa 5 GB für die Shader, zusätzlich zum Spiel |
| **Spiel** | Demon's Souls für PS5, Version 01.007.000, entschlüsselt ([Details](docs/install.md), auf Englisch) |

## Erste Schritte

1. **Lade** `LoneShade-<Version>.zip` aus der [neuesten Version](../../releases/latest) herunter und entpacke die Datei in einen Ordner.
2. **Öffne** `LoneShade.exe`. Falls Windows warnt, klicke auf **Weitere Informationen** und **Trotzdem ausführen**: Das Programm ist nicht signiert.
3. **Wähle** den Spielordner.
4. **Klicke auf Spielen.**

> [!NOTE]
> Beim ersten Mal werden die Shader vorbereitet: etwa 25 Minuten oder länger, je nach PC. Danach öffnet sich das Spiel direkt.

## Optionen

<div align="center">
<img src="docs/images/de/launcher-graphics.png" alt="Grafikseite des Launchers" width="49%">
<img src="docs/images/de/launcher-settings.png" alt="Einstellungsseite des Launchers" width="49%">
</div>

<br>

| Option | Wirkung | Standard |
| :--- | :--- | :--- |
| **Sprache des Launchers** | Deutsch, Englisch, Spanisch oder Französisch | Die von Windows |
| **Kantenglättung und Upscaling** | DLSS, FSR, XeSS, das TAA des Spiels oder keine | DLSS bei RTX-Karten |
| **Frame Generation** | Fügt generierte Bilder ein. Es wirkt flüssiger, aber die Steuerung reagiert nicht schneller | An: NVIDIA bei RTX 40 und 50, AMD bei den übrigen |
| **Texturen** | Reduziert bei 6 bis 10 GB, Vollständig ab 12 GB | Je nach Karte |
| **Dem Spiel Vorrang geben** | Minimiert beim Spielen die anderen Fenster und stellt sie danach wieder her | Aus |
| **Startvideos überspringen** | Überspringt die Logos und bricht das Introvideo ab | Aus |

Die DLSS-Dateien sind nicht enthalten: Der Launcher bietet an, sie von NVIDIA herunterzuladen, wenn du deren Lizenz akzeptierst. Maus und Tasten änderst du im Spiel unter **SETTINGS > PC**.

| Taste | Im Spiel |
| :--- | :--- |
| **F10** | Blendet die Leistungsanzeige ein oder aus |
| **Umschalt + F10** | Speichert 60 Bilder, um einen Bildfehler zu melden |
| **Alt + Eingabe** | Wechselt zwischen Fenster und Vollbild |

## Bekannte Probleme

- 60 FPS sind in den aufwendigsten Gebieten nicht stabil.
- Beim ersten Betreten eines Gebiets kann es kurz ruckeln.
- Der Nebel kann im Ladebildschirm flackern und manchmal das Bild einfärben. Die Färbung verschwindet nach einem Neustart des Spiels.
- Nicht mit AMD- oder Intel-Karten getestet und auch nicht über einen ganzen Spieldurchlauf.
- Es gibt keinen Onlinemodus.

Weitere stehen in der [vollständigen Liste](docs/known-issues.md) (auf Englisch). Hast du noch eines gefunden? Lies, [wie man es meldet](docs/report-a-bug.md) (auf Englisch), und melde es in diesem Repository, nicht in dem von Regaliant.

## Dokumentation

| | |
| :--- | :--- |
| [Installieren, aktualisieren und deinstallieren](docs/install.md) (auf Englisch) | [Das Projekt kompilieren](docs/building.md) (auf Englisch) |
| [Steuerung](docs/controls.md) (auf Englisch) | [Einstellungen](docs/settings.md) (auf Englisch) |
| [Genaue Voraussetzungen](docs/requirements.md) (auf Englisch) | [So funktioniert es](docs/how-it-works.md) (auf Englisch) |

## Mitwirkende und Lizenz

Die Portierung ist das Verdienst von **SulphurS16** und allen, die zu Regaliant beigetragen haben. Alle Personen und Projekte mit ihren Lizenzen stehen in [CONTRIBUTORS.md](CONTRIBUTORS.md) (auf Englisch).

Lone Shade ist freie Software unter der [GNU GPL Version 3](LICENSE) oder später, mit einer zusätzlichen Erlaubnis für DLSS und XeSS ([Details](docs/license.md), auf Englisch).

<sub>Dieses Projekt steht in keiner Verbindung zu Sony Interactive Entertainment, Bluepoint Games oder FromSoftware und wird von ihnen nicht unterstützt. Auch mit Lone Hunter hat es nichts zu tun. Demon's Souls ist eine Marke von Sony Interactive Entertainment.</sub>
