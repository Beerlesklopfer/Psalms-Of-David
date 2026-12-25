// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for German (`de`).
class AppLocalizationsDe extends AppLocalizations {
  AppLocalizationsDe([String locale = 'de']) : super(locale);

  @override
  String get appTitle => 'Psalms';

  @override
  String get navHome => 'Start';

  @override
  String get navSearch => 'Suche';

  @override
  String get navLibrary => 'Bibliothek';

  @override
  String get greetingMorning => 'Guten Morgen';

  @override
  String get greetingDay => 'Guten Tag';

  @override
  String get greetingEvening => 'Guten Abend';

  @override
  String get sectionContinue => 'Weiterhören';

  @override
  String get sectionYourBooks => 'Deine Hörbücher';

  @override
  String get sectionAuthors => 'Autoren';

  @override
  String get sectionChapters => 'Kapitel';

  @override
  String discLabel(int number) {
    return 'CD $number';
  }

  @override
  String discTrack(int disc, String title) {
    return 'CD $disc · $title';
  }

  @override
  String bookMeta(int discs, int tracks, String duration) {
    String _temp0 = intl.Intl.pluralLogic(
      discs,
      locale: localeName,
      other: '$discs CDs',
      one: '1 CD',
    );
    String _temp1 = intl.Intl.pluralLogic(
      tracks,
      locale: localeName,
      other: '$tracks Tracks',
      one: '1 Track',
    );
    return '$_temp0 · $_temp1 · $duration';
  }

  @override
  String durationHoursMinutes(int hours, int minutes) {
    return '$hours Std. $minutes Min.';
  }

  @override
  String durationMinutes(int minutes) {
    return '$minutes Min.';
  }

  @override
  String percentListened(int percent) {
    return '$percent % gehört';
  }

  @override
  String get actionListen => 'Anhören';

  @override
  String get actionContinue => 'Weiterhören';

  @override
  String get tooltipPlay => 'Wiedergabe';

  @override
  String get tooltipPause => 'Pause';

  @override
  String get tooltipClose => 'Schließen';

  @override
  String get tooltipClear => 'Löschen';

  @override
  String get tooltipPrevious => 'Vorheriger Track';

  @override
  String get tooltipNext => 'Nächster Track';

  @override
  String get tooltipBack10 => '10 Sekunden zurück';

  @override
  String get tooltipForward30 => '30 Sekunden vor';

  @override
  String get tooltipDownloadUnavailable =>
      'Herunterladen (noch nicht verfügbar)';

  @override
  String get nothingSelected => 'Nichts ausgewählt';

  @override
  String get searchHint => 'Titel oder Autor';

  @override
  String get nothingFound => 'Nichts gefunden';

  @override
  String get filterBooks => 'Hörbücher';

  @override
  String get filterMusic => 'Musik';

  @override
  String get noMusicYet => 'Noch keine Musik in der Bibliothek';

  @override
  String get connectTitle => 'Mit deinem Server verbinden';

  @override
  String get connectIntro =>
      'Öffne die Verwaltungsseite deines Servers, erzeuge einen Kopplungscode und füge die Adresse darunter hier ein.';

  @override
  String get pairingAddressLabel => 'Kopplungsadresse';

  @override
  String get deviceNameLabel => 'Name dieses Geräts';

  @override
  String get deviceNameGenericHint =>
      'iOS verrät der App nur das Modell. Gib diesem Gerät einen Namen, an dem du es erkennst, zum Beispiel \"Annas iPad\".';

  @override
  String get connectButton => 'Verbinden';

  @override
  String get retryButton => 'Erneut versuchen';

  @override
  String get useDemoButton => 'Mit Demodaten ausprobieren';

  @override
  String get connectErrorAddress => 'Das ist keine Kopplungsadresse.';

  @override
  String get connectErrorCode =>
      'Der Code ist ungültig, schon benutzt oder abgelaufen. Erzeuge einen neuen.';

  @override
  String get connectErrorLimit =>
      'Dieser Benutzer hat die Grenze für Geräte erreicht.';

  @override
  String get connectErrorNetwork => 'Der Server ist nicht erreichbar.';

  @override
  String get connectErrorCertificate =>
      'Der Server zeigt ein anderes Zertifikat als im Code.';

  @override
  String get connectErrorSignedOut =>
      'Der Server kennt dieses Gerät nicht mehr. Koppele es mit einem neuen Code erneut; die alte Kopplung bleibt bis dahin erhalten.';

  @override
  String get tooltipTimeBook =>
      'Zeit der ganzen CD. Tippen für die Zeit dieses Titels.';

  @override
  String get tooltipTimeTrack =>
      'Zeit dieses Titels. Tippen für die Zeit der ganzen CD.';

  @override
  String get formatNotPlayableIos =>
      'Dieses Dateiformat lässt sich auf Apple-Geräten (iPhone, iPad, Mac) noch nicht abspielen.';

  @override
  String get connectSearching => 'Suche den Server erneut ...';

  @override
  String get connectErrorOther => 'Das Verbinden ist fehlgeschlagen.';

  @override
  String openPassage(String text) {
    return 'Stelle „$text“ aufschlagen';
  }

  @override
  String get passageNotFound =>
      'Keine Aufnahme enthält diese Stelle für dich im Moment.';

  @override
  String get loadingFile => 'Lädt …';

  @override
  String get pasteButton => 'Einfügen';

  @override
  String get qrButton => 'QR-Code scannen';

  @override
  String get qrScanTitle => 'Kopplungscode scannen';

  @override
  String get qrScanHint =>
      'Halte die Kamera auf den QR-Code der Kopplungsseite deines Servers.';

  @override
  String get qrScanNotPairing => 'Das ist kein Kopplungscode.';

  @override
  String get qrScanUsePicture => 'Stattdessen ein Bild wählen';

  @override
  String get qrScanTorch => 'Taschenlampe';

  @override
  String get qrScanPermissionDenied =>
      'Die Kamera ist für Psalms nicht erlaubt. Erlaube sie in den Einstellungen, oder wähle stattdessen ein Bild des QR-Codes.';

  @override
  String get qrScanOpenSettings => 'Einstellungen öffnen';

  @override
  String get qrNotFound =>
      'In diesem Bild wurde kein QR-Code gefunden. Versuche ein schärferes oder größeres.';

  @override
  String get qrChooseTitle => 'Bild mit dem QR-Code wählen';

  @override
  String bookPlayed(String time) {
    return 'Buch: $time gehört';
  }

  @override
  String bookTotal(String time) {
    return 'von $time';
  }

  @override
  String get navSettings => 'Einstellungen';

  @override
  String get navAbout => 'Über';

  @override
  String get settingsServer => 'Server';

  @override
  String get settingsDemo =>
      'Das ist die Demo-Bibliothek. Es ist kein Server verbunden.';

  @override
  String get settingsAddress => 'Adresse';

  @override
  String get settingsDevice => 'Dieses Gerät';

  @override
  String get settingsDisconnect => 'Trennen';

  @override
  String get settingsGroupGeneral => 'Allgemein';

  @override
  String get settingsGroupOffline => 'Offline und Downloads';

  @override
  String get settingsGroupLibrary => 'Bibliothek';

  @override
  String get settingsGroupDevices => 'Weitere Geräte';

  @override
  String get settingsGroupServer => 'Server';

  @override
  String sectionHeardBy(String name) {
    return 'Zuletzt gehört von $name';
  }

  @override
  String get sectionMyMediaTime => 'Meine Medienzeit';

  @override
  String sectionMediaTimeOf(String name) {
    return 'Medienzeit von $name';
  }

  @override
  String get chartTotal => 'Gesamt';

  @override
  String get chartNothing => 'In den letzten Tagen wurde nichts gehört.';

  @override
  String chartMinutes(int n) {
    return '$n Min.';
  }

  @override
  String chartHours(int n) {
    return '$n Std.';
  }

  @override
  String get settingsShareListening => 'Zeigen, was ich höre';

  @override
  String get settingsShareListeningHint =>
      'Die Familie sieht deine zuletzt gehörten Bücher auf ihrer Startseite.';

  @override
  String get settingsShareListeningLocked =>
      'Ein Administrator hat festgelegt, dass die Familie sieht, was du hörst.';

  @override
  String get settingsShareListeningFailed =>
      'Diese Einstellung ließ sich nicht ändern.';

  @override
  String get settingsTheme => 'Farben';

  @override
  String get themeSystem => 'System';

  @override
  String get themeLight => 'Hell';

  @override
  String get themeDark => 'Dunkel';

  @override
  String get settingsDisconnectHint =>
      'Vergisst die Kopplung mit dem Server auf diesem Gerät. Zum erneuten Verbinden brauchst du einen neuen Kopplungscode.';

  @override
  String get settingsPlayback => 'Wiedergabe';

  @override
  String get settingsBuffer => 'Audiopuffer';

  @override
  String settingsBufferSeconds(int seconds) {
    return '$seconds s';
  }

  @override
  String get settingsBufferHint =>
      'Wie viel Audio bereitgehalten wird, bevor es gespielt wird. Ein größerer Puffer überbrückt ein langsames Netz oder eine langsame Platte, ein kleinerer lässt einen Titelwechsel früher hören. Gilt ab dem nächsten Titel.';

  @override
  String get settingsDevices => 'Geräte';

  @override
  String settingsDevicesCount(int used, int max) {
    return '$used von $max Geräten angebunden';
  }

  @override
  String settingsDevicesNoLimit(int used) {
    return '$used Geräte angebunden';
  }

  @override
  String get settingsConnectDevice => 'Weiteres Gerät anbinden';

  @override
  String get settingsConnectDeviceHint =>
      'Zeigt einen QR-Code, den das andere Gerät scannt. Der Code gilt einmal und nur kurze Zeit.';

  @override
  String get pairQrScan =>
      'Scanne diesen Code mit Psalms auf dem anderen Gerät.';

  @override
  String pairQrExpires(String time) {
    return 'Gültig noch $time';
  }

  @override
  String get pairQrExpired => 'Der Code ist abgelaufen.';

  @override
  String get pairQrNew => 'Neuer Code';

  @override
  String get pairQrFull =>
      'Alle Geräte sind angebunden. Entferne in der Verwaltung des Servers eines, um ein weiteres anzubinden.';

  @override
  String get pairQrError =>
      'Der Code konnte nicht erstellt werden. Versuche es erneut.';

  @override
  String get pairQrClose => 'Schließen';

  @override
  String get pairQrCopy => 'Adresse kopieren';

  @override
  String get pairQrCopied =>
      'Adresse kopiert. Füge sie im Verbindungsbildschirm des anderen Geräts ein.';

  @override
  String get streamArtist => 'Interpret';

  @override
  String get streamTrack => 'Titel';

  @override
  String get streamStation => 'Sender';

  @override
  String get streamGenre => 'Genre';

  @override
  String get streamDescription => 'Über';

  @override
  String get streamQuality => 'Qualität';

  @override
  String get streamWebsite => 'Webseite';

  @override
  String get streamWaiting => 'Warte auf die Angaben des Senders …';

  @override
  String get cancel => 'Abbrechen';

  @override
  String aboutVersion(String version) {
    return 'Version $version';
  }

  @override
  String get aboutDescription => 'Psalms, das Mediacenter deiner Familie';

  @override
  String get aboutLicense =>
      'Freie Software unter der GNU Affero General Public License, Version 3 oder neuer.';

  @override
  String get aboutLicenses => 'Open-Source-Lizenzen';

  @override
  String get tooltipSpeed => 'Geschwindigkeit';

  @override
  String get aboutLicenseTitle => 'Lizenz';

  @override
  String get aboutScripture => 'Bibelstellen';

  @override
  String get aboutFamily => 'Familie';

  @override
  String get connectNeedsDavid =>
      'Wer David betreut, gibt dir einen Code. Mit dem verbindest du dieses Gerät einmal, danach hörst du alles, was für dich freigegeben ist.';

  @override
  String get aboutDavidTitle => 'Psalms spielt die Bibliothek deiner Familie';

  @override
  String get aboutDavidText =>
      'Hörbücher, Musik, Podcasts und Radio liegen zunächst nicht in der App, sondern auf dem Computer zu Hause, auf dem David läuft. Das entlastet den Speicher deines Geräts. Möchtest du Musik mitnehmen, lädst du nur das herunter, was du gerade brauchst.\n\nWer David betreut, gibt dir einen Code. Mit dem verbindest du dieses Gerät einmal, danach hörst du alles, was für dich freigegeben ist.';

  @override
  String get aboutDavidSteps =>
      '1. Lass dir den Code zeigen („Gerät koppeln“).  2. Scanne ihn oder tippe ihn hier ein.';

  @override
  String get tooltipRefresh => 'Bibliothek aktualisieren';

  @override
  String get tooltipDownload => 'Herunterladen, um ohne Server zu hören';

  @override
  String get tooltipDownloadCancel => 'Download anhalten';

  @override
  String get tooltipDownloaded => 'Auf diesem Gerät. Tippen zum Entfernen.';

  @override
  String downloadedCount(int done, int total) {
    return '$done von $total';
  }

  @override
  String get downloadRemoveTitle => 'Download entfernen?';

  @override
  String get downloadRemoveText =>
      'Die Dateien werden von diesem Gerät gelöscht. Das Buch bleibt auf dem Server und kann wieder heruntergeladen werden.';

  @override
  String get downloadRemove => 'Entfernen';

  @override
  String get aboutStorage => 'Offline gespeichert';

  @override
  String get aboutStorageNone => 'Noch nichts';

  @override
  String aboutStorageUsed(String size, int count) {
    return '$size in $count heruntergeladenen Teilen';
  }

  @override
  String get aboutStorageRemoveTitle => 'Alle Downloads entfernen?';

  @override
  String get craTitle => 'Sicherheitsinformationen (EU Cyber Resilience Act)';

  @override
  String get craManufacturer => 'Hersteller';

  @override
  String get craVersion => 'Version und Lizenz';

  @override
  String get craContact => 'Sicherheitsprobleme melden an';

  @override
  String get craSupport => 'Sicherheitsupdates';

  @override
  String get craSupportOpen =>
      'Kommen mit neuen Versionen. Das Ende des Support-Zeitraums ist noch nicht festgelegt.';

  @override
  String craSupportUntil(String date) {
    return 'Bis $date';
  }

  @override
  String get craData => 'Daten und Netzwerk';

  @override
  String get craDataText =>
      'Psalms spricht nur mit dem David-Server, mit dem es gekoppelt ist, über eine Verbindung, die das Zertifikat des Servers prüft. Es gibt keine Analyse und keine Werbung. Die Kopplung und die heruntergeladenen Dateien bleiben auf diesem Gerät.';

  @override
  String get craComponents => 'Software-Komponenten';

  @override
  String get craComponentsText =>
      'Die Liste aller Komponenten mit ihren Lizenzen.';

  @override
  String get aboutSource => 'Quellcode';

  @override
  String get filterVideos => 'Videos';

  @override
  String get filterEbooks => 'E-Books';

  @override
  String get documentsHeader => 'Begleitmaterial';

  @override
  String get ebookNotDownloaded =>
      'Nicht heruntergeladen · offline nicht lesbar';

  @override
  String get ebookFilter => 'Titel oder Autor';

  @override
  String get ebookStale =>
      'Der Server ist gerade nicht erreichbar; das ist die zuletzt geladene Liste.';

  @override
  String get ebookNone =>
      'Noch keine E-Books. Ein Administrator legt die E-Book-Ordner im Web unter Import fest und gibt die Bücher unter Medien › E-Books frei.';

  @override
  String get ebookContinue => 'Weiterlesen';

  @override
  String get ebookAll => 'Alle E-Books';

  @override
  String ebookRead(int percent) {
    return '$percent % gelesen';
  }

  @override
  String get ebookRemove => 'Vom Gerät löschen';

  @override
  String ebookRemoveAsk(String title) {
    return '„$title“ von diesem Gerät löschen? Auf dem Server bleibt es, die Leseposition auch.';
  }

  @override
  String get ebookDownload => 'Aufs Gerät laden';

  @override
  String get ebookDownloaded =>
      'Auf dem Gerät: Es lässt sich jetzt auch offline lesen.';

  @override
  String get ebookFailed => 'Das E-Book ließ sich nicht laden.';

  @override
  String ebookChapter(int n) {
    return 'Kapitel $n';
  }

  @override
  String get ebookContents => 'Inhalt';

  @override
  String get ebookLook => 'Schrift und Farben';

  @override
  String get ebookSmaller => 'Kleiner';

  @override
  String get ebookLarger => 'Größer';

  @override
  String get ebookLight => 'Hell';

  @override
  String get ebookSepia => 'Sepia';

  @override
  String get ebookDark => 'Dunkel';

  @override
  String get ebookSerif => 'Schrift mit Serifen';

  @override
  String get ebookOpenFailed =>
      'Das E-Book lässt sich gerade nicht öffnen. Ist der Server erreichbar?';

  @override
  String get ebookEmpty => 'Dieses E-Book enthält keinen Text.';

  @override
  String get ebookPrevChapter => 'Voriges Kapitel';

  @override
  String get ebookNextChapter => 'Nächstes Kapitel';

  @override
  String get ebookTheEnd => 'Ende';

  @override
  String ebookPageOf(int page, int pages) {
    return 'Seite $page von $pages';
  }

  @override
  String get comingSoonTitle => 'Noch nicht verfügbar';

  @override
  String get comingSoonVideos =>
      'Videos sind geplant. David verwaltet sie noch nicht, deshalb gibt es hier nichts zu zeigen.';

  @override
  String get comingSoonEbooks =>
      'E-Books und PDF-Dateien sind geplant. David verwaltet sie noch nicht, deshalb gibt es hier nichts zu zeigen.';

  @override
  String get noAudiobooksYet => 'Noch keine Hörbücher in der Bibliothek';

  @override
  String readBy(String name) {
    return 'Gelesen von $name';
  }

  @override
  String get filterAll => 'Alle';

  @override
  String get sectionArtists => 'Interpreten';

  @override
  String get sectionAuthorsAndArtists => 'Autoren und Interpreten';

  @override
  String artistLabel(String name) {
    return 'Künstler: $name';
  }

  @override
  String get sectionYourMusic => 'Deine Musik';

  @override
  String get craEmail => 'Kontakt';

  @override
  String get craWebsite => 'Webseite';

  @override
  String greetingNamed(String greeting, String name) {
    return '$greeting, $name';
  }

  @override
  String get sectionRecent => 'Zuletzt gehört';

  @override
  String get genreOther => 'Sonstige';

  @override
  String get sectionAlbums => 'Alben';

  @override
  String get sectionBooks => 'Bücher';

  @override
  String get sectionNarrators => 'Sprecher';

  @override
  String get sectionAlbumsAndBooks => 'Alben und Bücher';

  @override
  String get sectionTracks => 'Titel';

  @override
  String get navPodcasts => 'Podcasts';

  @override
  String get navRadio => 'Radio';

  @override
  String get podcastAdd => 'Podcast abonnieren';

  @override
  String get podcastAddress => 'Adresse des Feeds oder der Webseite';

  @override
  String get podcastFollow => 'Abonnieren';

  @override
  String podcastFollowed(String title) {
    return '„$title“ abonniert';
  }

  @override
  String get askToRelease =>
      'Bitte darum, dass es freigegeben wird. Es wartet, bis ein Elternteil es erlaubt.';

  @override
  String get podcastInvalid =>
      'Unter dieser Adresse gibt es keinen Podcast-Feed.';

  @override
  String get notAllowed => 'Das darfst du nicht.';

  @override
  String get serverUnreachableShort => 'Der Server ist nicht erreichbar.';

  @override
  String get needsServer =>
      'Podcasts und Radio brauchen eine Verbindung zu deinem Server.';

  @override
  String get noPodcastsYet => 'Noch keine Podcasts. Mit + einen abonnieren.';

  @override
  String get waitingForRelease =>
      'Wartet auf eine Freigabe. Bitte darum, dass es freigegeben wird.';

  @override
  String get feedProblem => 'Der Feed konnte zuletzt nicht gelesen werden.';

  @override
  String get podcastUnfollowTitle => 'Diesen Podcast nicht mehr abonnieren?';

  @override
  String podcastUnfollowAsk(String title) {
    return '„$title“ verschwindet aus den Podcasts dieses Kontos, auf allen seinen Geräten. Mit der Adresse des Feeds kannst du ihn wieder abonnieren.';
  }

  @override
  String get stationRemoveTitle => 'Diesen Sender entfernen?';

  @override
  String stationRemoveAsk(String name) {
    return '„$name“ wird aus den Favoriten dieses Kontos entfernt.';
  }

  @override
  String get podcastUnfollow => 'Nicht mehr abonnieren';

  @override
  String get noEpisodesYet => 'Noch keine Folgen.';

  @override
  String episodeAt(String time) {
    return 'bei $time angehalten';
  }

  @override
  String get stationAdd => 'Sender hinzufügen';

  @override
  String get stationName => 'Name';

  @override
  String get stationAddress => 'Adresse des Streams';

  @override
  String get stationSave => 'Speichern';

  @override
  String stationAdded(String name) {
    return '„$name“ hinzugefügt';
  }

  @override
  String get stationInvalid =>
      'Ein Sender braucht einen Namen und die Adresse seines Streams (http oder https).';

  @override
  String get noStationsYet => 'Noch keine Sender. Mit + einen hinzufügen.';

  @override
  String get stationRemove => 'Aus den Favoriten entfernen';

  @override
  String get radioLive => 'Live';

  @override
  String get cdImportButton => 'CD importieren';

  @override
  String get cdImportTooltip =>
      'Die CD im Laufwerk in die Bibliothek importieren';

  @override
  String get cdIdentifying => 'Die CD wird gelesen…';

  @override
  String get cdFound =>
      'Die CD wurde online gefunden. Bitte die Angaben prüfen.';

  @override
  String get cdNotFound =>
      'Die CD wurde online nicht gefunden. Bitte die Angaben eingeben.';

  @override
  String get cdCandidate => 'Treffer';

  @override
  String get cdCandidateNear =>
      'MusicBrainz kennt keine Ausgabe mit genau dieser Disc-ID. Wähle einen Treffer nur, wenn es diese CD ist, oder trage die Angaben ein.';

  @override
  String get newsAlbum => 'Neues Album';

  @override
  String get newsAudiobook => 'Neues Hörbuch';

  @override
  String newsEpisode(String podcast) {
    return 'Neue Folge von $podcast';
  }

  @override
  String get newsStation => 'Neuer Sender';

  @override
  String newsMany(int count) {
    return '$count neue Medien auf David';
  }

  @override
  String get coverAndPhotos => 'Cover und Fotos';

  @override
  String get photoForAi => 'Foto für die KI';

  @override
  String get photoForAiHint => 'Sie liest Titel, Zeiten und EAN daraus';

  @override
  String photoAdded(int count) {
    return 'Foto hinzugefügt ($count warten auf die KI).';
  }

  @override
  String cdPhotos(int count) {
    return 'Fotos der Hülle für die KI: $count';
  }

  @override
  String get cdPhotoAdd => 'Hülle fotografieren';

  @override
  String get coverChange => 'Cover ändern';

  @override
  String get coverCamera => 'Hülle fotografieren';

  @override
  String get coverGallery => 'Bild auswählen';

  @override
  String get coverChanged => 'Das Cover ist geändert.';

  @override
  String coverFailed(String code) {
    return 'Das Cover konnte nicht geändert werden ($code).';
  }

  @override
  String get coverDenied =>
      'Die App darf die Kamera oder die Bilder nicht verwenden. Erlaube es in den Einstellungen des Geräts.';

  @override
  String get coverNoPicture => 'Das ist kein Bild.';

  @override
  String get cdBarcode => 'EAN / UPC (Rückseite der Hülle)';

  @override
  String get tooltipOpenAlbum => 'Album öffnen';

  @override
  String get cdFromCdText =>
      'Die CD nennt sich selbst (CD-Text vom Hersteller): Album, Interpret und alle Titel sind eingetragen. MusicBrainz wird nicht gefragt.';

  @override
  String get cdSearchLabel =>
      'Nicht der richtige Treffer? MusicBrainz suchen (Titel, Autor)';

  @override
  String get cdSearchGo => 'Suchen';

  @override
  String get cdSearchNothing => 'Nichts gefunden.';

  @override
  String get cdAuthor => 'Autor';

  @override
  String get cdTitle => 'Titel';

  @override
  String get cdDiscNumber => 'CD-Nummer';

  @override
  String get cdDiscsTotal => 'Anzahl CDs';

  @override
  String get cdKind => 'Art';

  @override
  String get cdKindAudiobook => 'Hörbuch';

  @override
  String get cdKindMusic => 'Musik';

  @override
  String get cdEjectAfter => 'CD danach auswerfen';

  @override
  String cdTracks(int count) {
    return '$count Titel';
  }

  @override
  String get cdSave => 'Importieren';

  @override
  String get cdClose => 'Schließen';

  @override
  String get cdStopImport => 'Import abbrechen';

  @override
  String cdReading(int track, int total) {
    return 'Titel $track von $total wird gelesen';
  }

  @override
  String get cdDone => 'Die CD ist jetzt in der Bibliothek.';

  @override
  String get cdEjected => 'Die CD wurde ausgeworfen.';

  @override
  String get cdCancelled =>
      'Der Import wurde abgebrochen. Es wurde nichts in die Bibliothek aufgenommen.';

  @override
  String get cdErrNoDisc => 'Im Laufwerk liegt keine lesbare Audio-CD.';

  @override
  String get cdErrUnsupported =>
      'Der Server verlangt ein Format oder eine Tag-Version, die diese App noch nicht erzeugen kann.';

  @override
  String get cdErrRead =>
      'Die CD konnte nicht zuverlässig gelesen werden. Sie ist vielleicht zerkratzt oder schmutzig.';

  @override
  String get cdErrDriveGone => 'Das Laufwerk des Servers antwortet nicht mehr.';

  @override
  String get cdErrEncode => 'Der Server konnte die Audiodaten nicht umwandeln.';

  @override
  String get cdErrForbidden =>
      'Dein Konto darf keine CDs in die Bibliothek aufnehmen.';

  @override
  String get cdErrDetails => 'Einzelheiten';

  @override
  String get cdErrVerify =>
      'Zwei Lesedurchgänge eines Titels ergaben nie dasselbe Ergebnis. Die CD ist vielleicht zerkratzt oder schmutzig.';

  @override
  String get cdErrCancelled =>
      'Der Import wurde abgebrochen. Es wurde nichts in die Bibliothek aufgenommen.';

  @override
  String get cdErrIo =>
      'Auf dem Server konnte eine Datei nicht geschrieben werden.';

  @override
  String get cdErrNetwork => 'Der Server antwortet nicht.';

  @override
  String get cdErrCertificate =>
      'Das Zertifikat des Servers ist nicht das, mit dem dieses Gerät gekoppelt wurde.';

  @override
  String get cdErrUnauthorized =>
      'Dieses Gerät ist am Server nicht mehr angemeldet.';

  @override
  String get cdErrInvalidToc =>
      'Der Server konnte das Inhaltsverzeichnis dieser CD nicht verwenden.';

  @override
  String get cdErrInvalidQuery =>
      'Die Suche braucht mindestens zwei Buchstaben.';

  @override
  String get cdErrNoContact =>
      'Der Administrator hat noch keine Kontaktadresse für MusicBrainz eingetragen, deshalb können CDs nicht nachgeschlagen werden. Die Angaben können von Hand eingegeben werden.';

  @override
  String get cdErrLookupFailed =>
      'Das Nachschlagen der CD im Internet hat nicht funktioniert. Die Angaben können von Hand eingegeben werden.';

  @override
  String get cdErrNotFound => 'Der Server kennt diesen Eintrag nicht.';

  @override
  String get cdErrInvalidRelease =>
      'Der Server hat die Veröffentlichung nicht akzeptiert.';

  @override
  String get cdErrTrackNumbers =>
      'Die Titelnummern sind nicht vollständig oder kommen doppelt vor.';

  @override
  String get cdErrInvalidMeta =>
      'Der Server hat Autor, Titel oder Nummern nicht akzeptiert.';

  @override
  String get cdErrDuplicateFileNames =>
      'Zwei Titel bekämen nach dem Dateischema des Servers denselben Dateinamen. Gib den Titeln verschiedene Namen oder nimm die Titelnummer ins Schema auf.';

  @override
  String get cdErrPhotoLimit => 'Von dieser CD gibt es schon 12 Fotos.';

  @override
  String get cdErrPhotoSize => 'Das Foto ist zu groß.';

  @override
  String get cdErrPhotoUnavailable =>
      'Auf diesem Gerät gibt es keine Kamera oder Bilder.';

  @override
  String get cdErrInvalidBarcode =>
      'Die EAN/UPC ist nicht gültig (Länge oder Prüfziffer): bitte die Ziffern auf der Hülle prüfen.';

  @override
  String get cdErrNoDiscogsToken =>
      'Der Server hat keinen Discogs-Schlüssel, deshalb kann Discogs nicht gefragt werden. Ein Administrator trägt ihn in den CD-Import-Einstellungen ein.';

  @override
  String get cdErrNoCover => 'Die gewählte Ausgabe hat kein Bild.';

  @override
  String get cdErrUnreadableFile =>
      'Der Server konnte eine der Dateien nicht lesen.';

  @override
  String get cdErrFormatMismatch =>
      'Eine Datei hat nicht das Format, das die Einstellungen des Servers verlangen.';

  @override
  String get cdErrBadExtension =>
      'Eine Datei hat eine Endung, die der Server nicht akzeptiert.';

  @override
  String get cdErrUnknownFile =>
      'Der Server hat eine Datei erhalten, die er nicht erwartet hat.';

  @override
  String get cdErrMissingFile =>
      'In dem, was an den Server gesendet wurde, fehlt eine Datei.';

  @override
  String get cdErrBadCover => 'Das Titelbild wurde nicht akzeptiert.';

  @override
  String get cdErrBadTags =>
      'Der Server konnte die Tags einer Datei nicht schreiben.';

  @override
  String get cdErrNoImportFolder =>
      'Der Server hat für diese Medienart keinen Importordner.';

  @override
  String get cdErrNoSpace => 'Auf dem Server ist nicht genug Platz.';

  @override
  String get cdErrDiscExists =>
      'Diese CD ist schon in der Bibliothek; der Server überschreibt sie nicht.';

  @override
  String get cdErrTooLarge => 'Der Upload ist größer, als der Server annimmt.';

  @override
  String get cdErrBadRequest => 'Der Server hat die Anfrage nicht verstanden.';

  @override
  String get cdErrInvalidJob =>
      'Der Server hat den Importauftrag nicht akzeptiert.';

  @override
  String get cdErrJobClosed => 'Der Importauftrag ist schon beendet.';

  @override
  String get cdErrImportFailed =>
      'Der Server konnte die CD nicht in die Bibliothek aufnehmen.';

  @override
  String get cdErrInterrupted =>
      'Der Import wurde unterbrochen, zum Beispiel durch einen Neustart des Servers.';

  @override
  String get cdErrStale =>
      'Der Import hat keine Nachricht mehr gesendet und wurde aufgegeben.';

  @override
  String get cdErrClient =>
      'Das Gerät, das den Import gestartet hat, hat ihn aufgegeben.';

  @override
  String cdErrUnknown(String code) {
    return 'Der CD-Import ist fehlgeschlagen ($code).';
  }

  @override
  String get sectionNew => 'Neu';

  @override
  String get badgeNew => 'Neu';

  @override
  String get tooltipPlayed => 'Gespielt';

  @override
  String playsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count-mal vollständig gehört',
      one: 'Einmal vollständig gehört',
    );
    return '$_temp0';
  }

  @override
  String lastPlayedOn(DateTime date) {
    final intl.DateFormat dateDateFormat = intl.DateFormat.yMMMd(localeName);
    final String dateString = dateDateFormat.format(date);

    return 'zuletzt gespielt am $dateString';
  }

  @override
  String get cdStarting => 'Wird gestartet…';

  @override
  String get cdEncoding => 'Die Audiodaten werden umgewandelt…';

  @override
  String get cdAddingToLibrary => 'Die CD wird in die Bibliothek aufgenommen…';

  @override
  String get cdImportingTooltip => 'CD wird importiert';

  @override
  String cdEndPresent(String album) {
    return 'Diese CD ist schon in der Bibliothek (ausgeworfen): $album';
  }

  @override
  String get cdEndPresentPlain =>
      'Diese CD ist schon in der Bibliothek (ausgeworfen).';

  @override
  String get cdEndRejected =>
      'Die CD wurde abgelehnt. Ihre Dateien wurden gelöscht.';

  @override
  String get cdEndCancelled => 'Der Import wurde abgebrochen.';

  @override
  String get cdWaitsApproval => 'Wartet auf Freigabe';

  @override
  String get cdWaitsRetry => 'Lesefehler: Die CD liegt noch im Laufwerk';

  @override
  String get cdEject => 'Auswerfen';

  @override
  String get cdEjectTooltip => 'CD auswerfen';

  @override
  String get cdNothingToEject => 'Es gibt nichts auszuwerfen.';

  @override
  String get cdErrNoDrive => 'Der Server hat kein CD-Laufwerk.';

  @override
  String get cdErrDriveDenied =>
      'Der Server darf sein CD-Laufwerk nicht benutzen. Der Administrator muss es erlauben.';

  @override
  String get cdErrTrayOpen =>
      'Das Fach des Laufwerks ist offen. Bitte zuerst von Hand schließen.';

  @override
  String get cdErrBusy => 'Das Laufwerk ist mit einer anderen CD beschäftigt.';

  @override
  String get cdErrEjectFailed => 'Das Laufwerk hat sein Fach nicht geöffnet.';

  @override
  String get cdErrInternal => 'Der Server hatte ein internes Problem.';

  @override
  String get cdErrInvalidSelection =>
      'Ein gewählter Titel ist nicht auf der CD oder doppelt gewählt.';

  @override
  String get cdSelectAll => 'Alle Titel auswählen';

  @override
  String get cdSelectNone => 'Keinen Titel auswählen';

  @override
  String get cdSelectInvert => 'Auswahl umkehren';

  @override
  String cdTrackDefault(String number) {
    return 'Titel $number';
  }

  @override
  String cdTracksSummary(int selected, int total, String duration) {
    return '$selected von $total Titeln, $duration';
  }

  @override
  String get cdErrEmptySelection => 'Es ist kein Titel gewählt.';

  @override
  String cdErrTaken(String numbers) {
    return 'Titel $numbers sind schon in der Bibliothek.';
  }

  @override
  String cdBarHead(String title, int disc) {
    return '$title, CD $disc';
  }

  @override
  String cdBarTrack(int track, int total) {
    return 'Titel $track von $total';
  }

  @override
  String get cdPhaseReading => 'Lesen';

  @override
  String get cdPhaseChecking => 'Prüfen';

  @override
  String get cdPhaseEncoding => 'Kodieren';

  @override
  String get cdPhasePlacing => 'Einsortieren';

  @override
  String get cdPhaseImporting => 'Importieren';

  @override
  String get cdPhaseWorking => 'In Arbeit';

  @override
  String cdBarDone(int count) {
    return 'Fertig: $count Titel';
  }

  @override
  String get cdBarDoneNoCount => 'Fertig';

  @override
  String cdBarImporting(String line) {
    return 'Import von: $line';
  }

  @override
  String get cdErrDiscPresent => 'Diese CD ist schon in der Bibliothek.';

  @override
  String get cdErrNotPresent =>
      'Diese CD ist nicht in der Bibliothek, also gibt es nichts zu reparieren.';

  @override
  String get cdErrNothingToHeal =>
      'Die CD ist vollständig in der Bibliothek; es gibt nichts zu reparieren.';

  @override
  String get cdErrUnreadableTrack =>
      'Einzelne Titel konnten von der CD nicht gelesen werden (sie ist vielleicht zerkratzt).';

  @override
  String get cdStateUnverified => 'Übernommen, nicht bestätigt';

  @override
  String get cdErrUnverifiedTrack =>
      'Ein Titel wurde nicht zweimal gleich gelesen und mit der ersten Lesung übernommen (nicht bestätigt).';

  @override
  String get cdErrResumeMismatch =>
      'Die Einstellungen oder die Titelauswahl haben sich geändert, deshalb wird die CD von vorn gelesen.';

  @override
  String get cdErrHealNeeded =>
      'Die CD ist in der Bibliothek, aber es fehlen Titel oder sie sind defekt. Im Import-Dialog lässt sie sich reparieren.';

  @override
  String get cdErrResumePending =>
      'Ein unterbrochenes Lesen dieser CD wartet. Im Import-Dialog lässt es sich fortsetzen.';

  @override
  String get cdErrAmbiguousMatch =>
      'Mehrere Veröffentlichungen passen zu dieser CD. Bitte eine auswählen.';

  @override
  String get cdErrNoMatch => 'Die Online-Datenbank kennt diese CD nicht.';

  @override
  String get cdErrNoTarget =>
      'Der Server hat keinen Importordner, in den er schreiben darf.';

  @override
  String get cdErrUdevOff =>
      'Der automatische Import braucht die Erkennung der Laufwerke über Systemereignisse (eingeschaltet).';

  @override
  String get cdErrNotAudio => 'Das ist keine Audio-CD.';

  @override
  String get cdErrStartFailed => 'Der Import konnte nicht gestartet werden.';

  @override
  String get cdErrLocked =>
      'Die CD wurde hinzugefügt, aber der Import der Bibliothek ist gesperrt. Sie erscheint, wenn die Sperre aufgehoben ist.';

  @override
  String get cdContinue => 'Fortsetzen';

  @override
  String cdResumeNote(int done, int total, String when) {
    return 'Diese CD wurde schon bis Titel $done von $total gelesen (unterbrochen $when).';
  }

  @override
  String get cdRereadFromStart => 'Von vorn noch einmal lesen';

  @override
  String get cdResumeLost =>
      'Ein früheres Lesen dieser CD lässt sich nicht fortsetzen, weil sich die Einstellungen geändert haben. Die CD wird neu gelesen.';

  @override
  String get cdResumed => 'Ein früheres Lesen wird fortgesetzt.';

  @override
  String get cdImportAnyway => 'Trotzdem importieren';

  @override
  String get cdHeal => 'Prüfen und reparieren';

  @override
  String get cdForceTitle => 'CD erneut importieren?';

  @override
  String get cdForceBody =>
      'Diese CD ist schon in der Bibliothek. So kommt sie ein zweites Mal als neue Kopie hinzu. Das nur tun, wenn wirklich zwei Kopien gewollt sind.';

  @override
  String get cdForceConfirm => 'Als neue Kopie importieren';

  @override
  String get cdPresentTitle => 'Diese CD ist schon in der Bibliothek';

  @override
  String cdPresentBookDisc(String book, int disc) {
    return '$book, CD $disc';
  }

  @override
  String cdPresentBookAuthorDisc(String book, String author, int disc) {
    return '$book von $author, CD $disc';
  }

  @override
  String cdPresentComplete(int inLibrary, int onDisc) {
    return 'Die CD ist vollständig in der Bibliothek ($inLibrary von $onDisc Titeln).';
  }

  @override
  String cdPresentCount(int inLibrary, int onDisc) {
    return '$inLibrary von $onDisc Titeln sind in der Bibliothek.';
  }

  @override
  String get cdMissing => 'Fehlt';

  @override
  String get cdDamaged => 'Defekt';

  @override
  String get cdDamagedEmpty => 'die Datei ist leer';

  @override
  String get cdDamagedUnreadable => 'die Datei lässt sich nicht lesen';

  @override
  String cdDamagedLength(String have, String want) {
    return 'die Datei ist $have lang, die CD hat $want';
  }

  @override
  String get cdDamagedOther => 'die Datei passt nicht zur CD';

  @override
  String get cdHealHint =>
      'Von der CD werden nur die fehlenden und defekten Titel gelesen. Eine defekte Datei bleibt im Quarantäne-Ordner erhalten.';

  @override
  String get cdStateWaiting => 'Wartet';

  @override
  String get cdStateRead => 'Gelesen, wartet auf die Prüfung';

  @override
  String cdSpeed(String x) {
    return 'Laufwerk liest mit ${x}x';
  }

  @override
  String get cdStateRereading => 'Liest erneut';

  @override
  String cdStateRereadingPercent(int percent) {
    return 'Liest erneut $percent %';
  }

  @override
  String get cdStateReading => 'Wird gelesen';

  @override
  String cdStateReadingPercent(int percent) {
    return 'Wird gelesen $percent %';
  }

  @override
  String get cdStateVerifying => 'Wird geprüft';

  @override
  String get cdStateEncoding => 'Wird kodiert';

  @override
  String get cdStateDone => 'Fertig';

  @override
  String get cdStateFailed => 'Fehler';

  @override
  String cdBuffer(int seconds, int max) {
    return 'Puffer $seconds s von $max s';
  }

  @override
  String get filterPlaylists => 'Playlists';

  @override
  String get playlistNew => 'Neue Playlist';

  @override
  String get playlistNewItem => 'Neue Playlist …';

  @override
  String get playlistName => 'Name';

  @override
  String get playlistSave => 'Speichern';

  @override
  String get playlistsEmpty => 'Noch keine Playlists. Mit + eine anlegen.';

  @override
  String playlistMeta(int count, String duration) {
    return '$count Titel · $duration';
  }

  @override
  String get playlistAddTo => 'Zur Playlist hinzufügen';

  @override
  String playlistAddedTo(String name) {
    return 'Zu „$name“ hinzugefügt.';
  }

  @override
  String get playlistChoose => 'Zu welcher Playlist hinzufügen?';

  @override
  String get playlistPlay => 'Abspielen';

  @override
  String get playlistRename => 'Umbenennen';

  @override
  String get playlistRenameTitle => 'Playlist umbenennen';

  @override
  String get playlistDelete => 'Playlist löschen';

  @override
  String get playlistDeleteTitle => 'Diese Playlist löschen?';

  @override
  String playlistDeleteText(String name) {
    return '„$name“ wird aus deinem Profil gelöscht. Die Titel bleiben in der Bibliothek.';
  }

  @override
  String get playlistRemoveEntry => 'Aus der Playlist entfernen';

  @override
  String get playlistUnavailable => 'Nicht verfügbar';

  @override
  String get playlistEmpty =>
      'Diese Playlist ist leer. „Zur Playlist hinzufügen“ gibt es bei einem Titel und bei einem Buch.';

  @override
  String get playlistDownload => 'Playlist herunterladen';

  @override
  String get plErrNameTaken => 'Du hast schon eine Playlist mit diesem Namen.';

  @override
  String get plErrInvalidName =>
      'Der Name darf nicht leer sein und höchstens 100 Zeichen haben.';

  @override
  String get plErrUnknownPart =>
      'Ein Titel ist nicht mehr da, oder du darfst ihn nicht verwenden.';

  @override
  String get plErrUnknownBook =>
      'Das Buch ist nicht mehr da, oder du darfst es nicht verwenden.';

  @override
  String get plErrInvalidOrder =>
      'Die Reihenfolge war nicht verwendbar. Die Liste steht so, wie sie auf dem Server ist.';

  @override
  String get plErrInvalidPosition =>
      'Diesen Platz in der Playlist gibt es nicht.';

  @override
  String get plErrInvalidRequest => 'Die Anfrage war nicht gültig.';

  @override
  String get plErrPlaylistFull =>
      'Die Playlist ist voll (höchstens 5000 Titel).';

  @override
  String get plErrTooManyPlaylists =>
      'Du hast die höchste Zahl an Playlists (100).';

  @override
  String get plErrNotFound => 'Die Playlist gibt es nicht mehr.';

  @override
  String get plErrNetwork => 'Der Server antwortet nicht.';

  @override
  String plErrUnknown(String code) {
    return 'Die Playlist konnte nicht geändert werden ($code).';
  }

  @override
  String get hideMenuTooltip => 'Aus- oder einblenden';

  @override
  String get hideBook => 'Dieses Buch ausblenden';

  @override
  String get showBook => 'Dieses Buch wieder einblenden';

  @override
  String hideAuthorAudiobooks(String name) {
    return 'Alle Hörbücher von $name ausblenden';
  }

  @override
  String showAuthorAudiobooks(String name) {
    return 'Die Hörbücher von $name wieder einblenden';
  }

  @override
  String hideAuthorMusic(String name) {
    return 'Alle Musik von $name ausblenden';
  }

  @override
  String showAuthorMusic(String name) {
    return 'Die Musik von $name wieder einblenden';
  }

  @override
  String hideAuthorAll(String name) {
    return 'Alles von $name ausblenden';
  }

  @override
  String showAuthorAll(String name) {
    return 'Alles von $name wieder einblenden';
  }

  @override
  String get hiddenMark => 'Ausgeblendet';

  @override
  String get hidingFailed => 'Die Änderung konnte nicht gespeichert werden.';

  @override
  String get settingsMyLibrary => 'Meine Bibliothek';

  @override
  String get settingsShowHidden => 'Ausgeblendetes anzeigen';

  @override
  String get settingsShowHiddenHint =>
      'Was du ausblendest, verschwindet aus deinen Listen, nur aus deinen. Mit diesem Schalter wird es wieder aufgeführt, abgedunkelt, damit du es wieder einblenden kannst.';

  @override
  String get settingsHiddenTitle => 'Ausgeblendet';

  @override
  String get settingsHiddenNone =>
      'Du hast nichts ausgeblendet. Halte ein Buch gedrückt oder öffne es und nimm das Menü oben.';

  @override
  String settingsHiddenAuthorAudiobooks(String name) {
    return 'Hörbücher von $name';
  }

  @override
  String settingsHiddenAuthorMusic(String name) {
    return 'Musik von $name';
  }

  @override
  String settingsHiddenAuthorAll(String name) {
    return 'Alles von $name';
  }

  @override
  String get settingsShowAgain => 'Wieder einblenden';

  @override
  String musicOf(String name) {
    return 'Musik von $name';
  }

  @override
  String get musicOfNobody => 'Weitere Musik';

  @override
  String releasedLabel(int year) {
    return 'Erschienen: $year';
  }

  @override
  String ownerLabel(String name) {
    return 'Besitzer: $name';
  }

  @override
  String audiobooksOf(String name) {
    return 'Hörbücher von $name';
  }

  @override
  String get audiobooksOfNobody => 'Weitere Hörbücher';

  @override
  String get groupExpand => 'Aufklappen';

  @override
  String get groupCollapse => 'Zuklappen';

  @override
  String get settingsWebsite => 'Website des Servers';

  @override
  String get settingsWebsiteHint =>
      'Öffnet die Startseite des Servers im Browser, mit dem Weg zur Verwaltung.';

  @override
  String get settingsWebsiteFailed =>
      'Der Browser konnte nicht geöffnet werden.';

  @override
  String get shareTooltip => 'Teilen';

  @override
  String shareText(String title, String author) {
    return '$title von $author';
  }

  @override
  String get labelsTitle => 'Schlagwörter';

  @override
  String get labelsEdit => 'Schlagwörter bearbeiten';

  @override
  String get labelsNone => 'Noch keine Schlagwörter.';

  @override
  String get trackLabelsEdit => 'Schlagwörter dieses Titels';

  @override
  String get labelsAdd => 'Hinzufügen';

  @override
  String get labelsNew => 'Neues Schlagwort';

  @override
  String get labelsSave => 'Speichern';

  @override
  String get labelsFailed =>
      'Die Schlagwörter konnten nicht gespeichert werden.';

  @override
  String get labelsBad =>
      'Das ist kein brauchbares Schlagwort: 1 bis 40 Zeichen, kein Komma, Semikolon oder senkrechter Strich.';

  @override
  String get labelsFilterClear => 'Alle Schlagwörter';

  @override
  String get labelsRename => 'Schlagwort umbenennen';

  @override
  String get labelsDelete => 'Schlagwort löschen';

  @override
  String get labelsNoneInLibrary =>
      'In der Bibliothek gibt es noch keine Schlagwörter. Der Besitzer eines Buchs setzt sie auf dessen Seite.';

  @override
  String labelsDeleteConfirm(String name, int count) {
    return '\"$name\" bei $count Büchern entfernen?';
  }

  @override
  String get offlineBannerManual =>
      'Offline-Modus · nur heruntergeladene Titel';

  @override
  String get offlineBannerUnreachable =>
      'Server nicht erreichbar · nur heruntergeladene Titel';

  @override
  String get offlineBannerAllManual =>
      'Offline-Modus · alle Titel, nur heruntergeladene spielen';

  @override
  String get offlineBannerAllUnreachable =>
      'Server nicht erreichbar · alle Titel, nur heruntergeladene spielen';

  @override
  String get offlineShowAll => 'Alle zeigen';

  @override
  String get offlineShowDownloaded => 'Nur heruntergeladene';

  @override
  String get offlineNotDownloaded =>
      'Nicht heruntergeladen · offline nicht abspielbar';

  @override
  String offlinePending(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count Änderungen warten auf den Server',
      one: '1 Änderung wartet auf den Server',
    );
    return '$_temp0';
  }

  @override
  String get offlineRetry => 'Erneut versuchen';

  @override
  String get offlineStay => 'Offline bleiben';

  @override
  String get offlineProbeTitle => 'Nach dem Server suchen';

  @override
  String get offlineProbeHint =>
      'Solange du offline bleibst, sucht die App in diesem Abstand (nicht über Mobilfunk) nach dem Server und geht von selbst online, wenn er antwortet.';

  @override
  String periodSeconds(int count) {
    return '$count s';
  }

  @override
  String periodMinutes(int count) {
    return '$count Min.';
  }

  @override
  String get offlineNeedsNetwork =>
      'Diese Seite braucht den Server. Sie ist wieder da, sobald du online bist.';

  @override
  String get offlineSettingTitle => 'Offline-Modus';

  @override
  String get offlineSettingHint =>
      'Zeigt nur die auf diesem Gerät heruntergeladenen Titel und fragt den Server nicht. Was du in der Zwischenzeit änderst (Schlagwörter, versteckte Alben, wo du aufgehört hast zu hören), wartet und wird beim Ausschalten gesendet.';

  @override
  String get offlineSyncNow => 'Änderungen jetzt senden';

  @override
  String get offlineSyncing => 'Änderungen werden gesendet …';

  @override
  String get offlineNothingWaits => 'Es warten keine Änderungen.';

  @override
  String get offlineRejectedTitle => 'Vom Server nicht übernommen';

  @override
  String offlineRejectedLabels(String title, String reason) {
    return 'Schlagwörter von „$title“ ($reason)';
  }

  @override
  String offlineRejectedHide(String title, String reason) {
    return 'Verstecken von „$title“ ($reason)';
  }

  @override
  String get offlineReasonForbidden => 'nicht erlaubt';

  @override
  String get offlineReasonGone => 'nicht mehr vorhanden';

  @override
  String get offlineReasonOther => 'abgelehnt';

  @override
  String get offlineDismiss => 'OK';

  @override
  String get profileTitle => 'Mein Profil';

  @override
  String get profileSettingsHint => 'Name, Bild, Sprache und PIN';

  @override
  String get profilePicture => 'Bild';

  @override
  String get profileTakePhoto => 'Foto aufnehmen';

  @override
  String get profileChoosePhoto => 'Bild auswählen';

  @override
  String get profileRemovePhotoTitle => 'Das Bild entfernen?';

  @override
  String get profileRemovePhotoAsk =>
      'Dein Bild wird auf dem Server und auf allen deinen Geräten gelöscht.';

  @override
  String get profileRemovePhoto => 'Bild entfernen';

  @override
  String get profileNickname => 'Spitzname';

  @override
  String get profileFirstName => 'Vorname';

  @override
  String get profileLastName => 'Nachname';

  @override
  String get profileLanguage => 'Sprache';

  @override
  String get profileLanguageAuto => 'Wie das Gerät';

  @override
  String get profileRole => 'Rolle';

  @override
  String get roleAdmin => 'Administrator';

  @override
  String get roleMember => 'Mitglied';

  @override
  String get roleChild => 'Kind';

  @override
  String get roleGuest => 'Gast';

  @override
  String get profileDevices => 'Meine Geräte';

  @override
  String get profileDeviceThis => 'dieses Gerät';

  @override
  String get profileNeverSeen => 'nie gesehen';

  @override
  String get profileSave => 'Speichern';

  @override
  String get profileSaved => 'Gespeichert.';

  @override
  String get profilePinTitle => 'PIN oder Passwort ändern';

  @override
  String get profilePinCurrent => 'Aktuelle PIN oder Passwort';

  @override
  String get profilePinForgotHint =>
      'Passwort vergessen? Im Browser auf der Anmeldeseite des Servers zurücksetzen.';

  @override
  String get profilePinNew => 'Neue PIN oder neues Passwort';

  @override
  String get profilePinRepeat => 'Neue wiederholen';

  @override
  String get profilePinChanged => 'Die PIN wurde geändert.';

  @override
  String get profileErrOffline =>
      'Dafür braucht es den Server. Versuche es erneut, wenn du verbunden bist.';

  @override
  String get profileErrExists => 'Dieser Spitzname ist vergeben.';

  @override
  String get profileErrName => 'Dieser Name geht nicht.';

  @override
  String get profileErrPinWrong => 'Die aktuelle PIN stimmt nicht.';

  @override
  String get profileErrPinInvalid =>
      'Die neue PIN oder das neue Passwort geht nicht.';

  @override
  String get profileErrPinMismatch =>
      'Die beiden neuen Eingaben unterscheiden sich.';

  @override
  String get profileErrLocked =>
      'Zu viele falsche Versuche. Versuche es später erneut.';

  @override
  String profilePinWait(String time) {
    return 'Die PIN lässt sich wieder ändern in $time';
  }

  @override
  String get profileErrAvatarType => 'Diese Datei ist kein Bild.';

  @override
  String get profileErrAvatarSize => 'Das Bild ist zu groß.';

  @override
  String get profileErrCameraDenied =>
      'Die Kamera oder die Fotos dürfen nicht benutzt werden. Erlaube es in den Einstellungen des Systems.';

  @override
  String get profileErrCameraNone => 'Hier gibt es keine Kamera.';

  @override
  String get profileErrGeneric => 'Das hat nicht geklappt.';

  @override
  String get profileAvatarTooltip => 'Dein Profil öffnen';

  @override
  String profileLastSeen(String date) {
    return 'zuletzt gesehen $date';
  }

  @override
  String profileDeviceCount(int used, int max) {
    return 'Geräte: $used von $max';
  }

  @override
  String profileDeviceCountFree(int used) {
    return 'Geräte: $used';
  }

  @override
  String get episodeDownload => 'Folge herunterladen';

  @override
  String get episodeDownloadCancel => 'Download abbrechen';

  @override
  String get episodeDownloaded => 'Auf diesem Gerät';

  @override
  String get episodeRemoveTitle => 'Download entfernen?';

  @override
  String get episodeRemoveText =>
      'Die Folge wird von diesem Gerät gelöscht. Sie bleibt im Podcast und lässt sich erneut herunterladen.';

  @override
  String episodeProgress(String done, String total) {
    return '$done von $total';
  }

  @override
  String get episodeErrorScheme =>
      'Diese Folge hat keine http- oder https-Adresse und lässt sich nicht herunterladen.';

  @override
  String get episodeErrorHttp => 'Der Anbieter hat den Download verweigert.';

  @override
  String episodeErrorTooLarge(String limit) {
    return 'Die Folge ist größer als die Grenze von $limit in den Einstellungen.';
  }

  @override
  String get episodeErrorNetwork =>
      'Der Download ist fehlgeschlagen: der Anbieter ist nicht erreichbar.';

  @override
  String get episodeErrorIo =>
      'Die Datei konnte nicht auf diesem Gerät gespeichert werden.';

  @override
  String podcastDownloadNewest(int count) {
    return 'Die neuesten $count ungehörten Folgen herunterladen';
  }

  @override
  String get podcastDownloadNewestNone =>
      'Es gibt nichts Neues zum Herunterladen.';

  @override
  String get podcastDownloadsTitle => 'Podcast-Downloads';

  @override
  String podcastDownloadsUsed(String size, int count) {
    return '$size in $count Folgen';
  }

  @override
  String get podcastDownloadsNone => 'Keine Podcast-Folgen auf diesem Gerät.';

  @override
  String get podcastDownloadsDeleteAll => 'Alle löschen';

  @override
  String get podcastDownloadsDeleteAllTitle =>
      'Alle Podcast-Downloads löschen?';

  @override
  String get podcastDownloadsDeleteAllText =>
      'Alle heruntergeladenen Folgen werden von diesem Gerät gelöscht. Die Podcasts behalten sie.';

  @override
  String get podcastDeleteAfter => 'Folgen nach dem Hören löschen';

  @override
  String get podcastDeleteAfterHint =>
      'Eine gehörte Folge wird von diesem Gerät gelöscht, ebenso eine, die der Podcast nicht mehr listet. Aus: nichts wird gelöscht, wenn du es nicht selbst tust.';

  @override
  String get podcastMaxSize => 'Größter Download';

  @override
  String get podcastDownloadAll => 'Gesamte Sammlung laden';

  @override
  String get podcastDownloadAllTitle => 'Die gesamte Sammlung laden?';

  @override
  String podcastDownloadAllText(int count, String size) {
    return '$count Folgen, etwa $size. Sie werden nacheinander geladen und belegen so viel Platz auf diesem Gerät. Du kannst jederzeit abbrechen.';
  }

  @override
  String podcastDownloadAllLimited(
    int count,
    String size,
    String limit,
    int fitCount,
    String fitSize,
  ) {
    return 'Die Sammlung hat $count Folgen, etwa $size. Das ist mehr als deine Grenze von $limit, deshalb werden nur die neuesten $fitCount (etwa $fitSize) geladen. Die Grenze kannst du unter Einstellungen > Podcast-Downloads erhöhen.';
  }

  @override
  String podcastDownloadAllBlocked(String limit) {
    return 'Schon die neueste Folge ist größer als deine Grenze von $limit. Die Grenze kannst du unter Einstellungen > Podcast-Downloads erhöhen.';
  }

  @override
  String get podcastDownloadAllStart => 'Laden';

  @override
  String podcastDownloadAllRunning(int done, int total) {
    return 'Lade $done von $total ...';
  }

  @override
  String get podcastDownloadAllStop => 'Stopp';

  @override
  String podcastDownloadAllDone(int count) {
    return '$count Folgen geladen.';
  }

  @override
  String get podcastBulkLimit => 'Größter Sammel-Download';

  @override
  String get podcastBulkLimitHint =>
      'Das Meiste, was „Gesamte Sammlung laden“ auf einmal lädt.';

  @override
  String get podcastBulkWifiOnly => 'Sammel-Downloads nur im WLAN';

  @override
  String get podcastBulkWifiOnlyHint =>
      '„Gesamte Sammlung laden“ lädt nicht über Mobilfunk. Kabel oder WLAN sind in Ordnung.';

  @override
  String get podcastDownloadAllMobile =>
      'Du bist im Mobilfunk. Die gesamte Sammlung wird nur im WLAN geladen (das kannst du unter Einstellungen > Podcast-Downloads ändern).';

  @override
  String podcastDownloadAllSpace(
    String free,
    int count,
    String size,
    int fitCount,
    String fitSize,
  ) {
    return 'Auf diesem Gerät sind nur $free frei, und 1 GB soll frei bleiben. Von den $count Folgen (etwa $size) werden die neuesten $fitCount (etwa $fitSize) geladen.';
  }

  @override
  String podcastDownloadAllNoSpace(String free) {
    return 'Auf diesem Gerät ist nicht genug Platz: nur $free sind frei, und 1 GB soll frei bleiben. Schaffe Platz und versuche es noch einmal.';
  }

  @override
  String podcastMegabytes(int mb) {
    return '$mb MB';
  }

  @override
  String get offlinePodcastsNone =>
      'Auf diesem Gerät sind noch keine Folgen. Lade Folgen herunter, solange du online bist, um sie hier zu hören.';

  @override
  String get barcodeCheckTooltip => 'Barcode prüfen';

  @override
  String get barcodeTitle => 'Barcode prüfen';

  @override
  String get barcodeFieldLabel => 'Barcode';

  @override
  String get barcodeCheck => 'Prüfen';

  @override
  String get barcodeInLibrary => 'In der Bibliothek:';

  @override
  String barcodeNotInLibrary(String code) {
    return 'Nicht in der Bibliothek: $code';
  }

  @override
  String get barcodeInvalid =>
      'Das ist kein gültiger Barcode. Prüfe die Ziffern.';

  @override
  String get barcodeOfflineNotFound =>
      'Die Bibliothek auf diesem Gerät hat es nicht. Der Server wurde nicht gefragt, weil du offline bist.';

  @override
  String get barcodeLookupFailed =>
      'Der Server konnte nicht gefragt werden. Versuche es später noch einmal.';

  @override
  String get barcodeScanHint => 'Halte den Barcode der CD vor die Kamera';

  @override
  String get barcodeTypeHint => 'Oder tippe die Ziffern unter dem Barcode ein:';

  @override
  String get inboxTitle => 'CD-Eingang';

  @override
  String get inboxNotificationTitle => 'CDs';

  @override
  String inboxCardWaiting(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count CDs warten auf Freigabe',
      one: '1 CD wartet auf Freigabe',
    );
    return '$_temp0';
  }

  @override
  String inboxCardUnread(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ungelesen',
      one: '1 ungelesen',
    );
    return '$_temp0';
  }

  @override
  String get inboxOpen => 'Eingang öffnen';

  @override
  String get inboxEmpty => 'Keine Meldungen zu deinen CDs.';

  @override
  String get inboxMarkAllRead => 'Alle als gelesen markieren';

  @override
  String get inboxImport => 'Übernehmen';

  @override
  String get inboxReject => 'Ablehnen';

  @override
  String get cdGiveUp => 'Aufgeben';

  @override
  String get cdGiveUpTitle => 'Diese CD aufgeben?';

  @override
  String get cdGiveUpText =>
      'Der Import endet. Was gelesen wurde, bleibt noch eine Weile erhalten, so geht ein neuer Versuch später schneller.';

  @override
  String cdSpeakAwaiting(String title) {
    return 'Die CD $title ist fertig und wartet auf deine Freigabe.';
  }

  @override
  String get cdSpeakAwaitingNoTitle =>
      'Eine CD ist fertig und wartet auf deine Freigabe.';

  @override
  String cdSpeakImported(String title) {
    return 'Die CD $title wurde importiert.';
  }

  @override
  String get cdSpeakImportedNoTitle => 'Eine CD wurde importiert.';

  @override
  String cdSpeakReadError(String title) {
    return 'Die CD $title hat einen Lesefehler.';
  }

  @override
  String get cdSpeakReadErrorNoTitle => 'Eine CD hat einen Lesefehler.';

  @override
  String cdSpeakPresent(String title) {
    return 'Die CD $title ist schon in der Bibliothek.';
  }

  @override
  String get cdSpeakPresentNoTitle => 'Eine CD ist schon in der Bibliothek.';

  @override
  String get cdAnnounceTest => 'So klingen die Ansagen zu CDs.';

  @override
  String get cdAnnounceTitle => 'Ansagen zu CDs';

  @override
  String get cdAnnounceHint =>
      'Während Musik läuft, sagt eine Stimme, wenn eine CD fertig ist oder dich braucht.';

  @override
  String get cdAnnounceTestButton => 'Test';

  @override
  String get cdAnnounceNoSpdSay =>
      'Keine Stimme: Das Programm spd-say (speech-dispatcher) fehlt.';

  @override
  String get cdAnnounceNoVoice =>
      'Dieses Gerät hat noch keine Stimme für Ansagen.';

  @override
  String get inboxRetry => 'Erneut versuchen';

  @override
  String get inboxOpenAlbum => 'Album öffnen';

  @override
  String get inboxRejectTitle => 'Diese CD ablehnen?';

  @override
  String get inboxRejectText => 'Ihre Dateien werden gelöscht.';

  @override
  String get inboxWaitsForApproval => 'Wartet auf Freigabe';

  @override
  String get inboxWorking => 'Einen Moment…';

  @override
  String inboxResolvedApproved(String by) {
    return 'Übernommen von $by';
  }

  @override
  String inboxResolvedRejected(String by) {
    return 'Abgelehnt von $by';
  }

  @override
  String get inboxResolvedApprovedYou => 'Übernommen';

  @override
  String get inboxResolvedRejectedYou => 'Abgelehnt';

  @override
  String get inboxResolvedExpired => 'Abgelaufen';

  @override
  String inboxAlreadyDecided(String by) {
    return 'Schon entschieden von $by';
  }

  @override
  String get inboxNeedsServer =>
      'Der CD-Eingang braucht den Server. Er ist wieder da, sobald du online bist.';

  @override
  String get inboxLoadFailed => 'Der CD-Eingang konnte nicht geladen werden.';

  @override
  String get inboxErrNetwork => 'Der Server ist nicht erreichbar.';

  @override
  String get inboxErrForbidden => 'Du darfst CDs nicht freigeben.';

  @override
  String get inboxErrBusy => 'Das Laufwerk ist beschäftigt.';

  @override
  String get inboxErrNoDisc => 'Im Laufwerk liegt keine CD.';

  @override
  String get inboxErrDrive => 'Das Laufwerk kann jetzt nicht benutzt werden.';

  @override
  String get inboxErrGeneric => 'Das hat nicht geklappt.';

  @override
  String get inboxUnknown =>
      'Eine Nachricht vom Server, die diese Version der App noch nicht kennt.';

  @override
  String get inboxThisCd => 'eine CD';

  @override
  String inboxDiscOf(int disc, int total) {
    return 'CD $disc von $total';
  }

  @override
  String inboxDiscNumber(int disc) {
    return 'CD $disc';
  }

  @override
  String inboxCdAwaitingApproval(String by, String album) {
    return 'Neue CD von $by: $album. Übernehmen?';
  }

  @override
  String inboxCdAwaitingApprovalAuto(String album) {
    return 'Neue CD am Server eingelegt: $album. Übernehmen?';
  }

  @override
  String inboxCdWaiting(String album) {
    return '$album wartet auf Freigabe.';
  }

  @override
  String inboxCdImported(String album, int tracks) {
    String _temp0 = intl.Intl.pluralLogic(
      tracks,
      locale: localeName,
      other: '$tracks Titel',
      one: '1 Titel',
    );
    return '$album ist in der Mediathek ($_temp0).';
  }

  @override
  String inboxCdImportedNoCount(String album) {
    return '$album ist in der Mediathek.';
  }

  @override
  String inboxCdPresent(String album) {
    return '$album ist schon in der Mediathek. Die CD wurde nicht gelesen.';
  }

  @override
  String inboxCdDecidedApproved(String by, String album) {
    return '$by hat die CD $album übernommen.';
  }

  @override
  String inboxCdDecidedRejected(String by, String album) {
    return '$by hat die CD $album abgelehnt.';
  }

  @override
  String inboxCdExpired(String album) {
    return 'Über die CD $album wurde nicht rechtzeitig entschieden. Ihre Dateien wurden gelöscht.';
  }

  @override
  String inboxCdReadError(String album, String tracks) {
    return '$album: Titel $tracks konnte nicht gelesen werden.';
  }

  @override
  String inboxCdReadErrorNoTracks(String album) {
    return '$album: Einige Titel konnten nicht gelesen werden.';
  }

  @override
  String get inboxCdNoMatch =>
      'Die CD im Laufwerk ist MusicBrainz nicht bekannt. Wähle sie im Web-Panel aus.';

  @override
  String inboxCdAmbiguous(int candidates) {
    String _temp0 = intl.Intl.pluralLogic(
      candidates,
      locale: localeName,
      other: '$candidates Veröffentlichungen',
      one: '1 Veröffentlichung',
    );
    return 'Die CD passt zu $_temp0. Wähle im Web-Panel die richtige aus.';
  }

  @override
  String get inboxCdAmbiguousNoCount =>
      'Die CD passt zu mehreren Veröffentlichungen. Wähle im Web-Panel die richtige aus.';

  @override
  String inboxCdHealNeeded(String album) {
    return '$album ist nur teilweise in der Mediathek. Sie muss repariert werden, bevor die CD gelesen wird.';
  }

  @override
  String inboxCdNoSpace(String album) {
    return 'Für $album ist nicht genug Platz frei.';
  }

  @override
  String inboxCdNoTarget(String album) {
    return '$album wurde nicht gelesen: Es ist kein Ordner für importierte CDs eingerichtet.';
  }

  @override
  String get inboxAlbumNotFound =>
      'Das Album ist auf diesem Gerät noch nicht in der Mediathek. Aktualisiere die Mediathek.';

  @override
  String get cdErrInvalidMove =>
      'Diese CD ist nicht in dem Zustand, den der Schritt braucht. Die Liste wird neu gelesen.';

  @override
  String get cdErrDecided =>
      'Jemand anderes war schneller und hat über diese CD entschieden.';

  @override
  String get cdErrInvalidPaging =>
      'Die gewünschte Seite des CD-Eingangs gibt es nicht.';

  @override
  String get photoBackupTitle => 'Bilder-Sicherung';

  @override
  String get photoBackupHint =>
      'Die Bilder dieses Geräts auf den Server sichern';

  @override
  String get photoGroupDevice => 'Dieses Gerät';

  @override
  String get photoGroupProfile => 'Mein Profil (alle meine Geräte)';

  @override
  String get photoGroupServer => 'Auf dem Server';

  @override
  String get photoStatusActive => 'Die Sicherung läuft auf diesem Gerät.';

  @override
  String get photoStatusDeviceOff => 'Dieses Gerät ist nicht eingeschaltet.';

  @override
  String get photoStatusInactive => 'Die Sicherung deines Profils ist aus.';

  @override
  String get photoStatusNoFolder =>
      'Dein Profil hat noch keinen Bilder-Ordner auf dem Server. Ein Administrator legt ihn auf der Seite Benutzer fest.';

  @override
  String get photoStatusNoAccess =>
      'Die App darf die Bilder nicht lesen. Erlaube es in den Einstellungen des Systems (Apps → Psalm → Berechtigungen).';

  @override
  String get photoLoadFailed =>
      'Die Einstellungen konnten nicht vom Server geladen werden.';

  @override
  String get photoSetDevice => 'Dieses Gerät sichern';

  @override
  String get photoOptDeviceOff => 'Aus';

  @override
  String get photoOptDeviceOn => 'An';

  @override
  String get photoExplainDeviceOff => 'Dieses Gerät schickt keine Bilder.';

  @override
  String get photoExplainDeviceOn =>
      'Dieses Gerät schickt seine neuen Bilder im Hintergrund, wenn die Regeln deines Profils für Netz und Akku es erlauben. Android fragt einmal, ob die App die Bilder lesen darf.';

  @override
  String get photoSetSources => 'Welche Bilder';

  @override
  String get photoOptSourcesCamera => 'Nur Kamera';

  @override
  String get photoOptSourcesAll => 'Alle Bilder';

  @override
  String get photoExplainSourcesCamera =>
      'Nur die Fotos und Videos der Kamera. Bildschirmfotos, Downloads und die Bilder von Messengern bleiben auf dem Gerät.';

  @override
  String get photoExplainSourcesAll =>
      'Jedes Bild des Geräts: auch Bildschirmfotos, Downloads und die Bilder, die Messenger gespeichert haben.';

  @override
  String photoSince(String date) {
    return 'Bilder ab $date.';
  }

  @override
  String get photoSinceAll => 'Alle Bilder, auch die älteren.';

  @override
  String get photoOlderButton => 'Auch die älteren Bilder sichern';

  @override
  String get photoOlderTitle => 'Auch die älteren Bilder?';

  @override
  String photoOlderBody(String date) {
    return 'Die Bilder dieses Geräts von vor dem $date werden auch geschickt. Das können viele sein und ein paar Nächte dauern.';
  }

  @override
  String get photoOlderConfirm => 'Auch schicken';

  @override
  String get photoNow => 'Jetzt sichern';

  @override
  String get photoPause => 'Anhalten';

  @override
  String photoProgress(int done, int total) {
    return '$done von $total Bildern';
  }

  @override
  String photoLastRun(String when) {
    return 'Zuletzt nachgesehen: $when';
  }

  @override
  String photoWaiting(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count Bilder warten.',
      one: '1 Bild wartet.',
      zero: 'Nichts wartet.',
    );
    return '$_temp0';
  }

  @override
  String photoRunDone(int sent, int known) {
    return '$sent geschickt, $known schon auf dem Server.';
  }

  @override
  String photoServerCount(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count Bilder, $size',
      one: '1 Bild, $size',
      zero: 'Noch keine Bilder',
    );
    return '$_temp0';
  }

  @override
  String photoServerQuota(String size) {
    return 'Höchstens $size';
  }

  @override
  String photoServerLast(String when) {
    return 'Zuletzt ein Bild bekommen: $when';
  }

  @override
  String get photoErrorsTitle => 'Letzte Probleme';

  @override
  String get photoProfileHint =>
      'Diese Einstellungen gelten für alle deine Geräte. Der Server zeigt dieselben auf deiner Profilseite.';

  @override
  String get photoRefused =>
      'Der Server hat diese Einstellung nicht angenommen.';

  @override
  String get photoErrTooLarge => 'Größer, als der Server annimmt';

  @override
  String get photoErrWrongType =>
      'Eine Art Datei, die der Server nicht annimmt';

  @override
  String get photoErrQuotaFull => 'Dein Platz auf dem Server ist voll';

  @override
  String get photoErrDiskFull => 'Die Platte des Servers ist voll';

  @override
  String get photoErrUnreadable =>
      'Das Bild konnte auf dem Gerät nicht gelesen werden';

  @override
  String get photoErrHashMismatch =>
      'Das Bild hat sich beim Schicken geändert; es wird noch einmal geschickt';

  @override
  String get photoErrNetwork => 'Der Server war nicht erreichbar';

  @override
  String get photoErrBackupOff => 'Die Sicherung wurde ausgeschaltet';

  @override
  String get photoErrNoFolder => 'Dein Profil hat keinen Bilder-Ordner';

  @override
  String get photoErrOther => 'Der Server hat abgelehnt';

  @override
  String get photoStopBusy => 'Eine Sicherung läuft schon.';

  @override
  String get photoStopNetwork =>
      'Der Server war nicht erreichbar. Der nächste Versuch kommt von selbst.';

  @override
  String get photoStopStopped =>
      'Angehalten. Der nächste Lauf macht dort weiter.';

  @override
  String get photoStopRefused =>
      'Der Server hat die Sicherung angehalten, siehe die letzten Probleme.';

  @override
  String get photoSetEnabled => 'Meine Bilder sichern';

  @override
  String get photoOptEnabledOff => 'Aus';

  @override
  String get photoExplainEnabledOff =>
      'Keine deiner Bilder werden gesichert. Von deinen Geräten wird nichts gelesen.';

  @override
  String get photoOptEnabledOn => 'An';

  @override
  String get photoExplainEnabledOn =>
      'Deine Geräte sichern ihre Bilder auf den Server, jedes, nachdem es in der App eingeschaltet wurde. Nur Bilder ab diesem Tag, es sei denn, ein Gerät soll auch die älteren nehmen.';

  @override
  String get photoSetMode => 'Art der Sicherung';

  @override
  String get photoOptModeUni => 'Nur Sicherung';

  @override
  String get photoExplainModeUni =>
      'Jedes Gerät kopiert seine neuen Bilder auf den Server. Löschen oder Bearbeiten auf einem Gerät ändert auf dem Server nie etwas.';

  @override
  String get photoOptModeBi => 'Sicherung und Abgleich';

  @override
  String get photoExplainModeBi =>
      'Wie die Sicherung, und zusätzlich bekommt jedes deiner Geräte die Bilder deiner anderen Geräte, als Vorschau in der App oder ganz in der Galerie, je nach Einstellung am Gerät.';

  @override
  String get photoSetNetwork => 'Netz';

  @override
  String get photoOptNetworkWifi => 'Nur WLAN';

  @override
  String get photoExplainNetworkWifi =>
      'Nur über WLAN, zu Hause oder über das VPN der Familie. Mobile Daten werden nie benutzt.';

  @override
  String get photoOptNetworkAny => 'Auch mobile Daten';

  @override
  String get photoExplainNetworkAny =>
      'Auch über mobile Daten, über das VPN der Familie. Große Videos können das Datenvolumen deines Vertrags aufbrauchen.';

  @override
  String get photoSetCharging => 'Akku';

  @override
  String get photoOptChargingCharging => 'Nur beim Laden';

  @override
  String get photoExplainChargingCharging =>
      'Die Sicherung läuft nur, während das Gerät lädt; das schont den Akku. Die meisten Geräte laden nachts: Die Bilder des Tages sind am nächsten Morgen auf dem Server.';

  @override
  String get photoOptChargingAlways => 'Auch mit Akku';

  @override
  String get photoExplainChargingAlways =>
      'Die Sicherung läuft, wann immer das Netz es erlaubt, auch mit Akku (nicht bei fast leerem Akku). Die Bilder sind früher auf dem Server, der Akku ist schneller leer.';

  @override
  String get photoSetVideos => 'Videos';

  @override
  String get photoOptVideosOn => 'Fotos und Videos';

  @override
  String get photoExplainVideosOn =>
      'Videos werden mitgesichert, bis zur größten Datei, die der Server annimmt.';

  @override
  String get photoOptVideosOff => 'Nur Fotos';

  @override
  String get photoExplainVideosOff =>
      'Nur Fotos werden gesichert; Videos bleiben auf den Geräten.';

  @override
  String get photoSetDeletes => 'Löschen (Abgleich)';

  @override
  String get photoOptDeletesNever => 'Nie weitergeben';

  @override
  String get photoExplainDeletesNever =>
      'Ein auf einem Gerät gelöschtes Bild bleibt auf dem Server und auf den anderen Geräten.';

  @override
  String get photoOptDeletesTrash => 'In den Papierkorb des Servers';

  @override
  String get photoExplainDeletesTrash =>
      'Ein auf einem Gerät gelöschtes Bild kommt für 30 Tage in den Papierkorb des Servers, und die anderen Geräte entfernen es auch. Die App sagt das, bevor sie löscht. Nur bei Sicherung und Abgleich.';

  @override
  String get photoSetParentView => 'Eltern dürfen ansehen';

  @override
  String get photoOptParentViewOff => 'Nein';

  @override
  String get photoExplainParentViewOff =>
      'Administratoren sehen deine Bilder nicht.';

  @override
  String get photoOptParentViewOn => 'Ja';

  @override
  String get photoExplainParentViewOn =>
      'Administratoren dürfen deine Bilder ansehen.';

  @override
  String get photoWhyServerOff =>
      'Die Bilder-Sicherung ist auf diesem Server aus.';

  @override
  String get photoWhyNoChildren =>
      'Der Server sichert die Geräte von Kindern nicht.';

  @override
  String get photoWhyParentsOnly =>
      'Nur ein Administrator kann sie für ein Kind einschalten.';

  @override
  String get photoWhyNoGuests => 'Gäste haben keine Bilder-Sicherung.';

  @override
  String get photoWhyNoBisync =>
      'Der Server erlaubt nur die Sicherung, nicht den Abgleich.';

  @override
  String get photoWhyNoVideos => 'Der Server nimmt keine Videos an.';

  @override
  String get photoWhyChildrenOnly => 'Nur für Kinder.';

  @override
  String get photoWhyNoParentView =>
      'Der Server lässt Eltern keine Bilder ansehen.';

  @override
  String get photoWhyNotAnOption => 'Diese Möglichkeit gibt es nicht.';

  @override
  String get photoWhyNoFolder =>
      'Dein Profil hat noch keinen Bilder-Ordner (ein Administrator legt ihn auf der Seite Benutzer fest).';

  @override
  String get photoSetReceive => 'Bilder meiner anderen Geräte';

  @override
  String get photoOptReceiveApp => 'Vorschau in der App';

  @override
  String get photoOptReceiveGallery => 'Originale in die Galerie';

  @override
  String get photoOptReceiveOff => 'Nicht empfangen';

  @override
  String get photoExplainReceiveApp =>
      'Dieses Gerät hält kleine Vorschaubilder der Bilder deiner anderen Geräte, nur in der App. Ein Tippen lädt das Original vom Server; die Galerie bleibt, wie sie ist.';

  @override
  String get photoExplainReceiveGallery =>
      'Die Bilder deiner anderen Geräte werden ganz geladen und in die Galerie dieses Geräts gelegt, in den Ordner „David“, sichtbar in jeder Foto-App. Das braucht Platz auf dem Gerät.';

  @override
  String get photoExplainReceiveOff =>
      'Dieses Gerät schickt nur; von deinen anderen Geräten bekommt es nichts.';

  @override
  String get photoReceivedTitle => 'Von meinen anderen Geräten';

  @override
  String get photoReceivedNone =>
      'Noch nichts empfangen. Bilder, die deine anderen Geräte schicken, kommen hierher.';

  @override
  String photoReceivedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count Bilder',
      one: '1 Bild',
    );
    return '$_temp0';
  }

  @override
  String photoRunReceived(int count) {
    return '$count empfangen.';
  }

  @override
  String get photoErrUnwritable =>
      'Das Bild konnte nicht in die Galerie gelegt werden';

  @override
  String get photoTrashTitle => 'Papierkorb';

  @override
  String get photoTrashHint =>
      'Bilder, die eines deiner Geräte gelöscht hat. Der Server hebt sie 30 Tage auf, dann werden sie endgültig entfernt.';

  @override
  String get photoTrashEmpty => 'Der Papierkorb ist leer.';

  @override
  String photoTrashUntil(String date) {
    return 'Wird am $date endgültig entfernt';
  }

  @override
  String get photoRestore => 'Wiederherstellen';

  @override
  String get photoTrashThis => 'In den Papierkorb';

  @override
  String get photoTrashThisBody =>
      'Das Bild kommt für 30 Tage in den Papierkorb des Servers, und deine anderen Geräte werden gefragt, ob sie es auch entfernen.';

  @override
  String photoAskDelete(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count Bilder wurden auf deinen anderen Geräten gelöscht. Hier auch löschen?',
      one: '1 Bild wurde auf einem anderen deiner Geräte gelöscht. Hier auch löschen?',
    );
    return '$_temp0 Sie liegen 30 Tage im Papierkorb des Servers.';
  }

  @override
  String get photoAskDeleteYes => 'Hier auch löschen';

  @override
  String get photoAskDeleteNo => 'Hier behalten';

  @override
  String photoAskTrash(int count) {
    return '$count gesicherte Bilder sind nicht mehr auf diesem Gerät. Wurden sie gelöscht? Dann kommen sie in den Papierkorb des Servers, und deine anderen Geräte werden gefragt.';
  }

  @override
  String get photoAskTrashYes => 'Ja, in den Papierkorb';

  @override
  String get photoAskTrashNo => 'Nein, auf dem Server behalten';

  @override
  String photoRunTrashed(int count) {
    return '$count in den Papierkorb.';
  }

  @override
  String get photoErrBusy =>
      'Eine Sicherung läuft; versuche es gleich noch einmal.';

  @override
  String get photoErrNoTrash =>
      'Löschen in den Papierkorb ist für dein Profil nicht eingeschaltet.';

  @override
  String get photoIosHint =>
      'Auf iPhone und iPad entscheidet iOS, wann die Sicherung im Hintergrund läuft: meist nachts, während das Gerät lädt, und nicht mehr, wenn die App im App-Umschalter weggewischt wurde. „Jetzt sichern“ schickt sofort.';

  @override
  String get showProjectOffline =>
      'Diese Diashow läuft ohne Server und ohne Netz. Tippen zeigt die Knöpfe, Wischen blättert vor oder zurück, nach unten wischen beendet sie.';

  @override
  String get showProjectBroken =>
      'Dieses Projekt lässt sich hier nicht abspielen: Es ist beschädigt oder mit einem neueren David gemacht.';

  @override
  String get showServerTitle => 'Projekte auf dem Server';

  @override
  String get showServerHint =>
      'Im Web unter Bilder zusammengestellt. Abspielen holt die Bilder beim Zeigen vom Server; herunterladen bringt das Projekt aufs Gerät, dann läuft es auch offline.';

  @override
  String get showServerEmpty =>
      'Noch keine Projekte. Im Web unter Bilder › Projekte legst du eins an.';

  @override
  String get showServerUnreachable => 'Der Server ist gerade nicht erreichbar.';

  @override
  String get showStream => 'Vom Server abspielen';

  @override
  String get showDownload => 'Aufs Gerät laden';

  @override
  String get showOnDevice => 'auf dem Gerät';

  @override
  String get showOutdated => 'neuere Fassung auf dem Server';

  @override
  String get showUpdate => 'Aktualisieren';

  @override
  String get showTitle => 'Bilder';

  @override
  String get showNone =>
      'Für dich gibt es noch keine Bilder. Sie kommen mit der Bilder-Sicherung deines Handys; die Erwachsenen sehen außerdem die alten Ordner der Familie, sobald sie auf dem Server eingerichtet sind.';

  @override
  String get showGroupWhich => 'Welche Bilder';

  @override
  String get showGroupWhen => 'Welche Jahre';

  @override
  String get showGroupHow => 'Wie';

  @override
  String get showSourceOwn => 'Meine Bilder';

  @override
  String get showKindOwn => 'Sicherung';

  @override
  String get showKindChild => 'Kind';

  @override
  String get showKindFolder => 'Ordner';

  @override
  String get showWhichHint =>
      'Deine eigene Sicherung, die Bilder eines Kindes, das es erlaubt, und die alten Ordner der Familie. Die Zahl sagt, wie viele Bilder und Videos es sind.';

  @override
  String get showSetFrom => 'Von';

  @override
  String get showOptFromAll => 'Anfang';

  @override
  String get showExplainFromAll => 'Vom ältesten Bild an.';

  @override
  String get showSetTo => 'Bis';

  @override
  String get showOptToAll => 'Heute';

  @override
  String get showExplainToAll => 'Bis zum neuesten Bild.';

  @override
  String get showSetOrder => 'Reihenfolge';

  @override
  String get showOptOrderDate => 'Nach Datum';

  @override
  String get showOptOrderRandom => 'Zufällig';

  @override
  String get showExplainOrderDate =>
      'Das älteste Bild zuerst, so wie sie aufgenommen wurden.';

  @override
  String get showExplainOrderRandom =>
      'Jedes Mal neu gemischt, die Musik auch.';

  @override
  String get showSetSeconds => 'Jedes Bild';

  @override
  String get showOptSeconds3 => '3 Sekunden';

  @override
  String get showOptSeconds5 => '5 Sekunden';

  @override
  String get showOptSeconds8 => '8 Sekunden';

  @override
  String get showOptSeconds15 => '15 Sekunden';

  @override
  String get showOptSeconds30 => '30 Sekunden';

  @override
  String get showExplainSeconds3 => 'Schnell, für viele Bilder.';

  @override
  String get showExplainSeconds5 => 'Zügig.';

  @override
  String get showExplainSeconds8 => 'Zeit zum Hinsehen; die übliche Wahl.';

  @override
  String get showExplainSeconds15 => 'Ruhig, für einen Abend auf dem Sofa.';

  @override
  String get showExplainSeconds30 => 'Sehr ruhig, wie ein Bilderrahmen.';

  @override
  String get showSetTransition => 'Übergang';

  @override
  String get showOptTransitionFade => 'Überblenden';

  @override
  String get showOptTransitionZoom => 'Überblenden und Zoom';

  @override
  String get showOptTransitionCut => 'Harter Schnitt';

  @override
  String get showOptTransitionRandom => 'Zufällig';

  @override
  String get showExplainTransitionFade =>
      'Ein Bild blendet weich in das nächste über.';

  @override
  String get showExplainTransitionZoom =>
      'Es blendet über, und das Bild kommt langsam näher, solange es steht.';

  @override
  String get showExplainTransitionCut =>
      'Das nächste Bild kommt sofort, ohne Übergang.';

  @override
  String get showExplainTransitionRandom =>
      'Jeder Wechsel nimmt zufällig einen der drei Übergänge.';

  @override
  String get showSetVideos => 'Videos';

  @override
  String get showOptVideosOn => 'Abspielen';

  @override
  String get showOptVideosOff => 'Weglassen';

  @override
  String get showExplainVideosOn =>
      'Ein Video läuft mit Ton ganz durch, danach geht die Diashow weiter. Die Musik wird währenddessen leiser.';

  @override
  String get showExplainVideosOff => 'Nur Fotos.';

  @override
  String get showSetInfo => 'Auf dem Bild';

  @override
  String get showOptInfoBoth => 'Datum und Ort';

  @override
  String get showOptInfoDate => 'Nur Datum';

  @override
  String get showOptInfoNone => 'Nichts';

  @override
  String get showExplainInfoBoth =>
      'Wann und wo es aufgenommen wurde; den Ort nur, wenn der Server Orte benennt und das Bild weiß, wo es aufgenommen wurde.';

  @override
  String get showExplainInfoDate => 'Wann es aufgenommen wurde.';

  @override
  String get showExplainInfoNone => 'Nur das Bild.';

  @override
  String get showSetMusic => 'Musik';

  @override
  String get showOptMusicOff => 'Keine';

  @override
  String get showExplainMusicOff => 'Die Bilder ohne Ton.';

  @override
  String get showStart => 'Starten';

  @override
  String get showEmpty => 'Für diese Auswahl gibt es keine Bilder.';

  @override
  String get showFailed =>
      'Die Bilder konnten nicht geladen werden. Bitte versuche es noch einmal.';

  @override
  String get showPaused => 'Angehalten';

  @override
  String get showPrev => 'Zurück';

  @override
  String get showPause => 'Anhalten oder weiter';

  @override
  String get showNext => 'Weiter';

  @override
  String get showClose => 'Diashow beenden';

  @override
  String showExplainFromYear(String year) {
    return 'Ab dem 1. Januar $year.';
  }

  @override
  String showExplainToYear(String year) {
    return 'Bis zum 31. Dezember $year.';
  }

  @override
  String showExplainMusicList(int count) {
    return 'Diese Playlist läuft hinter den Bildern, $count Titel, am Ende wieder von vorn.';
  }

  @override
  String showCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count Bilder',
      one: '1 Bild',
    );
    return '$_temp0';
  }

  @override
  String get showMusicNone =>
      'Eine deiner Playlists kannst du wählen, sobald du eine angelegt hast.';

  @override
  String get showProjectsTitle => 'Auf diesem Gerät';

  @override
  String get showProjectsEmpty =>
      'Noch keine Diashow auf diesem Gerät. Stelle eine aus den Bildern des Servers zusammen oder öffne eine Projektdatei, die im Browser gespeichert wurde.';

  @override
  String get showProjectsHint =>
      'Eine Diashow auf diesem Gerät läuft ohne Server und ohne Netz.';

  @override
  String get showNew => 'Neue Diashow';

  @override
  String get showOpenFile => 'Projektdatei öffnen';

  @override
  String get showSave => 'Auf diesem Gerät speichern';

  @override
  String get showSaveExplain =>
      'Die Bilder, die Videos und die Musik kommen als eine Diashow auf dieses Gerät und laufen dann ohne Server.';

  @override
  String showLoading(String size) {
    return 'Wird geladen … $size';
  }

  @override
  String get showUnpacking => 'Wird entpackt …';

  @override
  String get showSaved => 'Die Diashow ist auf diesem Gerät.';

  @override
  String get showLoadFailed =>
      'Die Diashow konnte nicht geladen werden. Bitte versuche es noch einmal.';

  @override
  String get showSourcesFailed =>
      'Die Bilder des Servers sind nicht erreichbar.';

  @override
  String get showDelete => 'Von diesem Gerät löschen';

  @override
  String showDeleteAsk(String title) {
    return '„$title“ von diesem Gerät löschen? Die Bilder auf dem Server bleiben.';
  }

  @override
  String showMeta(String pictures, String size) {
    return '$pictures · $size';
  }

  @override
  String get showWithMusic => 'mit Musik';

  @override
  String get showNoServer =>
      'Ohne Server lassen sich die Diashows auf diesem Gerät trotzdem zeigen.';

  @override
  String get showNoVideoHere => 'Dieses Gerät zeigt ein Video als Bild.';

  @override
  String get showSpaceLow =>
      'Auf diesem Gerät ist nicht genug Platz für die Diashow.';

  @override
  String get sleepTimerButton => 'Schlaf-Timer';

  @override
  String sleepTimerMinutes(int minutes) {
    return '$minutes Minuten';
  }

  @override
  String sleepTimerRemaining(String time) {
    return 'Noch $time';
  }

  @override
  String get sleepTimerHint => 'Die Wiedergabe stoppt nach der gewählten Zeit.';

  @override
  String get sleepTimerCustom => 'Eigene Dauer in Minuten';

  @override
  String get sleepTimerUnitMinutes => 'Min.';

  @override
  String get sleepTimerCustomStart => 'Schlaf-Timer starten';

  @override
  String sleepTimerInvalid(int max) {
    return 'Bitte eine ganze Zahl von 1 bis $max eingeben.';
  }

  @override
  String get alarmsTitle => 'Wecker';

  @override
  String get alarmsSettingsHint => 'Wecker mit Musik oder Hörbuch';

  @override
  String get alarmsEmpty => 'Noch keine Wecker.';

  @override
  String get alarmsNew => 'Neuer Wecker';

  @override
  String get alarmsEdit => 'Wecker bearbeiten';

  @override
  String get alarmsName => 'Name';

  @override
  String get alarmsTime => 'Uhrzeit';

  @override
  String get alarmsOnce => 'Einmalig';

  @override
  String get alarmsOnceHint => 'Klingelt einmal und ist danach aus.';

  @override
  String get alarmsWeekdays => 'Wochentage';

  @override
  String get alarmsDayMon => 'Mo';

  @override
  String get alarmsDayTue => 'Di';

  @override
  String get alarmsDayWed => 'Mi';

  @override
  String get alarmsDayThu => 'Do';

  @override
  String get alarmsDayFri => 'Fr';

  @override
  String get alarmsDaySat => 'Sa';

  @override
  String get alarmsDaySun => 'So';

  @override
  String get alarmsSource => 'Quelle';

  @override
  String get alarmsNoSource => 'Keine Quelle gewählt';

  @override
  String get alarmsSourceBook => 'Buch';

  @override
  String get alarmsSourceAlbum => 'Album';

  @override
  String get alarmsSourcePlaylist => 'Playlist';

  @override
  String alarmsSourceLine(String kind, String title) {
    return '$kind: $title';
  }

  @override
  String get alarmsSourceMissing => 'Nicht in der Bibliothek';

  @override
  String get alarmsChooseSource => 'Quelle wählen';

  @override
  String get alarmsSearchHint => 'In der Bibliothek suchen';

  @override
  String get alarmsNothingFound => 'Nichts gefunden.';

  @override
  String get alarmsSnooze => 'Schlummern';

  @override
  String get alarmsFadeIn => 'Ausblenden';

  @override
  String alarmsSeconds(int seconds) {
    return '$seconds s';
  }

  @override
  String get alarmsVolume => 'Lautstärke';

  @override
  String alarmsPercent(int percent) {
    return '$percent %';
  }

  @override
  String get alarmsDstWarning =>
      'Diese Uhrzeit kommt am Tag der Zeitumstellung zweimal vor. Der Wecker klingelt beim ersten Mal.';

  @override
  String get alarmsSave => 'Speichern';

  @override
  String get alarmsDelete => 'Löschen';

  @override
  String get alarmsDeleteTitle => 'Wecker löschen?';

  @override
  String alarmsDeleteBody(String name) {
    return '„$name“ wird gelöscht.';
  }

  @override
  String get alarmsEnabledTooltip => 'Wecker an oder aus';

  @override
  String get alarmsNameRequired => 'Bitte einen Namen eingeben.';

  @override
  String get alarmsSourceRequired => 'Bitte eine Quelle wählen.';

  @override
  String get alarmsSaveFailed => 'Der Wecker konnte nicht gespeichert werden.';

  @override
  String get alarmsNoDevice =>
      'Dieses Gerät ist dem Server noch nicht bekannt.';

  @override
  String get alarmsNoServer => 'Die Wecker brauchen den Server.';
}
