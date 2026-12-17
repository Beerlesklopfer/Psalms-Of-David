# App Store: listing of Psalms and Psalms for iPad

The texts for App Store Connect, English (U.S.) as the primary language and German as a localisation (the order of the sections below is the
order they were written in). They serve both apps (Psalms for iPhone,
`com.the-abraham-box.psalm`, and Psalms for iPad, `com.the-abraham-box.psalm.ipad`); only the name differs. Keep this file and App Store Connect
in step. The Google Play texts are in `store-listing-play.md`.

Limits of the App Store: name 30 characters, subtitle 30, promotional text 170 (can be changed without a new version), description 4000,
keywords 100 (comma-separated, no spaces needed, words of the name and the category are counted anyway and need not be repeated).

Apple's rules for the metadata (App Review Guidelines 2.3): no other mobile platforms by name (no "Android"), no prices, no names of other apps or
brands, no keywords stuffed into name or subtitle. Desktop systems for the server (Linux, macOS, Windows) may be named. The description says
plainly that the app needs a David server, as the review notes do (guideline 2.1: the reviewers get a demo server, see `releasing.md`).

## App information (once per app)

| Field | Psalms (iPhone) | Psalms for iPad |
|---|---|---|
| Name | The Abraham Box / Psalms (Apple ID 6828732259) | The Abraham Box /Psalms (iPad) (Apple ID 6828732533) |
| Primary category | Music | Music |
| Secondary category | Books (fits the audiobooks) | Books |
| Age rating | 4+ (no objectionable content of its own; what plays comes from the family's server) | 4+ |
| Price | Free, no in-app purchases | Free |
| Availability | 174 countries or regions: all but China mainland (it needs a security assessment and an AIGC declaration in App Compliance) | same |
| Screenshots | iPhone 6.3" (1206×2622), 6 per language | iPad 13" (2064×2752), 6 per language |
| Copyright | 2026 Jörg Bernau | 2026 Jörg Bernau |
| Support URL | https://psalms.bernau.family/support.html | same |
| Marketing URL | https://psalms.bernau.family/ | same |
| Privacy policy URL | https://psalms.bernau.family/privacy.html | same |
| App privacy ("nutrition label") | Data Not Collected | Data Not Collected |

App names are unique in the App Store. "Psalms" alone was taken, so both records carry "The Abraham Box" in front; the texts below are the
same for both apps.

"Data Not Collected" holds because the app sends data only to the family's own server, which Apple does not count as collection by the developer,
and has no analytics, ads or tracking (privacy.html).

## Deutsch (de-DE, Lokalisierung)

**Untertitel** (≤ 30)

    Hörbücher & Musik der Familie

**Werbetext** (≤ 170)

    Hörbücher, Musik und Podcasts vom eigenen Familienserver: mit Profilen für jedes Familienmitglied, Altersgrenzen für Kinder und Download zum Hören ohne Netz.

**Beschreibung** (≤ 4000)

    Psalms ist die App zu David, dem Medienserver für die Familie. Hörbücher, Musik, Podcasts, Radio und E-Books liegen auf einem Rechner bei euch zu Hause, nicht in einer Cloud. Psalms spielt sie auf iPhone und iPad ab, für jedes Familienmitglied mit eigenem Profil.

    Wichtig: Psalms ist nur der Player. Die App braucht einen David-Server, den ihr selbst betreibt (freie Software für Linux, macOS und Windows, zum Herunterladen unter https://github.com/Beerlesklopfer/Psalms-Of-David/releases). Ohne Server gibt es nichts abzuspielen. Wer David betreut, gibt dir einen Code; damit verbindest du dein Gerät einmal, danach hörst du alles, was für dich freigegeben ist.

    WAS PSALMS KANN
    • Hörbücher und Musik vom eigenen Server hören, mit Bibliothek nach Autor, Sprecher, Interpret, Album und Genre
    • Hörfortschritt auf allen Geräten: auf dem iPhone aufhören, auf dem iPad oder Mac weiterhören
    • Herunterladen zum Hören ohne Netz, etwa im Auto oder im Urlaub; was du offline gehört hast, wird später abgeglichen
    • Podcasts abonnieren, Radio hören, eigene Wiedergabelisten
    • E-Books (EPUB) lesen; der Server merkt sich die Stelle für jedes Gerät
    • Wiedergabe im Hintergrund und auf dem Sperrbildschirm, Tempo ohne Tonhöhenänderung
    • Mit Siri ein Hörbuch oder Album aus Psalms starten
    • Suche, Schlagwörter und Filter, Titel ausblenden
    • Verbinden per QR-Code oder durch Einfügen der Kopplungsadresse

    FÜR FAMILIEN
    • Ein Profil pro Person, mit eigenem Hörfortschritt und eigenen Wiedergabelisten
    • Kinderprofile mit Altersgrenze: Kinder sehen nur, was für ihr Alter freigegeben ist
    • Wochenplan mit Hörzeit für Kinder, eingestellt von den Eltern auf dem Server

    DEINE DATEN BLEIBEN ZU HAUSE
    Psalms zeigt keine Werbung, sammelt keine Nutzungsdaten und enthält keine Tracking- oder Analyseprogramme. Die App spricht nur mit eurem eigenen David-Server und, wenn du es auslöst, mit den Anbietern von Podcasts und Radiosendern. Die Verbindung zum Server ist verschlüsselt.

    FREIE SOFTWARE
    Psalms und David sind freie Software unter der AGPL. Server-Pakete für Linux, macOS und Windows: https://github.com/Beerlesklopfer/Psalms-Of-David/releases
    Anleitung zur Einrichtung: https://psalms.bernau.family/

**Schlüsselwörter** (≤ 100)

    Hörbuch,Hörbücher,Musik,Podcast,Radio,Familie,Kinder,Mediaserver,offline,Hörspiel,selbst gehostet

## English (en-US, primary language)

**Subtitle** (≤ 30)

    Family audiobooks and music

**Promotional text** (≤ 170)

    Audiobooks, music and podcasts from your family's own server: a profile for everyone, age limits for children and downloads for listening without a network.

**Description** (≤ 4000)

    Psalms is the app for David, the media server for families. Audiobooks, music, podcasts, radio and e-books live on a computer in your own home, not in a cloud. Psalms plays them on iPhone and iPad, with a profile of their own for everyone in the family.

    Please note: Psalms is only the player. It needs a David server that you run yourselves (free software for Linux, macOS and Windows, to download from https://github.com/Beerlesklopfer/Psalms-Of-David/releases). Without a server there is nothing to play. Whoever looks after David gives you a code; you connect your device with it once, and then you hear everything that is shared with you.

    WHAT PSALMS DOES
    • Listen to audiobooks and music from your own server, with a library by author, narrator, artist, album and genre
    • Your progress on every device: stop on the iPhone, carry on on the iPad or Mac
    • Download to listen without a network, in the car or on holiday; what you heard offline is synchronised later
    • Subscribe to podcasts, listen to radio, make playlists
    • Read e-books (EPUB); the server remembers your place on every device
    • Playback in the background and on the lock screen, speed without a change of pitch
    • Start an audiobook or album from Psalms with Siri
    • Search, labels and filters, hide titles
    • Connect with a QR code or by pasting the pairing address

    FOR FAMILIES
    • A profile for each person, with their own progress and playlists
    • Children's profiles with an age limit: children only see what is released for their age
    • A weekly schedule with listening time for children, set by the parents on the server

    YOUR DATA STAYS AT HOME
    Psalms shows no ads, collects no usage data and contains no tracking or analytics. The app talks only to your own David server and, when you ask for it, to the providers of podcasts and radio stations. The connection to the server is encrypted.

    FREE SOFTWARE
    Psalms and David are free software under the AGPL. Server packages for Linux, macOS and Windows: https://github.com/Beerlesklopfer/Psalms-Of-David/releases
    Setup guide: https://psalms.bernau.family/

**Keywords** (≤ 100)

    audiobook,audiobooks,music,podcast,radio,family,kids,media server,offline,self-hosted,player,library

## Screenshots

| Device | Size (portrait) | Note |
|---|---|---|
| iPhone 6.3" | 1206 × 2622 | the only size App Store Connect asks for this app; scaled from the 6.9" shots (1320 × 2868) |
| iPad 13" | 2064 × 2752 | Psalms for iPad |

Six per language (German and English), from the demo server, kept in `Psalm-Store-Screenshots/` next to the project: home, album, player,
music, a podcast's episodes (LibriVox Community Podcast) and the e-book reader (Gutenberg: Grimm's "Deutsche Märchen" in German, the King
James Psalms in English). They are taken with the Linux build at the device's logical size and scale on a virtual screen.
