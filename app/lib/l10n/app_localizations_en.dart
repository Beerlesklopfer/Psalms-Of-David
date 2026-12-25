// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get appTitle => 'Psalms';

  @override
  String get navHome => 'Home';

  @override
  String get navSearch => 'Search';

  @override
  String get navLibrary => 'Library';

  @override
  String get greetingMorning => 'Good morning';

  @override
  String get greetingDay => 'Good afternoon';

  @override
  String get greetingEvening => 'Good evening';

  @override
  String get sectionContinue => 'Continue listening';

  @override
  String get sectionYourBooks => 'Your audiobooks';

  @override
  String get sectionAuthors => 'Authors';

  @override
  String get sectionChapters => 'Chapters';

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
      other: '$tracks tracks',
      one: '1 track',
    );
    return '$_temp0 · $_temp1 · $duration';
  }

  @override
  String durationHoursMinutes(int hours, int minutes) {
    return '$hours h $minutes min';
  }

  @override
  String durationMinutes(int minutes) {
    return '$minutes min';
  }

  @override
  String percentListened(int percent) {
    return '$percent% listened';
  }

  @override
  String get actionListen => 'Listen';

  @override
  String get actionContinue => 'Continue';

  @override
  String get tooltipPlay => 'Play';

  @override
  String get tooltipPause => 'Pause';

  @override
  String get tooltipClose => 'Close';

  @override
  String get tooltipClear => 'Clear';

  @override
  String get tooltipPrevious => 'Previous track';

  @override
  String get tooltipNext => 'Next track';

  @override
  String get tooltipBack10 => 'Back 10 seconds';

  @override
  String get tooltipForward30 => 'Forward 30 seconds';

  @override
  String get tooltipDownloadUnavailable => 'Download (not available yet)';

  @override
  String get nothingSelected => 'Nothing selected';

  @override
  String get searchHint => 'Title or author';

  @override
  String get nothingFound => 'Nothing found';

  @override
  String get filterBooks => 'Audiobooks';

  @override
  String get filterMusic => 'Music';

  @override
  String get noMusicYet => 'No music in the library yet';

  @override
  String get connectTitle => 'Connect to your server';

  @override
  String get connectIntro =>
      'Open the administration page of your server, create a pairing code and paste the address below it here.';

  @override
  String get pairingAddressLabel => 'Pairing address';

  @override
  String get deviceNameLabel => 'Name of this device';

  @override
  String get deviceNameGenericHint =>
      'iOS tells the app only the model. Give this device a name you will recognise, for example \"Anna\'s iPad\".';

  @override
  String get connectButton => 'Connect';

  @override
  String get retryButton => 'Try again';

  @override
  String get useDemoButton => 'Try with demo data';

  @override
  String get connectErrorAddress => 'This is not a pairing address.';

  @override
  String get connectErrorCode =>
      'The code is invalid, used or expired. Create a new one.';

  @override
  String get connectErrorLimit => 'This user has reached the limit of devices.';

  @override
  String get connectErrorNetwork => 'The server cannot be reached.';

  @override
  String get connectErrorCertificate =>
      'The server shows a different certificate than the one in the code.';

  @override
  String get connectErrorSignedOut =>
      'The server no longer knows this device. Pair it again with a new code; the old pairing stays until then.';

  @override
  String get tooltipTimeBook =>
      'Time of the whole CD. Tap for the time of this track.';

  @override
  String get tooltipTimeTrack =>
      'Time of this track. Tap for the time of the whole CD.';

  @override
  String get formatNotPlayableIos =>
      'This file format cannot be played on Apple devices (iPhone, iPad, Mac) yet.';

  @override
  String get connectSearching => 'Looking for the server again ...';

  @override
  String get connectErrorOther => 'Connecting failed.';

  @override
  String openPassage(String text) {
    return 'Open passage “$text”';
  }

  @override
  String get passageNotFound =>
      'No recording has this passage for you right now.';

  @override
  String get loadingFile => 'Loading…';

  @override
  String get pasteButton => 'Paste';

  @override
  String get qrButton => 'Scan the QR code';

  @override
  String get qrScanTitle => 'Scan the pairing code';

  @override
  String get qrScanHint =>
      'Hold the camera on the QR code of the pairing page of your server.';

  @override
  String get qrScanNotPairing => 'This is not a pairing code.';

  @override
  String get qrScanUsePicture => 'Choose a picture instead';

  @override
  String get qrScanTorch => 'Torch';

  @override
  String get qrScanPermissionDenied =>
      'The camera is not allowed for Psalms. Allow it in the settings, or choose a picture of the QR code instead.';

  @override
  String get qrScanOpenSettings => 'Open settings';

  @override
  String get qrNotFound =>
      'No QR code found in this picture. Try a sharper or larger one.';

  @override
  String get qrChooseTitle => 'Choose a picture of the QR code';

  @override
  String bookPlayed(String time) {
    return 'Book: $time played';
  }

  @override
  String bookTotal(String time) {
    return 'of $time';
  }

  @override
  String get navSettings => 'Settings';

  @override
  String get navAbout => 'About';

  @override
  String get settingsServer => 'Server';

  @override
  String get settingsDemo =>
      'This is the demo library. No server is connected.';

  @override
  String get settingsAddress => 'Address';

  @override
  String get settingsDevice => 'This device';

  @override
  String get settingsDisconnect => 'Disconnect';

  @override
  String get settingsGroupGeneral => 'General';

  @override
  String get settingsGroupOffline => 'Offline and downloads';

  @override
  String get settingsGroupLibrary => 'Library';

  @override
  String get settingsGroupDevices => 'Further devices';

  @override
  String get settingsGroupServer => 'Server';

  @override
  String sectionHeardBy(String name) {
    return 'Recently heard by $name';
  }

  @override
  String get sectionMyMediaTime => 'My media time';

  @override
  String sectionMediaTimeOf(String name) {
    return 'Media time of $name';
  }

  @override
  String get chartTotal => 'Total';

  @override
  String get chartNothing => 'Nothing listened to in the last days.';

  @override
  String chartMinutes(int n) {
    return '$n min';
  }

  @override
  String chartHours(int n) {
    return '$n h';
  }

  @override
  String get settingsShareListening => 'Show what I listen to';

  @override
  String get settingsShareListeningHint =>
      'The family sees your recently heard books on their start page.';

  @override
  String get settingsShareListeningLocked =>
      'An administrator decided that your listening is visible to the family.';

  @override
  String get settingsShareListeningFailed => 'Could not change this setting.';

  @override
  String get settingsTheme => 'Colours';

  @override
  String get themeSystem => 'System';

  @override
  String get themeLight => 'Light';

  @override
  String get themeDark => 'Dark';

  @override
  String get settingsDisconnectHint =>
      'Forgets the pairing with the server on this device. To connect again you need a new pairing code.';

  @override
  String get settingsPlayback => 'Playback';

  @override
  String get settingsBuffer => 'Audio buffer';

  @override
  String settingsBufferSeconds(int seconds) {
    return '$seconds s';
  }

  @override
  String get settingsBufferHint =>
      'How much audio is kept ready before it is played. A larger buffer bridges a slow network or disk, a smaller one lets a change of track be heard sooner. It applies from the next track.';

  @override
  String get settingsDevices => 'Devices';

  @override
  String settingsDevicesCount(int used, int max) {
    return '$used of $max devices connected';
  }

  @override
  String settingsDevicesNoLimit(int used) {
    return '$used devices connected';
  }

  @override
  String get settingsConnectDevice => 'Connect another device';

  @override
  String get settingsConnectDeviceHint =>
      'Shows a QR code that the other device scans. The code works once and only for a short time.';

  @override
  String get pairQrScan => 'Scan this code with Psalms on the other device.';

  @override
  String pairQrExpires(String time) {
    return 'Valid for $time';
  }

  @override
  String get pairQrExpired => 'The code has expired.';

  @override
  String get pairQrNew => 'New code';

  @override
  String get pairQrFull =>
      'All devices are connected. Remove one in the administration of the server to connect another.';

  @override
  String get pairQrError => 'The code could not be made. Try again.';

  @override
  String get pairQrClose => 'Close';

  @override
  String get pairQrCopy => 'Copy the address';

  @override
  String get pairQrCopied =>
      'Address copied. Paste it into the connect screen of the other device.';

  @override
  String get streamArtist => 'Artist';

  @override
  String get streamTrack => 'Track';

  @override
  String get streamStation => 'Station';

  @override
  String get streamGenre => 'Genre';

  @override
  String get streamDescription => 'About';

  @override
  String get streamQuality => 'Quality';

  @override
  String get streamWebsite => 'Website';

  @override
  String get streamWaiting => 'Waiting for the information of the station …';

  @override
  String get cancel => 'Cancel';

  @override
  String aboutVersion(String version) {
    return 'Version $version';
  }

  @override
  String get aboutDescription => 'Psalms, the media center of your family';

  @override
  String get aboutLicense =>
      'Free software under the GNU Affero General Public License, version 3 or later.';

  @override
  String get aboutLicenses => 'Open-source licences';

  @override
  String get tooltipSpeed => 'Playback speed';

  @override
  String get aboutLicenseTitle => 'License';

  @override
  String get aboutScripture => 'Scripture';

  @override
  String get aboutFamily => 'Family';

  @override
  String get connectNeedsDavid =>
      'Whoever looks after David gives you a code. You connect this device once, and then you hear everything that is shared with you.';

  @override
  String get aboutDavidTitle => 'Psalms plays your family\'s library';

  @override
  String get aboutDavidText =>
      'Audiobooks, music, podcasts and radio are not stored in the app at first, but on the computer at home where David runs. That keeps your device\'s storage free. If you want to take music with you, download only what you need right now.\n\nWhoever looks after David gives you a code. You connect this device once, and then you hear everything that is shared with you.';

  @override
  String get aboutDavidSteps =>
      '1. Ask for the code (\"Pair a device\").  2. Scan it or type it in here.';

  @override
  String get tooltipRefresh => 'Refresh the library';

  @override
  String get tooltipDownload => 'Download for listening without the server';

  @override
  String get tooltipDownloadCancel => 'Stop the download';

  @override
  String get tooltipDownloaded => 'On this device. Tap to remove.';

  @override
  String downloadedCount(int done, int total) {
    return '$done of $total';
  }

  @override
  String get downloadRemoveTitle => 'Remove the download?';

  @override
  String get downloadRemoveText =>
      'The files are deleted from this device. The book stays on the server and can be downloaded again.';

  @override
  String get downloadRemove => 'Remove';

  @override
  String get aboutStorage => 'Saved for offline';

  @override
  String get aboutStorageNone => 'Nothing yet';

  @override
  String aboutStorageUsed(String size, int count) {
    return '$size in $count downloaded parts';
  }

  @override
  String get aboutStorageRemoveTitle => 'Remove all downloads?';

  @override
  String get craTitle => 'Security information (EU Cyber Resilience Act)';

  @override
  String get craManufacturer => 'Manufacturer';

  @override
  String get craVersion => 'Version and licence';

  @override
  String get craContact => 'Report a security problem to';

  @override
  String get craSupport => 'Security updates';

  @override
  String get craSupportOpen =>
      'Given with new versions. The end of the support period has not been set yet.';

  @override
  String craSupportUntil(String date) {
    return 'Until $date';
  }

  @override
  String get craData => 'Data and network';

  @override
  String get craDataText =>
      'Psalms talks only to the David server you paired it with, over a connection that checks the server\'s certificate. It has no analytics and no advertising. The pairing and the downloaded files stay on this device.';

  @override
  String get craComponents => 'Software components';

  @override
  String get craComponentsText =>
      'The list of all components with their licences.';

  @override
  String get aboutSource => 'Source code';

  @override
  String get filterVideos => 'Videos';

  @override
  String get filterEbooks => 'E-Books';

  @override
  String get documentsHeader => 'Documents';

  @override
  String get ebookNotDownloaded => 'Not downloaded · cannot be read offline';

  @override
  String get ebookFilter => 'Title or author';

  @override
  String get ebookStale =>
      'The server cannot be reached right now; this is the list loaded last.';

  @override
  String get ebookNone =>
      'No e-books yet. An administrator names the e-book folders on the web under Import and releases the books under Media › E-books.';

  @override
  String get ebookContinue => 'Continue reading';

  @override
  String get ebookAll => 'All e-books';

  @override
  String ebookRead(int percent) {
    return '$percent % read';
  }

  @override
  String get ebookRemove => 'Delete from this device';

  @override
  String ebookRemoveAsk(String title) {
    return 'Delete “$title” from this device? It stays on the server, and so does the place you read.';
  }

  @override
  String get ebookDownload => 'Download to this device';

  @override
  String get ebookDownloaded => 'On this device: it can be read offline now.';

  @override
  String get ebookFailed => 'The e-book could not be loaded.';

  @override
  String ebookChapter(int n) {
    return 'Chapter $n';
  }

  @override
  String get ebookContents => 'Contents';

  @override
  String get ebookLook => 'Type and colours';

  @override
  String get ebookSmaller => 'Smaller';

  @override
  String get ebookLarger => 'Larger';

  @override
  String get ebookLight => 'Light';

  @override
  String get ebookSepia => 'Sepia';

  @override
  String get ebookDark => 'Dark';

  @override
  String get ebookSerif => 'Type with serifs';

  @override
  String get ebookOpenFailed =>
      'The e-book cannot be opened right now. Can the server be reached?';

  @override
  String get ebookEmpty => 'This e-book holds no text.';

  @override
  String get ebookPrevChapter => 'Previous chapter';

  @override
  String get ebookNextChapter => 'Next chapter';

  @override
  String get ebookTheEnd => 'The end';

  @override
  String ebookPageOf(int page, int pages) {
    return 'Page $page of $pages';
  }

  @override
  String get comingSoonTitle => 'Not available yet';

  @override
  String get comingSoonVideos =>
      'Videos are planned. David does not manage them yet, so there is nothing to show here.';

  @override
  String get comingSoonEbooks =>
      'E-books and PDF files are planned. David does not manage them yet, so there is nothing to show here.';

  @override
  String get noAudiobooksYet => 'No audiobooks in the library yet';

  @override
  String readBy(String name) {
    return 'Read by $name';
  }

  @override
  String get filterAll => 'All';

  @override
  String get sectionArtists => 'Artists';

  @override
  String get sectionAuthorsAndArtists => 'Authors and artists';

  @override
  String artistLabel(String name) {
    return 'Artist: $name';
  }

  @override
  String get sectionYourMusic => 'Your music';

  @override
  String get craEmail => 'Contact';

  @override
  String get craWebsite => 'Website';

  @override
  String greetingNamed(String greeting, String name) {
    return '$greeting, $name';
  }

  @override
  String get sectionRecent => 'Recently listened';

  @override
  String get genreOther => 'Other';

  @override
  String get sectionAlbums => 'Albums';

  @override
  String get sectionBooks => 'Books';

  @override
  String get sectionNarrators => 'Narrators';

  @override
  String get sectionAlbumsAndBooks => 'Albums and books';

  @override
  String get sectionTracks => 'Titles';

  @override
  String get navPodcasts => 'Podcasts';

  @override
  String get navRadio => 'Radio';

  @override
  String get podcastAdd => 'Follow a podcast';

  @override
  String get podcastAddress => 'Address of the feed or the web page';

  @override
  String get podcastFollow => 'Follow';

  @override
  String podcastFollowed(String title) {
    return 'Now following “$title”';
  }

  @override
  String get askToRelease =>
      'Please ask to have it released. It waits until a parent allows it.';

  @override
  String get podcastInvalid => 'That address gives no podcast feed.';

  @override
  String get notAllowed => 'You are not allowed to do that.';

  @override
  String get serverUnreachableShort => 'The server cannot be reached.';

  @override
  String get needsServer =>
      'Podcasts and radio need a connection to your server.';

  @override
  String get noPodcastsYet => 'No podcasts yet. Tap + to follow one.';

  @override
  String get waitingForRelease =>
      'Waiting for a release. Please ask to have it released.';

  @override
  String get feedProblem => 'The feed could not be read the last time.';

  @override
  String get podcastUnfollowTitle => 'Stop following this podcast?';

  @override
  String podcastUnfollowAsk(String title) {
    return '\"$title\" disappears from the podcasts of this account, on all its devices. You can follow it again with the address of its feed.';
  }

  @override
  String get stationRemoveTitle => 'Remove this station?';

  @override
  String stationRemoveAsk(String name) {
    return '\"$name\" is taken out of the favourites of this account.';
  }

  @override
  String get podcastUnfollow => 'Stop following';

  @override
  String get noEpisodesYet => 'No episodes yet.';

  @override
  String episodeAt(String time) {
    return 'stopped at $time';
  }

  @override
  String get stationAdd => 'Add a station';

  @override
  String get stationName => 'Name';

  @override
  String get stationAddress => 'Address of the stream';

  @override
  String get stationSave => 'Save';

  @override
  String stationAdded(String name) {
    return '“$name” added';
  }

  @override
  String get stationInvalid =>
      'A station needs a name and the address of its stream (http or https).';

  @override
  String get noStationsYet => 'No stations yet. Tap + to add one.';

  @override
  String get stationRemove => 'Remove from the favourites';

  @override
  String get radioLive => 'Live';

  @override
  String get cdImportButton => 'Import CD';

  @override
  String get cdImportTooltip => 'Import the CD in the drive into the library';

  @override
  String get cdIdentifying => 'Reading the disc…';

  @override
  String get cdFound => 'This disc was found online. Check the details.';

  @override
  String get cdNotFound =>
      'This disc was not found online. Please enter the details.';

  @override
  String get cdCandidate => 'Match';

  @override
  String get cdCandidateNear =>
      'MusicBrainz knows no release with exactly this Disc ID. Choose a match only if it is this CD, or type the details.';

  @override
  String get newsAlbum => 'New album';

  @override
  String get newsAudiobook => 'New audiobook';

  @override
  String newsEpisode(String podcast) {
    return 'New episode of $podcast';
  }

  @override
  String get newsStation => 'New station';

  @override
  String newsMany(int count) {
    return '$count new media on David';
  }

  @override
  String get coverAndPhotos => 'Cover and photos';

  @override
  String get photoForAi => 'Photo for the assistant';

  @override
  String get photoForAiHint => 'It reads titles, times and the EAN from it';

  @override
  String photoAdded(int count) {
    return 'Photo added ($count waiting for the assistant).';
  }

  @override
  String cdPhotos(int count) {
    return 'Photos of the case for the assistant: $count';
  }

  @override
  String get cdPhotoAdd => 'Photograph the case';

  @override
  String get coverChange => 'Change the cover';

  @override
  String get coverCamera => 'Photograph the case';

  @override
  String get coverGallery => 'Choose a picture';

  @override
  String get coverChanged => 'The cover is changed.';

  @override
  String coverFailed(String code) {
    return 'The cover could not be changed ($code).';
  }

  @override
  String get coverDenied =>
      'The app may not use the camera or the pictures. Allow it in the settings of the device.';

  @override
  String get coverNoPicture => 'That is no picture.';

  @override
  String get cdBarcode => 'EAN / UPC (back of the case)';

  @override
  String get tooltipOpenAlbum => 'Open album';

  @override
  String get cdFromCdText =>
      'The CD names itself (CD-Text from its maker): album, performer and every title are filled in. MusicBrainz is not asked.';

  @override
  String get cdSearchLabel =>
      'Not the right match? Search MusicBrainz (title, author)';

  @override
  String get cdSearchGo => 'Search';

  @override
  String get cdSearchNothing => 'Nothing found.';

  @override
  String get cdAuthor => 'Author';

  @override
  String get cdTitle => 'Title';

  @override
  String get cdDiscNumber => 'CD number';

  @override
  String get cdDiscsTotal => 'Number of CDs';

  @override
  String get cdKind => 'Type';

  @override
  String get cdKindAudiobook => 'Audiobook';

  @override
  String get cdKindMusic => 'Music';

  @override
  String get cdEjectAfter => 'Eject the CD afterwards';

  @override
  String cdTracks(int count) {
    return '$count tracks';
  }

  @override
  String get cdSave => 'Import';

  @override
  String get cdClose => 'Close';

  @override
  String get cdStopImport => 'Stop import';

  @override
  String cdReading(int track, int total) {
    return 'Reading track $track of $total';
  }

  @override
  String get cdDone => 'The CD is now in the library.';

  @override
  String get cdEjected => 'The CD was ejected.';

  @override
  String get cdCancelled =>
      'The import was cancelled. Nothing was added to the library.';

  @override
  String get cdErrNoDisc => 'There is no readable audio CD in the drive.';

  @override
  String get cdErrUnsupported =>
      'The server asks for a format or tag version that this app cannot create yet.';

  @override
  String get cdErrRead =>
      'The disc could not be read reliably. It may be scratched or dirty.';

  @override
  String get cdErrDriveGone => 'The drive of the server stopped answering.';

  @override
  String get cdErrEncode => 'The server could not convert the audio.';

  @override
  String get cdErrForbidden => 'Your account may not add CDs to the library.';

  @override
  String get cdErrDetails => 'Details';

  @override
  String get cdErrVerify =>
      'Two readings of a track never gave the same result. The disc may be scratched or dirty.';

  @override
  String get cdErrCancelled =>
      'The import was cancelled. Nothing was added to the library.';

  @override
  String get cdErrIo => 'A file could not be written on the server.';

  @override
  String get cdErrNetwork => 'The server does not answer.';

  @override
  String get cdErrCertificate =>
      'The server\'s certificate is not the one this device was paired with.';

  @override
  String get cdErrUnauthorized =>
      'This device is no longer signed in to the server.';

  @override
  String get cdErrInvalidToc =>
      'The server could not use the table of contents of this disc.';

  @override
  String get cdErrInvalidQuery => 'The search needs at least two letters.';

  @override
  String get cdErrNoContact =>
      'The administrator has not set a contact address for MusicBrainz yet, so discs cannot be looked up. You can enter the details by hand.';

  @override
  String get cdErrLookupFailed =>
      'The online lookup of the disc did not work. You can enter the details by hand.';

  @override
  String get cdErrNotFound => 'The server does not know this item.';

  @override
  String get cdErrInvalidRelease => 'The server did not accept the release.';

  @override
  String get cdErrTrackNumbers =>
      'The track numbers are not complete or appear twice.';

  @override
  String get cdErrInvalidMeta =>
      'The server did not accept the author, title or numbers.';

  @override
  String get cdErrDuplicateFileNames =>
      'Two tracks would get the same file name by the file scheme of the server. Give the tracks distinct titles or put the track number into the scheme.';

  @override
  String get cdErrPhotoLimit => 'There are 12 photos of this CD already.';

  @override
  String get cdErrPhotoSize => 'The photo is too large.';

  @override
  String get cdErrPhotoUnavailable => 'No camera or pictures on this device.';

  @override
  String get cdErrInvalidBarcode =>
      'The EAN/UPC is not valid (length or check digit): check the digits on the case.';

  @override
  String get cdErrNoDiscogsToken =>
      'The server has no Discogs key, so Discogs cannot be asked. An administrator enters it in the CD import settings.';

  @override
  String get cdErrNoCover => 'The chosen release has no picture.';

  @override
  String get cdErrUnreadableFile =>
      'The server could not read one of the files.';

  @override
  String get cdErrFormatMismatch =>
      'A file does not have the format that the server\'s settings ask for.';

  @override
  String get cdErrBadExtension =>
      'A file has an ending that the server does not accept.';

  @override
  String get cdErrUnknownFile =>
      'The server received a file it did not expect.';

  @override
  String get cdErrMissingFile =>
      'A file is missing in what was sent to the server.';

  @override
  String get cdErrBadCover => 'The cover picture was not accepted.';

  @override
  String get cdErrBadTags =>
      'The tags of a file could not be written by the server.';

  @override
  String get cdErrNoImportFolder =>
      'The server has no import folder for this kind of media.';

  @override
  String get cdErrNoSpace => 'There is not enough room on the server.';

  @override
  String get cdErrDiscExists =>
      'This CD is already in the library; the server does not overwrite it.';

  @override
  String get cdErrTooLarge => 'The upload is larger than the server accepts.';

  @override
  String get cdErrBadRequest => 'The server did not understand the request.';

  @override
  String get cdErrInvalidJob => 'The server did not accept the import job.';

  @override
  String get cdErrJobClosed => 'The import job is already finished.';

  @override
  String get cdErrImportFailed =>
      'The server could not add the CD to the library.';

  @override
  String get cdErrInterrupted =>
      'The import was interrupted, for example by a restart of the server.';

  @override
  String get cdErrStale => 'The import stopped sending news and was given up.';

  @override
  String get cdErrClient => 'The device that started the import gave it up.';

  @override
  String cdErrUnknown(String code) {
    return 'The CD import failed ($code).';
  }

  @override
  String get sectionNew => 'New';

  @override
  String get badgeNew => 'New';

  @override
  String get tooltipPlayed => 'Played';

  @override
  String playsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Played $count times',
      one: 'Played once',
    );
    return '$_temp0';
  }

  @override
  String lastPlayedOn(DateTime date) {
    final intl.DateFormat dateDateFormat = intl.DateFormat.yMMMd(localeName);
    final String dateString = dateDateFormat.format(date);

    return 'last played on $dateString';
  }

  @override
  String get cdStarting => 'Starting…';

  @override
  String get cdEncoding => 'Converting the audio…';

  @override
  String get cdAddingToLibrary => 'Adding the CD to the library…';

  @override
  String get cdImportingTooltip => 'Importing the CD';

  @override
  String cdEndPresent(String album) {
    return 'This CD is in the library already (ejected): $album';
  }

  @override
  String get cdEndPresentPlain =>
      'This CD is in the library already (ejected).';

  @override
  String get cdEndRejected => 'The CD was rejected. Its files were deleted.';

  @override
  String get cdEndCancelled => 'The import was cancelled.';

  @override
  String get cdWaitsApproval => 'Waits for approval';

  @override
  String get cdWaitsRetry => 'Read error: the CD is still in the drive';

  @override
  String get cdEject => 'Eject';

  @override
  String get cdEjectTooltip => 'Eject CD';

  @override
  String get cdNothingToEject => 'There is nothing to eject.';

  @override
  String get cdErrNoDrive => 'The server has no CD drive.';

  @override
  String get cdErrDriveDenied =>
      'The server may not use its CD drive. The administrator has to allow it.';

  @override
  String get cdErrTrayOpen =>
      'The tray of the drive is open. Close it by hand first.';

  @override
  String get cdErrBusy => 'The drive is busy with another CD.';

  @override
  String get cdErrEjectFailed => 'The drive did not open its tray.';

  @override
  String get cdErrInternal => 'The server had an internal problem.';

  @override
  String get cdErrInvalidSelection =>
      'A chosen track is not on the disc, or is chosen twice.';

  @override
  String get cdSelectAll => 'Select all tracks';

  @override
  String get cdSelectNone => 'Select no track';

  @override
  String get cdSelectInvert => 'Invert the selection';

  @override
  String cdTrackDefault(String number) {
    return 'Track $number';
  }

  @override
  String cdTracksSummary(int selected, int total, String duration) {
    return '$selected of $total tracks, $duration';
  }

  @override
  String get cdErrEmptySelection => 'No track is chosen.';

  @override
  String cdErrTaken(String numbers) {
    return 'Tracks $numbers are already in the library.';
  }

  @override
  String cdBarHead(String title, int disc) {
    return '$title, CD $disc';
  }

  @override
  String cdBarTrack(int track, int total) {
    return 'Track $track of $total';
  }

  @override
  String get cdPhaseReading => 'Reading';

  @override
  String get cdPhaseChecking => 'Checking';

  @override
  String get cdPhaseEncoding => 'Converting';

  @override
  String get cdPhasePlacing => 'Filing';

  @override
  String get cdPhaseImporting => 'Importing';

  @override
  String get cdPhaseWorking => 'Working';

  @override
  String cdBarDone(int count) {
    return 'Done: $count tracks';
  }

  @override
  String get cdBarDoneNoCount => 'Done';

  @override
  String cdBarImporting(String line) {
    return 'Importing: $line';
  }

  @override
  String get cdErrDiscPresent => 'This CD is in the library already.';

  @override
  String get cdErrNotPresent =>
      'This CD is not in the library, so there is nothing to repair.';

  @override
  String get cdErrNothingToHeal =>
      'The CD is whole in the library; there is nothing to repair.';

  @override
  String get cdErrUnreadableTrack =>
      'Some tracks could not be read from the CD (it may be scratched).';

  @override
  String get cdStateUnverified => 'Taken, not confirmed';

  @override
  String get cdErrUnverifiedTrack =>
      'A track was not read the same way twice and was taken with its first reading (not confirmed).';

  @override
  String get cdErrResumeMismatch =>
      'The settings or the choice of tracks changed, so the CD is read again from the start.';

  @override
  String get cdErrHealNeeded =>
      'The CD is in the library, but tracks are missing or damaged. Repair it from the import dialog.';

  @override
  String get cdErrResumePending =>
      'An interrupted reading of this CD is waiting. Continue it from the import dialog.';

  @override
  String get cdErrAmbiguousMatch =>
      'Several releases fit this CD. Please choose one.';

  @override
  String get cdErrNoMatch => 'The online database does not know this CD.';

  @override
  String get cdErrNoTarget =>
      'The server has no import folder that it may write to.';

  @override
  String get cdErrUdevOff =>
      'The automatic import needs the detection of drives by system events to be switched on.';

  @override
  String get cdErrNotAudio => 'This is not an audio CD.';

  @override
  String get cdErrStartFailed => 'The import could not be started.';

  @override
  String get cdErrLocked =>
      'The CD was added, but the import of the library is locked. It shows up when the lock is lifted.';

  @override
  String get cdContinue => 'Continue';

  @override
  String cdResumeNote(int done, int total, String when) {
    return 'This CD was read to $done of $total tracks already (interrupted $when).';
  }

  @override
  String get cdRereadFromStart => 'Read again from the start';

  @override
  String get cdResumeLost =>
      'An earlier reading of this CD cannot be continued, because the settings changed. The CD is read again.';

  @override
  String get cdResumed => 'Continuing an earlier reading.';

  @override
  String get cdImportAnyway => 'Import anyway';

  @override
  String get cdHeal => 'Check and repair';

  @override
  String get cdForceTitle => 'Import the CD again?';

  @override
  String get cdForceBody =>
      'This CD is in the library already. This adds it a second time, as a new copy. Only do that if you really want two copies.';

  @override
  String get cdForceConfirm => 'Import as a new copy';

  @override
  String get cdPresentTitle => 'This CD is in the library already';

  @override
  String cdPresentBookDisc(String book, int disc) {
    return '$book, CD $disc';
  }

  @override
  String cdPresentBookAuthorDisc(String book, String author, int disc) {
    return '$book by $author, CD $disc';
  }

  @override
  String cdPresentComplete(int inLibrary, int onDisc) {
    return 'The CD is whole in the library ($inLibrary of $onDisc tracks).';
  }

  @override
  String cdPresentCount(int inLibrary, int onDisc) {
    return '$inLibrary of $onDisc tracks are in the library.';
  }

  @override
  String get cdMissing => 'Missing';

  @override
  String get cdDamaged => 'Damaged';

  @override
  String get cdDamagedEmpty => 'the file is empty';

  @override
  String get cdDamagedUnreadable => 'the file cannot be read';

  @override
  String cdDamagedLength(String have, String want) {
    return 'the file is $have long, the CD has $want';
  }

  @override
  String get cdDamagedOther => 'the file does not match the CD';

  @override
  String get cdHealHint =>
      'Only the missing and damaged tracks are read from the CD. A damaged file is kept in the quarantine folder.';

  @override
  String get cdStateWaiting => 'Waiting';

  @override
  String get cdStateRead => 'Read, waits for the check';

  @override
  String cdSpeed(String x) {
    return 'Drive reads at ${x}x';
  }

  @override
  String get cdStateRereading => 'Reading again';

  @override
  String cdStateRereadingPercent(int percent) {
    return 'Reading again $percent %';
  }

  @override
  String get cdStateReading => 'Reading';

  @override
  String cdStateReadingPercent(int percent) {
    return 'Reading $percent %';
  }

  @override
  String get cdStateVerifying => 'Checking';

  @override
  String get cdStateEncoding => 'Converting';

  @override
  String get cdStateDone => 'Done';

  @override
  String get cdStateFailed => 'Error';

  @override
  String cdBuffer(int seconds, int max) {
    return 'Buffer $seconds s of $max s';
  }

  @override
  String get filterPlaylists => 'Playlists';

  @override
  String get playlistNew => 'New playlist';

  @override
  String get playlistNewItem => 'New playlist…';

  @override
  String get playlistName => 'Name';

  @override
  String get playlistSave => 'Save';

  @override
  String get playlistsEmpty => 'No playlists yet. Tap + to make one.';

  @override
  String playlistMeta(int count, String duration) {
    return '$count titles · $duration';
  }

  @override
  String get playlistAddTo => 'Add to playlist';

  @override
  String playlistAddedTo(String name) {
    return 'Added to “$name”.';
  }

  @override
  String get playlistChoose => 'Add to which playlist?';

  @override
  String get playlistPlay => 'Play';

  @override
  String get playlistRename => 'Rename';

  @override
  String get playlistRenameTitle => 'Rename the playlist';

  @override
  String get playlistDelete => 'Delete playlist';

  @override
  String get playlistDeleteTitle => 'Delete this playlist?';

  @override
  String playlistDeleteText(String name) {
    return '“$name” is deleted from your profile. The titles stay in the library.';
  }

  @override
  String get playlistRemoveEntry => 'Remove from the playlist';

  @override
  String get playlistUnavailable => 'Not available';

  @override
  String get playlistEmpty =>
      'This playlist is empty. Use “Add to playlist” on a title or a book.';

  @override
  String get playlistDownload => 'Download the playlist';

  @override
  String get plErrNameTaken => 'You have a playlist with this name already.';

  @override
  String get plErrInvalidName =>
      'The name must not be empty and at most 100 characters.';

  @override
  String get plErrUnknownPart =>
      'A title is not there any more, or you may not use it.';

  @override
  String get plErrUnknownBook =>
      'The book is not there any more, or you may not use it.';

  @override
  String get plErrInvalidOrder =>
      'The order could not be used. The list is shown as it is on the server.';

  @override
  String get plErrInvalidPosition =>
      'That place in the playlist does not exist.';

  @override
  String get plErrInvalidRequest => 'The request was not valid.';

  @override
  String get plErrPlaylistFull => 'The playlist is full (at most 5000 titles).';

  @override
  String get plErrTooManyPlaylists =>
      'You have the most playlists you can have (100).';

  @override
  String get plErrNotFound => 'The playlist is not there any more.';

  @override
  String get plErrNetwork => 'The server does not answer.';

  @override
  String plErrUnknown(String code) {
    return 'The playlist could not be changed ($code).';
  }

  @override
  String get hideMenuTooltip => 'Hide or show';

  @override
  String get hideBook => 'Hide this book';

  @override
  String get showBook => 'Show this book again';

  @override
  String hideAuthorAudiobooks(String name) {
    return 'Hide all audiobooks by $name';
  }

  @override
  String showAuthorAudiobooks(String name) {
    return 'Show the audiobooks by $name again';
  }

  @override
  String hideAuthorMusic(String name) {
    return 'Hide all music by $name';
  }

  @override
  String showAuthorMusic(String name) {
    return 'Show the music by $name again';
  }

  @override
  String hideAuthorAll(String name) {
    return 'Hide everything by $name';
  }

  @override
  String showAuthorAll(String name) {
    return 'Show everything by $name again';
  }

  @override
  String get hiddenMark => 'Hidden';

  @override
  String get hidingFailed => 'The change could not be saved.';

  @override
  String get settingsMyLibrary => 'My library';

  @override
  String get settingsShowHidden => 'Show what I hid';

  @override
  String get settingsShowHiddenHint =>
      'What you hide leaves your lists, only yours. With this switch it is listed again, dimmed, so that you can show it again.';

  @override
  String get settingsHiddenTitle => 'Hidden';

  @override
  String get settingsHiddenNone =>
      'You have not hidden anything. Long-press a book, or open it and use the menu at the top.';

  @override
  String settingsHiddenAuthorAudiobooks(String name) {
    return 'Audiobooks by $name';
  }

  @override
  String settingsHiddenAuthorMusic(String name) {
    return 'Music by $name';
  }

  @override
  String settingsHiddenAuthorAll(String name) {
    return 'Everything by $name';
  }

  @override
  String get settingsShowAgain => 'Show again';

  @override
  String musicOf(String name) {
    return 'Music of $name';
  }

  @override
  String get musicOfNobody => 'Other music';

  @override
  String releasedLabel(int year) {
    return 'Released: $year';
  }

  @override
  String ownerLabel(String name) {
    return 'Owner: $name';
  }

  @override
  String audiobooksOf(String name) {
    return 'Audiobooks of $name';
  }

  @override
  String get audiobooksOfNobody => 'Other audiobooks';

  @override
  String get groupExpand => 'Expand';

  @override
  String get groupCollapse => 'Collapse';

  @override
  String get settingsWebsite => 'Website of the server';

  @override
  String get settingsWebsiteHint =>
      'Opens the start page of the server in the browser, with the way to the administration.';

  @override
  String get settingsWebsiteFailed => 'The browser could not be opened.';

  @override
  String get shareTooltip => 'Share';

  @override
  String shareText(String title, String author) {
    return '$title by $author';
  }

  @override
  String get labelsTitle => 'Labels';

  @override
  String get labelsEdit => 'Edit labels';

  @override
  String get labelsNone => 'No labels yet.';

  @override
  String get trackLabelsEdit => 'Labels of this title';

  @override
  String get labelsAdd => 'Add';

  @override
  String get labelsNew => 'New label';

  @override
  String get labelsSave => 'Save';

  @override
  String get labelsFailed => 'The labels could not be saved.';

  @override
  String get labelsBad =>
      'That is not a usable label: 1 to 40 characters, no comma, semicolon or bar.';

  @override
  String get labelsFilterClear => 'All labels';

  @override
  String get labelsRename => 'Rename label';

  @override
  String get labelsDelete => 'Delete label';

  @override
  String get labelsNoneInLibrary =>
      'No labels in the library yet. The owner of a book sets them on its page.';

  @override
  String labelsDeleteConfirm(String name, int count) {
    return 'Take \"$name\" off $count books?';
  }

  @override
  String get offlineBannerManual => 'Offline mode · downloaded titles only';

  @override
  String get offlineBannerUnreachable =>
      'Server not reachable · downloaded titles only';

  @override
  String get offlineBannerAllManual =>
      'Offline mode · all titles, only downloaded ones play';

  @override
  String get offlineBannerAllUnreachable =>
      'Server not reachable · all titles, only downloaded ones play';

  @override
  String get offlineShowAll => 'Show all';

  @override
  String get offlineShowDownloaded => 'Downloaded only';

  @override
  String get offlineNotDownloaded => 'Not downloaded · does not play offline';

  @override
  String offlinePending(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count changes wait for the server',
      one: '1 change waits for the server',
    );
    return '$_temp0';
  }

  @override
  String get offlineRetry => 'Try again';

  @override
  String get offlineStay => 'Stay offline';

  @override
  String get offlineProbeTitle => 'Look for the server';

  @override
  String get offlineProbeHint =>
      'While you stay offline, the app looks for the server at this interval (not over mobile data) and goes online by itself when it answers.';

  @override
  String periodSeconds(int count) {
    return '$count s';
  }

  @override
  String periodMinutes(int count) {
    return '$count min';
  }

  @override
  String get offlineNeedsNetwork =>
      'This page needs the server. It is back as soon as you are online.';

  @override
  String get offlineSettingTitle => 'Offline mode';

  @override
  String get offlineSettingHint =>
      'Shows only the titles downloaded on this device and does not ask the server. What you change meanwhile (labels, hidden albums, where you stopped listening) waits and is sent when you switch it off.';

  @override
  String get offlineSyncNow => 'Send changes now';

  @override
  String get offlineSyncing => 'Sending changes …';

  @override
  String get offlineNothingWaits => 'No changes are waiting.';

  @override
  String get offlineRejectedTitle => 'Not accepted by the server';

  @override
  String offlineRejectedLabels(String title, String reason) {
    return 'Labels of “$title” ($reason)';
  }

  @override
  String offlineRejectedHide(String title, String reason) {
    return 'Hiding “$title” ($reason)';
  }

  @override
  String get offlineReasonForbidden => 'not allowed';

  @override
  String get offlineReasonGone => 'no longer there';

  @override
  String get offlineReasonOther => 'refused';

  @override
  String get offlineDismiss => 'OK';

  @override
  String get profileTitle => 'My profile';

  @override
  String get profileSettingsHint => 'Name, picture, language and PIN';

  @override
  String get profilePicture => 'Picture';

  @override
  String get profileTakePhoto => 'Take a photo';

  @override
  String get profileChoosePhoto => 'Choose a picture';

  @override
  String get profileRemovePhotoTitle => 'Remove the picture?';

  @override
  String get profileRemovePhotoAsk =>
      'Your picture is deleted on the server and on all your devices.';

  @override
  String get profileRemovePhoto => 'Remove picture';

  @override
  String get profileNickname => 'Nickname';

  @override
  String get profileFirstName => 'First name';

  @override
  String get profileLastName => 'Last name';

  @override
  String get profileLanguage => 'Language';

  @override
  String get profileLanguageAuto => 'Follow the device';

  @override
  String get profileRole => 'Role';

  @override
  String get roleAdmin => 'Administrator';

  @override
  String get roleMember => 'Member';

  @override
  String get roleChild => 'Child';

  @override
  String get roleGuest => 'Guest';

  @override
  String get profileDevices => 'My devices';

  @override
  String get profileDeviceThis => 'this device';

  @override
  String get profileNeverSeen => 'never seen';

  @override
  String get profileSave => 'Save';

  @override
  String get profileSaved => 'Saved.';

  @override
  String get profilePinTitle => 'Change PIN or password';

  @override
  String get profilePinCurrent => 'Current PIN or password';

  @override
  String get profilePinForgotHint =>
      'Forgot your password? Reset it in the browser on the sign-in page of the server.';

  @override
  String get profilePinNew => 'New PIN or password';

  @override
  String get profilePinRepeat => 'Repeat the new one';

  @override
  String get profilePinChanged => 'The PIN has been changed.';

  @override
  String get profileErrOffline =>
      'This needs the server. Try again when you are connected.';

  @override
  String get profileErrExists => 'This nickname is taken.';

  @override
  String get profileErrName => 'This name cannot be used.';

  @override
  String get profileErrPinWrong => 'The current PIN is not right.';

  @override
  String get profileErrPinInvalid => 'The new PIN or password cannot be used.';

  @override
  String get profileErrPinMismatch => 'The two new entries differ.';

  @override
  String get profileErrLocked => 'Too many wrong tries. Try again later.';

  @override
  String profilePinWait(String time) {
    return 'The PIN can be changed again in $time';
  }

  @override
  String get profileErrAvatarType => 'This file is not a picture.';

  @override
  String get profileErrAvatarSize => 'The picture is too large.';

  @override
  String get profileErrCameraDenied =>
      'The camera or the photos may not be used. Allow it in the settings of the system.';

  @override
  String get profileErrCameraNone => 'There is no camera to use here.';

  @override
  String get profileErrGeneric => 'That did not work.';

  @override
  String get profileAvatarTooltip => 'Open your profile';

  @override
  String profileLastSeen(String date) {
    return 'last seen $date';
  }

  @override
  String profileDeviceCount(int used, int max) {
    return 'Devices: $used of $max';
  }

  @override
  String profileDeviceCountFree(int used) {
    return 'Devices: $used';
  }

  @override
  String get episodeDownload => 'Download episode';

  @override
  String get episodeDownloadCancel => 'Stop the download';

  @override
  String get episodeDownloaded => 'On this device';

  @override
  String get episodeRemoveTitle => 'Remove the download?';

  @override
  String get episodeRemoveText =>
      'The episode is deleted from this device. It stays in the podcast and can be downloaded again.';

  @override
  String episodeProgress(String done, String total) {
    return '$done of $total';
  }

  @override
  String get episodeErrorScheme =>
      'This episode has no http or https address and cannot be downloaded.';

  @override
  String get episodeErrorHttp => 'The publisher refused the download.';

  @override
  String episodeErrorTooLarge(String limit) {
    return 'The episode is larger than the limit of $limit in the settings.';
  }

  @override
  String get episodeErrorNetwork =>
      'The download failed: the publisher cannot be reached.';

  @override
  String get episodeErrorIo => 'The file could not be saved on this device.';

  @override
  String podcastDownloadNewest(int count) {
    return 'Download the newest $count unheard episodes';
  }

  @override
  String get podcastDownloadNewestNone => 'Nothing new to download.';

  @override
  String get podcastDownloadsTitle => 'Podcast downloads';

  @override
  String podcastDownloadsUsed(String size, int count) {
    return '$size in $count episodes';
  }

  @override
  String get podcastDownloadsNone => 'No podcast episodes on this device.';

  @override
  String get podcastDownloadsDeleteAll => 'Delete all';

  @override
  String get podcastDownloadsDeleteAllTitle => 'Delete all podcast downloads?';

  @override
  String get podcastDownloadsDeleteAllText =>
      'All downloaded episodes are deleted from this device. The podcasts keep them.';

  @override
  String get podcastDeleteAfter => 'Delete episodes after listening';

  @override
  String get podcastDeleteAfterHint =>
      'A heard episode is deleted from this device, and so is one that the podcast does not list any more. Off: nothing is deleted unless you do it.';

  @override
  String get podcastMaxSize => 'Largest download';

  @override
  String get podcastDownloadAll => 'Download the whole collection';

  @override
  String get podcastDownloadAllTitle => 'Download the whole collection?';

  @override
  String podcastDownloadAllText(int count, String size) {
    return '$count episodes, about $size. They are loaded one after the other and take that much space on this device. You can stop at any time.';
  }

  @override
  String podcastDownloadAllLimited(
    int count,
    String size,
    String limit,
    int fitCount,
    String fitSize,
  ) {
    return 'The collection has $count episodes, about $size. That is more than your limit of $limit, so only the newest $fitCount (about $fitSize) will be loaded. You can raise the limit under Settings > Podcast downloads.';
  }

  @override
  String podcastDownloadAllBlocked(String limit) {
    return 'Even the newest episode is larger than your limit of $limit. You can raise the limit under Settings > Podcast downloads.';
  }

  @override
  String get podcastDownloadAllStart => 'Download';

  @override
  String podcastDownloadAllRunning(int done, int total) {
    return 'Downloading $done of $total ...';
  }

  @override
  String get podcastDownloadAllStop => 'Stop';

  @override
  String podcastDownloadAllDone(int count) {
    return '$count episodes loaded.';
  }

  @override
  String get podcastBulkLimit => 'Largest collection download';

  @override
  String get podcastBulkLimitHint =>
      'The most that \"Download the whole collection\" loads in one go.';

  @override
  String get podcastBulkWifiOnly => 'Collection downloads only on Wi-Fi';

  @override
  String get podcastBulkWifiOnlyHint =>
      '\"Download the whole collection\" does not load on mobile data. A cable or Wi-Fi is fine.';

  @override
  String get podcastDownloadAllMobile =>
      'You are on mobile data. The whole collection is only loaded on Wi-Fi (you can change that under Settings > Podcast downloads).';

  @override
  String podcastDownloadAllSpace(
    String free,
    int count,
    String size,
    int fitCount,
    String fitSize,
  ) {
    return 'Only $free are free on this device, and 1 GB should stay free. Of the $count episodes (about $size) the newest $fitCount (about $fitSize) will be loaded.';
  }

  @override
  String podcastDownloadAllNoSpace(String free) {
    return 'There is not enough room on this device: only $free are free, and 1 GB should stay free. Free some space and try again.';
  }

  @override
  String podcastMegabytes(int mb) {
    return '$mb MB';
  }

  @override
  String get offlinePodcastsNone =>
      'No episodes are on this device yet. Download episodes while you are online to listen to them here.';

  @override
  String get barcodeCheckTooltip => 'Check a barcode';

  @override
  String get barcodeTitle => 'Check a barcode';

  @override
  String get barcodeFieldLabel => 'Barcode';

  @override
  String get barcodeCheck => 'Check';

  @override
  String get barcodeInLibrary => 'In the library:';

  @override
  String barcodeNotInLibrary(String code) {
    return 'Not in the library: $code';
  }

  @override
  String get barcodeInvalid => 'This is not a valid barcode. Check the digits.';

  @override
  String get barcodeOfflineNotFound =>
      'The library on this device does not have it. The server was not asked, because you are offline.';

  @override
  String get barcodeLookupFailed =>
      'The server could not be asked. Try again later.';

  @override
  String get barcodeScanHint =>
      'Hold the barcode of the CD in front of the camera';

  @override
  String get barcodeTypeHint => 'Or type the digits below the barcode:';

  @override
  String get inboxTitle => 'CD inbox';

  @override
  String get inboxNotificationTitle => 'CDs';

  @override
  String inboxCardWaiting(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count CDs wait for approval',
      one: '1 CD waits for approval',
    );
    return '$_temp0';
  }

  @override
  String inboxCardUnread(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count unread',
      one: '1 unread',
    );
    return '$_temp0';
  }

  @override
  String get inboxOpen => 'Open the inbox';

  @override
  String get inboxEmpty => 'No messages about your CDs.';

  @override
  String get inboxMarkAllRead => 'Mark all as read';

  @override
  String get inboxImport => 'Import';

  @override
  String get inboxReject => 'Reject';

  @override
  String get cdGiveUp => 'Give up';

  @override
  String get cdGiveUpTitle => 'Give up on this CD?';

  @override
  String get cdGiveUpText =>
      'The import ends. What was read is kept for a while, so reading the CD again later is quicker.';

  @override
  String cdSpeakAwaiting(String title) {
    return 'The CD $title is done and waits for your approval.';
  }

  @override
  String get cdSpeakAwaitingNoTitle =>
      'A CD is done and waits for your approval.';

  @override
  String cdSpeakImported(String title) {
    return 'The CD $title was imported.';
  }

  @override
  String get cdSpeakImportedNoTitle => 'A CD was imported.';

  @override
  String cdSpeakReadError(String title) {
    return 'The CD $title has a read error.';
  }

  @override
  String get cdSpeakReadErrorNoTitle => 'A CD has a read error.';

  @override
  String cdSpeakPresent(String title) {
    return 'The CD $title is in the library already.';
  }

  @override
  String get cdSpeakPresentNoTitle => 'A CD is in the library already.';

  @override
  String get cdAnnounceTest => 'This is how the announcements about CDs sound.';

  @override
  String get cdAnnounceTitle => 'CD announcements';

  @override
  String get cdAnnounceHint =>
      'While music plays, a voice says when a CD is done or needs you.';

  @override
  String get cdAnnounceTestButton => 'Test';

  @override
  String get cdAnnounceNoSpdSay =>
      'No voice: the program spd-say (speech-dispatcher) is missing.';

  @override
  String get cdAnnounceNoVoice =>
      'This device has no voice for announcements yet.';

  @override
  String get inboxRetry => 'Try again';

  @override
  String get inboxOpenAlbum => 'Open album';

  @override
  String get inboxRejectTitle => 'Reject this CD?';

  @override
  String get inboxRejectText => 'Its files are deleted.';

  @override
  String get inboxWaitsForApproval => 'Waits for approval';

  @override
  String get inboxWorking => 'One moment…';

  @override
  String inboxResolvedApproved(String by) {
    return 'Imported by $by';
  }

  @override
  String inboxResolvedRejected(String by) {
    return 'Rejected by $by';
  }

  @override
  String get inboxResolvedApprovedYou => 'Imported';

  @override
  String get inboxResolvedRejectedYou => 'Rejected';

  @override
  String get inboxResolvedExpired => 'Expired';

  @override
  String inboxAlreadyDecided(String by) {
    return 'Already decided by $by';
  }

  @override
  String get inboxNeedsServer =>
      'The inbox needs the server. It is back as soon as you are online.';

  @override
  String get inboxLoadFailed => 'The inbox could not be loaded.';

  @override
  String get inboxErrNetwork => 'The server could not be reached.';

  @override
  String get inboxErrForbidden => 'You may not decide CDs.';

  @override
  String get inboxErrBusy => 'The drive is busy.';

  @override
  String get inboxErrNoDisc => 'There is no CD in the drive.';

  @override
  String get inboxErrDrive => 'The drive cannot be used now.';

  @override
  String get inboxErrGeneric => 'That did not work.';

  @override
  String get inboxUnknown =>
      'News from the server that this version of the app does not know yet.';

  @override
  String get inboxThisCd => 'a CD';

  @override
  String inboxDiscOf(int disc, int total) {
    return 'CD $disc of $total';
  }

  @override
  String inboxDiscNumber(int disc) {
    return 'CD $disc';
  }

  @override
  String inboxCdAwaitingApproval(String by, String album) {
    return 'New CD from $by: $album. Import it?';
  }

  @override
  String inboxCdAwaitingApprovalAuto(String album) {
    return 'New CD put in at the server: $album. Import it?';
  }

  @override
  String inboxCdWaiting(String album) {
    return '$album waits for approval.';
  }

  @override
  String inboxCdImported(String album, int tracks) {
    String _temp0 = intl.Intl.pluralLogic(
      tracks,
      locale: localeName,
      other: '$tracks tracks',
      one: '1 track',
    );
    return '$album is in the library ($_temp0).';
  }

  @override
  String inboxCdImportedNoCount(String album) {
    return '$album is in the library.';
  }

  @override
  String inboxCdPresent(String album) {
    return '$album is in the library already. The CD was not read.';
  }

  @override
  String inboxCdDecidedApproved(String by, String album) {
    return '$by imported the CD $album.';
  }

  @override
  String inboxCdDecidedRejected(String by, String album) {
    return '$by rejected the CD $album.';
  }

  @override
  String inboxCdExpired(String album) {
    return 'The CD $album was not decided in time. Its files were deleted.';
  }

  @override
  String inboxCdReadError(String album, String tracks) {
    return '$album: could not read track $tracks.';
  }

  @override
  String inboxCdReadErrorNoTracks(String album) {
    return '$album: some tracks could not be read.';
  }

  @override
  String get inboxCdNoMatch =>
      'The CD in the drive is not known to MusicBrainz. Choose it in the web panel.';

  @override
  String inboxCdAmbiguous(int candidates) {
    String _temp0 = intl.Intl.pluralLogic(
      candidates,
      locale: localeName,
      other: '$candidates releases',
      one: '1 release',
    );
    return 'The CD fits $_temp0. Choose the right one in the web panel.';
  }

  @override
  String get inboxCdAmbiguousNoCount =>
      'The CD fits several releases. Choose the right one in the web panel.';

  @override
  String inboxCdHealNeeded(String album) {
    return '$album is in the library only in part. It must be repaired before the CD is read.';
  }

  @override
  String inboxCdNoSpace(String album) {
    return 'There is not enough free space to read $album.';
  }

  @override
  String inboxCdNoTarget(String album) {
    return '$album was not read: no folder for imported CDs is set up.';
  }

  @override
  String get inboxAlbumNotFound =>
      'The album is not in the library of this device yet. Refresh the library.';

  @override
  String get cdErrInvalidMove =>
      'This CD is not in the state the step needs. The list is read again.';

  @override
  String get cdErrDecided => 'Somebody else was faster and decided this CD.';

  @override
  String get cdErrInvalidPaging =>
      'The page of the inbox asked for does not exist.';

  @override
  String get photoBackupTitle => 'Photo backup';

  @override
  String get photoBackupHint =>
      'Back up the pictures of this device to the server';

  @override
  String get photoGroupDevice => 'This device';

  @override
  String get photoGroupProfile => 'My profile (all my devices)';

  @override
  String get photoGroupServer => 'On the server';

  @override
  String get photoStatusActive => 'The backup runs on this device.';

  @override
  String get photoStatusDeviceOff => 'This device is not switched on.';

  @override
  String get photoStatusInactive => 'The backup of your profile is off.';

  @override
  String get photoStatusNoFolder =>
      'Your profile has no picture folder on the server yet. An administrator sets it on the Users page.';

  @override
  String get photoStatusNoAccess =>
      'The app may not read the pictures. Allow it in the settings of the system (Apps → Psalm → Permissions).';

  @override
  String get photoLoadFailed =>
      'The settings could not be loaded from the server.';

  @override
  String get photoSetDevice => 'Back up this device';

  @override
  String get photoOptDeviceOff => 'Off';

  @override
  String get photoOptDeviceOn => 'On';

  @override
  String get photoExplainDeviceOff => 'This device sends no pictures.';

  @override
  String get photoExplainDeviceOn =>
      'This device sends its new pictures in the background, when the network and battery rules of your profile allow it. Android asks once whether the app may read the pictures.';

  @override
  String get photoSetSources => 'Which pictures';

  @override
  String get photoOptSourcesCamera => 'Camera only';

  @override
  String get photoOptSourcesAll => 'All pictures';

  @override
  String get photoExplainSourcesCamera =>
      'Only the photos and videos of the camera. Screenshots, downloads and the pictures of messengers stay on the device.';

  @override
  String get photoExplainSourcesAll =>
      'Every picture of the device: also screenshots, downloads and the pictures that messengers kept.';

  @override
  String photoSince(String date) {
    return 'Pictures from $date on.';
  }

  @override
  String get photoSinceAll => 'All pictures, also the older ones.';

  @override
  String get photoOlderButton => 'Also back up the older pictures';

  @override
  String get photoOlderTitle => 'Also the older pictures?';

  @override
  String photoOlderBody(String date) {
    return 'The pictures of this device from before $date are sent too. That can be many, and take a few nights.';
  }

  @override
  String get photoOlderConfirm => 'Send them too';

  @override
  String get photoNow => 'Back up now';

  @override
  String get photoPause => 'Pause';

  @override
  String photoProgress(int done, int total) {
    return '$done of $total pictures';
  }

  @override
  String photoLastRun(String when) {
    return 'Last look: $when';
  }

  @override
  String photoWaiting(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count pictures wait.',
      one: '1 picture waits.',
      zero: 'Nothing waits.',
    );
    return '$_temp0';
  }

  @override
  String photoRunDone(int sent, int known) {
    return '$sent sent, $known already on the server.';
  }

  @override
  String photoServerCount(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count pictures, $size',
      one: '1 picture, $size',
      zero: 'No pictures yet',
    );
    return '$_temp0';
  }

  @override
  String photoServerQuota(String size) {
    return 'At most $size';
  }

  @override
  String photoServerLast(String when) {
    return 'Last picture received: $when';
  }

  @override
  String get photoErrorsTitle => 'Last problems';

  @override
  String get photoProfileHint =>
      'These choices count for all your devices. The server shows the same on your profile page.';

  @override
  String get photoRefused => 'The server did not take this choice.';

  @override
  String get photoErrTooLarge => 'Larger than the server takes';

  @override
  String get photoErrWrongType => 'A kind of file the server does not take';

  @override
  String get photoErrQuotaFull => 'Your room on the server is full';

  @override
  String get photoErrDiskFull => 'The disk of the server is full';

  @override
  String get photoErrUnreadable =>
      'The picture could not be read on the device';

  @override
  String get photoErrHashMismatch =>
      'The picture changed while it was sent; it is sent again';

  @override
  String get photoErrNetwork => 'The server could not be reached';

  @override
  String get photoErrBackupOff => 'The backup was switched off';

  @override
  String get photoErrNoFolder => 'Your profile has no picture folder';

  @override
  String get photoErrOther => 'The server refused it';

  @override
  String get photoStopBusy => 'A backup is running already.';

  @override
  String get photoStopNetwork =>
      'The server could not be reached. The next try comes by itself.';

  @override
  String get photoStopStopped => 'Paused. The next run goes on there.';

  @override
  String get photoStopRefused =>
      'The server stopped the backup, see the last problems.';

  @override
  String get photoSetEnabled => 'Back up my pictures';

  @override
  String get photoOptEnabledOff => 'Off';

  @override
  String get photoExplainEnabledOff =>
      'None of your pictures are backed up. Nothing is read from your devices.';

  @override
  String get photoOptEnabledOn => 'On';

  @override
  String get photoExplainEnabledOn =>
      'Your devices back up their pictures to the server, each one after it was switched on in the app. Only pictures from that day on, unless a device is told to take the older ones too.';

  @override
  String get photoSetMode => 'Kind of backup';

  @override
  String get photoOptModeUni => 'Backup only';

  @override
  String get photoExplainModeUni =>
      'Each device copies its new pictures to the server. Deleting or editing a picture on a device never changes the server.';

  @override
  String get photoOptModeBi => 'Backup and sync';

  @override
  String get photoExplainModeBi =>
      'Like the backup, and in addition each of your devices receives the pictures of your other devices, as previews in the app or in full in the gallery, set on each device.';

  @override
  String get photoSetNetwork => 'Network';

  @override
  String get photoOptNetworkWifi => 'Wi-Fi only';

  @override
  String get photoExplainNetworkWifi =>
      'Only over Wi-Fi, at home or through the family VPN. Mobile data is never used.';

  @override
  String get photoOptNetworkAny => 'Also mobile data';

  @override
  String get photoExplainNetworkAny =>
      'Also over mobile data, through the family VPN. Large videos can use up the data volume of your contract.';

  @override
  String get photoSetCharging => 'Battery';

  @override
  String get photoOptChargingCharging => 'Only while charging';

  @override
  String get photoExplainChargingCharging =>
      'The backup runs only while the device is charging, so the battery is spared. Most devices charge at night: the pictures of the day are on the server the next morning.';

  @override
  String get photoOptChargingAlways => 'Also on battery';

  @override
  String get photoExplainChargingAlways =>
      'The backup runs whenever the network allows it, also on battery (not when the battery is low). The pictures reach the server sooner, the battery runs down faster.';

  @override
  String get photoSetVideos => 'Videos';

  @override
  String get photoOptVideosOn => 'Photos and videos';

  @override
  String get photoExplainVideosOn =>
      'Videos are backed up too, up to the largest file the server takes.';

  @override
  String get photoOptVideosOff => 'Photos only';

  @override
  String get photoExplainVideosOff =>
      'Only photos are backed up; videos stay on the devices.';

  @override
  String get photoSetDeletes => 'Deleting (sync)';

  @override
  String get photoOptDeletesNever => 'Never passed on';

  @override
  String get photoExplainDeletesNever =>
      'A picture deleted on one device stays on the server and on the other devices.';

  @override
  String get photoOptDeletesTrash => 'Into the trash of the server';

  @override
  String get photoExplainDeletesTrash =>
      'A picture deleted on one device goes into the trash of the server for 30 days, and the other devices remove it too. The app says so before it deletes. Only with backup and sync.';

  @override
  String get photoSetParentView => 'Parents may look';

  @override
  String get photoOptParentViewOff => 'No';

  @override
  String get photoExplainParentViewOff =>
      'Administrators do not see your pictures.';

  @override
  String get photoOptParentViewOn => 'Yes';

  @override
  String get photoExplainParentViewOn =>
      'Administrators may look at your pictures.';

  @override
  String get photoWhyServerOff => 'The photo backup is off on this server.';

  @override
  String get photoWhyNoChildren =>
      'The server does not back up the devices of children.';

  @override
  String get photoWhyParentsOnly =>
      'Only an administrator can switch it on for a child.';

  @override
  String get photoWhyNoGuests => 'Guests have no photo backup.';

  @override
  String get photoWhyNoBisync =>
      'The server allows the backup only, not the sync.';

  @override
  String get photoWhyNoVideos => 'The server takes no videos.';

  @override
  String get photoWhyChildrenOnly => 'Only for children.';

  @override
  String get photoWhyNoParentView =>
      'The server does not let parents look at pictures.';

  @override
  String get photoWhyNotAnOption => 'No such option.';

  @override
  String get photoWhyNoFolder =>
      'Your profile has no picture folder yet (an administrator sets it on the Users page).';

  @override
  String get photoSetReceive => 'Pictures of my other devices';

  @override
  String get photoOptReceiveApp => 'Previews in the app';

  @override
  String get photoOptReceiveGallery => 'Originals into the gallery';

  @override
  String get photoOptReceiveOff => 'Do not receive';

  @override
  String get photoExplainReceiveApp =>
      'This device keeps small previews of the pictures of your other devices, in the app only. A tap loads the original from the server; the gallery stays as it is.';

  @override
  String get photoExplainReceiveGallery =>
      'The pictures of your other devices are loaded in full and put into the gallery of this device, in the folder \"David\", visible in every photo app. That takes room on the device.';

  @override
  String get photoExplainReceiveOff =>
      'This device only sends; it receives nothing of your other devices.';

  @override
  String get photoReceivedTitle => 'From my other devices';

  @override
  String get photoReceivedNone =>
      'Nothing received yet. Pictures that your other devices send come here.';

  @override
  String photoReceivedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count pictures',
      one: '1 picture',
    );
    return '$_temp0';
  }

  @override
  String photoRunReceived(int count) {
    return '$count received.';
  }

  @override
  String get photoErrUnwritable =>
      'The picture could not be put into the gallery';

  @override
  String get photoTrashTitle => 'Trash';

  @override
  String get photoTrashHint =>
      'Pictures that one of your devices deleted. The server keeps them for 30 days, then they are removed for good.';

  @override
  String get photoTrashEmpty => 'The trash is empty.';

  @override
  String photoTrashUntil(String date) {
    return 'Removed for good on $date';
  }

  @override
  String get photoRestore => 'Restore';

  @override
  String get photoTrashThis => 'Into the trash';

  @override
  String get photoTrashThisBody =>
      'The picture goes into the trash of the server for 30 days, and your other devices are asked to remove it too.';

  @override
  String photoAskDelete(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count pictures were deleted on your other devices. Delete them here too?',
      one: '1 picture was deleted on another of your devices. Delete it here too?',
    );
    return '$_temp0 They are in the trash of the server for 30 days.';
  }

  @override
  String get photoAskDeleteYes => 'Delete here too';

  @override
  String get photoAskDeleteNo => 'Keep them here';

  @override
  String photoAskTrash(int count) {
    return '$count pictures that were backed up are no longer on this device. Were they deleted? Then they go into the trash of the server and your other devices are asked about them.';
  }

  @override
  String get photoAskTrashYes => 'Yes, into the trash';

  @override
  String get photoAskTrashNo => 'No, keep them on the server';

  @override
  String photoRunTrashed(int count) {
    return '$count into the trash.';
  }

  @override
  String get photoErrBusy => 'A backup is running; try again in a moment.';

  @override
  String get photoErrNoTrash =>
      'Deleting into the trash is not switched on for your profile.';

  @override
  String get photoIosHint =>
      'On the iPhone and iPad, iOS decides when the backup runs in the background: mostly at night while the device charges, and not after the app was swiped away in the app switcher. \"Back up now\" sends at once.';

  @override
  String get showProjectOffline =>
      'This slideshow plays without the server and without a network. Tap to show the controls, swipe to go on or back, swipe down to end it.';

  @override
  String get showProjectBroken =>
      'This project cannot be played here: it is damaged or made by a newer David.';

  @override
  String get showServerTitle => 'Projects on the server';

  @override
  String get showServerHint =>
      'Put together on the web under Pictures. Play fetches the pictures from the server as they are shown; download brings the project onto this device, then it plays offline too.';

  @override
  String get showServerEmpty =>
      'No projects yet. Make one on the web under Pictures › Projects.';

  @override
  String get showServerUnreachable => 'The server cannot be reached right now.';

  @override
  String get showStream => 'Play from the server';

  @override
  String get showDownload => 'Download to this device';

  @override
  String get showOnDevice => 'on this device';

  @override
  String get showOutdated => 'newer version on the server';

  @override
  String get showUpdate => 'Update';

  @override
  String get showTitle => 'Pictures';

  @override
  String get showNone =>
      'There are no pictures for you yet. They come with the photo backup of your phone, and the adults also see the old folders of the family once they are set up on the server.';

  @override
  String get showGroupWhich => 'Which pictures';

  @override
  String get showGroupWhen => 'Which years';

  @override
  String get showGroupHow => 'How';

  @override
  String get showSourceOwn => 'My pictures';

  @override
  String get showKindOwn => 'backup';

  @override
  String get showKindChild => 'child';

  @override
  String get showKindFolder => 'folder';

  @override
  String get showWhichHint =>
      'Your own backup, the pictures of a child that allows it, and the old folders of the family. The number is how many pictures and videos there are.';

  @override
  String get showSetFrom => 'From';

  @override
  String get showOptFromAll => 'The beginning';

  @override
  String get showExplainFromAll => 'From the oldest picture on.';

  @override
  String get showSetTo => 'To';

  @override
  String get showOptToAll => 'Today';

  @override
  String get showExplainToAll => 'Up to the newest picture.';

  @override
  String get showSetOrder => 'Order';

  @override
  String get showOptOrderDate => 'By date';

  @override
  String get showOptOrderRandom => 'Shuffled';

  @override
  String get showExplainOrderDate =>
      'The oldest picture first, as they were taken.';

  @override
  String get showExplainOrderRandom =>
      'A new order every time, the music shuffled too.';

  @override
  String get showSetSeconds => 'Each picture';

  @override
  String get showOptSeconds3 => '3 seconds';

  @override
  String get showOptSeconds5 => '5 seconds';

  @override
  String get showOptSeconds8 => '8 seconds';

  @override
  String get showOptSeconds15 => '15 seconds';

  @override
  String get showOptSeconds30 => '30 seconds';

  @override
  String get showExplainSeconds3 => 'Quick, for many pictures.';

  @override
  String get showExplainSeconds5 => 'Brisk.';

  @override
  String get showExplainSeconds8 => 'Time to look; the usual.';

  @override
  String get showExplainSeconds15 => 'Calm, for an evening on the sofa.';

  @override
  String get showExplainSeconds30 => 'Very calm, like a picture frame.';

  @override
  String get showSetTransition => 'Transition';

  @override
  String get showOptTransitionFade => 'Cross-fade';

  @override
  String get showOptTransitionZoom => 'Cross-fade and zoom';

  @override
  String get showOptTransitionCut => 'Cut';

  @override
  String get showOptTransitionRandom => 'Random';

  @override
  String get showExplainTransitionFade => 'One picture fades into the next.';

  @override
  String get showExplainTransitionZoom =>
      'It fades, and the picture slowly comes closer while it is shown.';

  @override
  String get showExplainTransitionCut =>
      'The next picture comes at once, without a transition.';

  @override
  String get showExplainTransitionRandom =>
      'Every change takes one of the three by chance.';

  @override
  String get showSetVideos => 'Videos';

  @override
  String get showOptVideosOn => 'Play them';

  @override
  String get showOptVideosOff => 'Leave them out';

  @override
  String get showExplainVideosOn =>
      'A video plays through with its sound, then the show goes on. The music is quieter meanwhile.';

  @override
  String get showExplainVideosOff => 'Only photos.';

  @override
  String get showSetInfo => 'Shown on the picture';

  @override
  String get showOptInfoBoth => 'Date and place';

  @override
  String get showOptInfoDate => 'Date only';

  @override
  String get showOptInfoNone => 'Nothing';

  @override
  String get showExplainInfoBoth =>
      'When and where it was taken; the place only if the server names places and the picture knows where it was taken.';

  @override
  String get showExplainInfoDate => 'When it was taken.';

  @override
  String get showExplainInfoNone => 'Only the picture.';

  @override
  String get showSetMusic => 'Music';

  @override
  String get showOptMusicOff => 'None';

  @override
  String get showExplainMusicOff => 'The pictures without sound.';

  @override
  String get showStart => 'Start';

  @override
  String get showEmpty => 'There are no pictures for this choice.';

  @override
  String get showFailed =>
      'The pictures could not be loaded. Please try again.';

  @override
  String get showPaused => 'Paused';

  @override
  String get showPrev => 'Back';

  @override
  String get showPause => 'Pause or go on';

  @override
  String get showNext => 'Next';

  @override
  String get showClose => 'End the show';

  @override
  String showExplainFromYear(String year) {
    return 'From 1 January $year on.';
  }

  @override
  String showExplainToYear(String year) {
    return 'Up to 31 December $year.';
  }

  @override
  String showExplainMusicList(int count) {
    return 'This playlist plays behind the pictures, $count tracks, again from the start at the end.';
  }

  @override
  String showCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count pictures',
      one: '1 picture',
    );
    return '$_temp0';
  }

  @override
  String get showMusicNone =>
      'You can choose one of your playlists once you have made one.';

  @override
  String get showProjectsTitle => 'On this device';

  @override
  String get showProjectsEmpty =>
      'No slideshow on this device yet. Make one from the pictures of the server, or open a project file that was saved in the browser.';

  @override
  String get showProjectsHint =>
      'A slideshow on this device plays without the server and without a network.';

  @override
  String get showNew => 'New slideshow';

  @override
  String get showOpenFile => 'Open project file';

  @override
  String get showSave => 'Save on this device';

  @override
  String get showSaveExplain =>
      'The pictures, the videos and the music come onto this device as one slideshow, which then plays without the server.';

  @override
  String showLoading(String size) {
    return 'Loading … $size';
  }

  @override
  String get showUnpacking => 'Unpacking …';

  @override
  String get showSaved => 'The slideshow is on this device.';

  @override
  String get showLoadFailed =>
      'The slideshow could not be loaded. Please try again.';

  @override
  String get showSourcesFailed =>
      'The pictures of the server cannot be reached.';

  @override
  String get showDelete => 'Delete from this device';

  @override
  String showDeleteAsk(String title) {
    return 'Delete \"$title\" from this device? The pictures on the server stay.';
  }

  @override
  String showMeta(String pictures, String size) {
    return '$pictures · $size';
  }

  @override
  String get showWithMusic => 'with music';

  @override
  String get showNoServer =>
      'Without the server, the slideshows on this device can still be shown.';

  @override
  String get showNoVideoHere => 'This device shows a video as its picture.';

  @override
  String get showSpaceLow =>
      'There is not enough room on this device for the slideshow.';

  @override
  String get sleepTimerButton => 'Sleep timer';

  @override
  String sleepTimerMinutes(int minutes) {
    return '$minutes minutes';
  }

  @override
  String sleepTimerRemaining(String time) {
    return '$time left';
  }

  @override
  String get sleepTimerHint => 'The playback stops after the chosen time.';

  @override
  String get sleepTimerCustom => 'Own length in minutes';

  @override
  String get sleepTimerUnitMinutes => 'min';

  @override
  String get sleepTimerCustomStart => 'Start sleep timer';

  @override
  String sleepTimerInvalid(int max) {
    return 'Please enter a whole number from 1 to $max.';
  }

  @override
  String get alarmsTitle => 'Alarms';

  @override
  String get alarmsSettingsHint => 'Alarms with music or an audiobook';

  @override
  String get alarmsEmpty => 'No alarms yet.';

  @override
  String get alarmsNew => 'New alarm';

  @override
  String get alarmsEdit => 'Edit alarm';

  @override
  String get alarmsName => 'Name';

  @override
  String get alarmsTime => 'Time';

  @override
  String get alarmsOnce => 'Once';

  @override
  String get alarmsOnceHint => 'Rings once, then it is switched off.';

  @override
  String get alarmsWeekdays => 'Weekdays';

  @override
  String get alarmsDayMon => 'Mon';

  @override
  String get alarmsDayTue => 'Tue';

  @override
  String get alarmsDayWed => 'Wed';

  @override
  String get alarmsDayThu => 'Thu';

  @override
  String get alarmsDayFri => 'Fri';

  @override
  String get alarmsDaySat => 'Sat';

  @override
  String get alarmsDaySun => 'Sun';

  @override
  String get alarmsSource => 'Source';

  @override
  String get alarmsNoSource => 'No source chosen';

  @override
  String get alarmsSourceBook => 'Book';

  @override
  String get alarmsSourceAlbum => 'Album';

  @override
  String get alarmsSourcePlaylist => 'Playlist';

  @override
  String alarmsSourceLine(String kind, String title) {
    return '$kind: $title';
  }

  @override
  String get alarmsSourceMissing => 'Not in the library';

  @override
  String get alarmsChooseSource => 'Choose a source';

  @override
  String get alarmsSearchHint => 'Search the library';

  @override
  String get alarmsNothingFound => 'Nothing found.';

  @override
  String get alarmsSnooze => 'Snooze';

  @override
  String get alarmsFadeIn => 'Fade in';

  @override
  String alarmsSeconds(int seconds) {
    return '$seconds s';
  }

  @override
  String get alarmsVolume => 'Volume';

  @override
  String alarmsPercent(int percent) {
    return '$percent %';
  }

  @override
  String get alarmsDstWarning =>
      'This time occurs twice on the day the clocks change back. The alarm rings the first time.';

  @override
  String get alarmsSave => 'Save';

  @override
  String get alarmsDelete => 'Delete';

  @override
  String get alarmsDeleteTitle => 'Delete alarm?';

  @override
  String alarmsDeleteBody(String name) {
    return '\"$name\" is deleted.';
  }

  @override
  String get alarmsEnabledTooltip => 'Alarm on or off';

  @override
  String get alarmsNameRequired => 'Please enter a name.';

  @override
  String get alarmsSourceRequired => 'Please choose a source.';

  @override
  String get alarmsSaveFailed => 'The alarm could not be saved.';

  @override
  String get alarmsNoDevice => 'This device is not known to the server yet.';

  @override
  String get alarmsNoServer => 'The alarms need the server.';
}
